use crate::{monitoring::AppState, types::Opportunity};
use anyhow::Result;
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use std::{collections::VecDeque, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{RwLock, watch},
    time::Instant,
};

#[derive(Clone)]
struct HealthState {
    metrics: Arc<RwLock<AppState>>,
    slots: watch::Receiver<Option<(u64, Instant)>>,
}

pub async fn serve(
    bind: String,
    metrics: Arc<RwLock<AppState>>,
    slots: watch::Receiver<Option<(u64, Instant)>>,
) -> Result<()> {
    let app = Router::new()
        .route("/health", get(health))
        .route("/opportunities", get(opportunities))
        .with_state(HealthState { metrics, slots });
    axum::serve(TcpListener::bind(&bind).await?, app).await?;
    Ok(())
}

fn feed_is_healthy(slot: Option<(u64, Instant)>) -> bool {
    slot.is_some_and(|(_, last)| last.elapsed() <= Duration::from_secs(5))
}

async fn health(State(state): State<HealthState>) -> (StatusCode, Json<serde_json::Value>) {
    let slot = *state.slots.borrow();
    let healthy = feed_is_healthy(slot);
    let s = state.metrics.read().await;
    (
        if healthy {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        },
        Json(
            serde_json::json!({"status":if healthy {"ok"} else {"degraded"}, "yellowstone_fresh":healthy,
        "last_slot":slot.map(|(slot, _)| slot), "started_at":s.started_at, "live":s.live,
        "scans":s.scans, "errors":s.errors, "last_error":s.last_error}),
        ),
    )
}

async fn opportunities(State(state): State<HealthState>) -> Json<VecDeque<Opportunity>> {
    Json(state.metrics.read().await.opportunities.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disconnected_or_stale_feed_is_unhealthy() {
        assert!(!feed_is_healthy(None));
        assert!(!feed_is_healthy(Some((
            1,
            Instant::now() - Duration::from_secs(6)
        ))));
        assert!(feed_is_healthy(Some((2, Instant::now()))));
    }
}
