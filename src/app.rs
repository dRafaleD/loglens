use crate::parser::{LogEntry, LogLevel};
use ratatui::widgets::TableState;
use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Searching,
}

#[derive(Debug, Default)]
pub struct LevelCounts {
    pub error: usize,
    pub warn: usize,
    pub info: usize,
    pub debug: usize,
}

pub struct App {
    pub filename: String,
    pub entries: Vec<LogEntry>,
    pub filtered: Vec<usize>,
    pub table_state: TableState,
    pub input_mode: InputMode,
    pub search_query: String,
    pub level_filter: Option<LogLevel>,
    pub show_detail: bool,
    pub detail_scroll: u16,
    pub counts: LevelCounts,
    pub follow: bool,
    pub bookmarks: HashSet<usize>,
    pub bookmarks_only: bool,
    pub status_message: Option<String>,
}

impl App {
    pub fn new(filename: String, entries: Vec<LogEntry>, follow: bool) -> Self {
        let mut counts = LevelCounts::default();
        for e in &entries {
            match e.level {
                LogLevel::Error => counts.error += 1,
                LogLevel::Warn => counts.warn += 1,
                LogLevel::Info => counts.info += 1,
                LogLevel::Debug | LogLevel::Trace => counts.debug += 1,
                LogLevel::Unknown => {}
            }
        }

        let filtered: Vec<usize> = (0..entries.len()).collect();
        let mut table_state = TableState::default();
        if !filtered.is_empty() {
            let initial = if follow { filtered.len() - 1 } else { 0 };
            table_state.select(Some(initial));
        }

        Self {
            filename,
            entries,
            filtered,
            table_state,
            input_mode: InputMode::Normal,
            search_query: String::new(),
            level_filter: None,
            show_detail: true,
            detail_scroll: 0,
            counts,
            follow,
            bookmarks: HashSet::new(),
            bookmarks_only: false,
            status_message: None,
        }
    }

    pub fn append_entries(&mut self, new_entries: Vec<LogEntry>) {
        if new_entries.is_empty() {
            return;
        }
        for e in new_entries {
            match e.level {
                LogLevel::Error => self.counts.error += 1,
                LogLevel::Warn => self.counts.warn += 1,
                LogLevel::Info => self.counts.info += 1,
                LogLevel::Debug | LogLevel::Trace => self.counts.debug += 1,
                LogLevel::Unknown => {}
            }
            let idx = self.entries.len();
            let matches = self.matches_filter(idx, &e);
            self.entries.push(e);
            if matches {
                self.filtered.push(idx);
            }
        }

        if self.follow && !self.filtered.is_empty() {
            self.table_state.select(Some(self.filtered.len() - 1));
            self.detail_scroll = 0;
        }
    }

    fn matches_filter(&self, idx: usize, e: &LogEntry) -> bool {
        if self.bookmarks_only && !self.bookmarks.contains(&idx) {
            return false;
        }
        let query = self.search_query.to_lowercase();
        let level_ok = match self.level_filter {
            Some(lvl) => e.level == lvl,
            None => true,
        };
        let query_ok = query.is_empty()
            || e.message.to_lowercase().contains(&query)
            || e.source.to_lowercase().contains(&query)
            || e.raw.to_lowercase().contains(&query);
        level_ok && query_ok
    }

    pub fn apply_filter(&mut self) {
        self.filtered = self
            .entries
            .iter()
            .enumerate()
            .filter(|(i, e)| self.matches_filter(*i, e))
            .map(|(i, _)| i)
            .collect();

        if self.filtered.is_empty() {
            self.table_state.select(None);
        } else {
            self.table_state.select(Some(0));
        }
        self.detail_scroll = 0;
    }

    pub fn toggle_bookmark(&mut self) {
        if let Some(sel) = self.table_state.selected() {
            if let Some(&entry_idx) = self.filtered.get(sel) {
                if !self.bookmarks.remove(&entry_idx) {
                    self.bookmarks.insert(entry_idx);
                }
                if self.bookmarks_only {
                    self.apply_filter();
                }
            }
        }
    }

    pub fn toggle_bookmarks_only(&mut self) {
        self.bookmarks_only = !self.bookmarks_only;
        self.apply_filter();
    }

