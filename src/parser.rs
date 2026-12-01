use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
    Unknown,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN",
            LogLevel::Info => "INFO",
            LogLevel::Debug => "DEBUG",
            LogLevel::Trace => "TRACE",
            LogLevel::Unknown => "LOG",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_uppercase().as_str() {
            "ERROR" | "ERR" | "FATAL" | "CRITICAL" | "CRIT" => LogLevel::Error,
            "WARN" | "WARNING" => LogLevel::Warn,
            "INFO" | "NOTICE" => LogLevel::Info,
            "DEBUG" | "DBG" => LogLevel::Debug,
            "TRACE" | "TRC" => LogLevel::Trace,
            _ => LogLevel::Unknown,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub line_number: usize,
    pub timestamp: String,
    pub level: LogLevel,
    pub source: String,
    pub message: String,
    pub raw: String,
    pub pretty: String,
}

pub fn load_log_file(path: &Path) -> Result<(Vec<LogEntry>, u64), String> {
    let file =
        File::open(path).map_err(|e| format!("Failed to open '{}': {}", path.display(), e))?;
    let mut reader = BufReader::new(file);
    let mut entries = Vec::new();
    let mut line = String::new();
    let mut line_no = 0usize;

    loop {
        line.clear();
        let bytes = reader
            .read_line(&mut line)
            .map_err(|e| format!("Read error on line {}: {}", line_no + 1, e))?;
        if bytes == 0 {
            break;
        }
        line_no += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        entries.push(parse_line(line_no, trimmed));
    }

    let offset = reader.stream_position().unwrap_or(0);
    Ok((entries, offset))
}

pub fn read_new_entries(
    path: &Path,
    offset: &mut u64,
    next_line_number: &mut usize,
) -> Result<Vec<LogEntry>, String> {
    let file =
        File::open(path).map_err(|e| format!("Failed to open '{}': {}", path.display(), e))?;
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if len < *offset {
        // File was truncated/rotated; restart from beginning
        *offset = 0;
    }
    if len == *offset {
        return Ok(Vec::new());
    }

    let mut reader = BufReader::new(file);
    reader
        .seek(SeekFrom::Start(*offset))
        .map_err(|e| format!("Seek error: {}", e))?;

    let mut new_entries = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        let bytes = reader
            .read_line(&mut line)
            .map_err(|e| format!("Read error: {}", e))?;
        if bytes == 0 {
            break;
        }
        *next_line_number += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        new_entries.push(parse_line(*next_line_number, trimmed));
    }

    *offset = reader.stream_position().unwrap_or(*offset);
    Ok(new_entries)
}

pub fn parse_line(line_number: usize, line: &str) -> LogEntry {
    if let Ok(value) = serde_json::from_str::<Value>(line) {
        if let Some(obj) = value.as_object() {
            let timestamp = find_string(obj, &["timestamp", "time", "ts", "@timestamp", "date"])
                .unwrap_or_else(|| "-".to_string());
            let level = find_string(obj, &["level", "severity", "lvl", "log_level"])
                .map(|s| LogLevel::from_str_loose(&s))
                .unwrap_or(LogLevel::Unknown);
            let source = find_string(obj, &["service", "logger", "target", "module", "component"])
                .unwrap_or_else(|| "-".to_string());
            let message = find_string(obj, &["message", "msg", "event", "error"])
                .unwrap_or_else(|| line.to_string());
            let pretty = serde_json::to_string_pretty(&value).unwrap_or_else(|_| line.to_string());

            return LogEntry {
                line_number,
                timestamp,
                level,
                source,
                message,
                raw: line.to_string(),
                pretty,
            };
        }
    }

    // Fallback for plain text log lines
    let upper = line.to_uppercase();
    let level = if upper.contains("ERROR") || upper.contains("FATAL") {
        LogLevel::Error
    } else if upper.contains("WARN") {
        LogLevel::Warn
    } else if upper.contains("INFO") {
        LogLevel::Info
    } else if upper.contains("DEBUG") {
        LogLevel::Debug
    } else if upper.contains("TRACE") {
        LogLevel::Trace
    } else {
        LogLevel::Unknown
    };

    LogEntry {
        line_number,
        timestamp: "-".to_string(),
        level,
        source: "text".to_string(),
        message: line.to_string(),
        raw: line.to_string(),
        pretty: line.to_string(),
    }
}

fn find_string(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for &key in keys {
        if let Some(val) = obj.get(key) {
            match val {
                Value::String(s) => return Some(s.clone()),
                Value::Number(n) => return Some(n.to_string()),
                Value::Bool(b) => return Some(b.to_string()),
                _ => {}
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_jsonl_entry() {
        let raw = r#"{"timestamp":"2026-12-01T10:15:00Z","level":"error","service":"auth","message":"Token expired","user_id":42}"#;
        let entry = parse_line(1, raw);
        assert_eq!(entry.level, LogLevel::Error);
        assert_eq!(entry.source, "auth");
        assert_eq!(entry.message, "Token expired");
        assert!(entry.pretty.contains("\"user_id\": 42"));
    }

    #[test]
    fn parses_plain_text_log() {
        let entry = parse_line(5, "2026-12-01 WARN Disk usage at 85%");
        assert_eq!(entry.level, LogLevel::Warn);
        assert_eq!(entry.line_number, 5);
    }
}
