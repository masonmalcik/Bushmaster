use crate::types::Opportunity;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::VecDeque;

#[derive(Debug, Serialize)]
pub struct AppState {
    pub started_at: DateTime<Utc>,
    pub live: bool,
    pub scans: u64,
    pub errors: u64,
    pub last_error: Option<String>,
    pub opportunities: VecDeque<Opportunity>,
}
impl AppState {
    pub fn new(live: bool) -> Self {
        Self {
            started_at: Utc::now(),
            live,
            scans: 0,
            errors: 0,
            last_error: None,
            opportunities: VecDeque::new(),
        }
    }
    pub fn record_scan(&mut self) {
        self.scans += 1;
    }
    pub fn record_error(&mut self, error: String) {
        self.scans += 1;
        self.errors += 1;
        self.last_error = Some(error);
    }
    pub fn record_opportunity(&mut self, op: Opportunity) {
        self.scans += 1;
        if self.opportunities.len() == 100 {
            self.opportunities.pop_front();
        }
        self.opportunities.push_back(op);
    }
}
