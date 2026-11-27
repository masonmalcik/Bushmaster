use crate::types::Opportunity;
use anyhow::Result;
use axum::{Json, Router, extract::State, routing::get};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{collections::VecDeque, sync::Arc};
use tokio::{net::TcpListener, sync::RwLock};

#[derive(Debug, Serialize)]
pub struct AppState {
    started_at: DateTime<Utc>,
    live: bool,
    scans: u64,
    errors: u64,
    last_error: Option<String>,
    opportunities: VecDeque<Opportunity>,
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
pub async fn serve(bind: String, state: Arc<RwLock<AppState>>) -> Result<()> {
    let app = Router::new()
        .route("/health", get(health))
        .route("/opportunities", get(opportunities))
        .with_state(state);
    axum::serve(TcpListener::bind(&bind).await?, app).await?;
    Ok(())
}
async fn health(State(state): State<Arc<RwLock<AppState>>>) -> Json<serde_json::Value> {
    let s = state.read().await;
    Json(
        serde_json::json!({"status":"ok", "started_at":s.started_at, "live":s.live, "scans":s.scans, "errors":s.errors, "last_error":s.last_error}),
    )
}
async fn opportunities(State(state): State<Arc<RwLock<AppState>>>) -> Json<serde_json::Value> {
    Json(serde_json::json!(state.read().await.opportunities))
}