    pub fn export_filtered(&mut self, output_path: &Path) -> Result<usize, String> {
        let mut file = File::create(output_path)
            .map_err(|e| format!("Failed to create '{}': {}", output_path.display(), e))?;
        let mut count = 0usize;
        for &idx in &self.filtered {
            if let Some(entry) = self.entries.get(idx) {
                writeln!(file, "{}", entry.raw).map_err(|e| format!("Write error: {}", e))?;
                count += 1;
            }
        }
        self.status_message = Some(format!(
            "Exported {} entries to {}",
            count,
            output_path.display()
        ));
        Ok(count)
    }

    pub fn selected_entry(&self) -> Option<&LogEntry> {
        let idx = self.table_state.selected()?;
        let entry_idx = *self.filtered.get(idx)?;
        self.entries.get(entry_idx)
    }

    pub fn next(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let i = match self.table_state.selected() {
            Some(i) if i + 1 < self.filtered.len() => i + 1,
            _ => 0,
        };
        self.table_state.select(Some(i));
        self.detail_scroll = 0;
    }

    pub fn previous(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let i = match self.table_state.selected() {
            Some(0) | None => self.filtered.len() - 1,
            Some(i) => i - 1,
        };
        self.table_state.select(Some(i));
        self.detail_scroll = 0;
    }

    pub fn page_down(&mut self, step: usize) {
        if self.filtered.is_empty() {
            return;
        }
        let current = self.table_state.selected().unwrap_or(0);
        let next = (current + step).min(self.filtered.len() - 1);
        self.table_state.select(Some(next));
        self.detail_scroll = 0;
    }

    pub fn page_up(&mut self, step: usize) {
        if self.filtered.is_empty() {
            return;
        }
        let current = self.table_state.selected().unwrap_or(0);
        let prev = current.saturating_sub(step);
        self.table_state.select(Some(prev));
        self.detail_scroll = 0;
    }

    pub fn first(&mut self) {
        if !self.filtered.is_empty() {
            self.table_state.select(Some(0));
            self.detail_scroll = 0;
        }
    }

    pub fn last(&mut self) {
        if !self.filtered.is_empty() {
            self.table_state.select(Some(self.filtered.len() - 1));
            self.detail_scroll = 0;
        }
    }

    pub fn cycle_level_filter(&mut self) {
        self.level_filter = match self.level_filter {
            None => Some(LogLevel::Error),
            Some(LogLevel::Error) => Some(LogLevel::Warn),
            Some(LogLevel::Warn) => Some(LogLevel::Info),
            Some(LogLevel::Info) => Some(LogLevel::Debug),
            Some(_) => None,
        };
        self.apply_filter();
    }

    pub fn clear_filters(&mut self) {
        self.search_query.clear();
        self.level_filter = None;
        self.bookmarks_only = false;
        self.status_message = None;
        self.apply_filter();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_line;

    #[test]
    fn filters_by_level_and_search() {
        let entries = vec![
            parse_line(
                1,
                r#"{"level":"info","service":"api","message":"Server started"}"#,
            ),
            parse_line(
                2,
                r#"{"level":"error","service":"db","message":"Connection refused"}"#,
            ),
            parse_line(
                3,
                r#"{"level":"warn","service":"cache","message":"Eviction threshold"}"#,
            ),
        ];
        let mut app = App::new("test.jsonl".to_string(), entries, false);
        assert_eq!(app.filtered.len(), 3);

        app.level_filter = Some(LogLevel::Error);
        app.apply_filter();
        assert_eq!(app.filtered.len(), 1);
        assert_eq!(app.selected_entry().unwrap().source, "db");

        app.clear_filters();
        app.search_query = "server".to_string();
        app.apply_filter();
        assert_eq!(app.filtered.len(), 1);
        assert_eq!(app.selected_entry().unwrap().source, "api");
    }

    #[test]
    fn bookmarks_filter_selected_rows() {
        let entries = vec![
            parse_line(1, r#"{"level":"info","message":"one"}"#),
            parse_line(2, r#"{"level":"error","message":"two"}"#),
        ];
        let mut app = App::new("test.jsonl".to_string(), entries, false);
        app.next();
        app.toggle_bookmark();
        app.toggle_bookmarks_only();
        assert_eq!(app.filtered.len(), 1);
        assert_eq!(app.selected_entry().unwrap().message, "two");
    }
}
