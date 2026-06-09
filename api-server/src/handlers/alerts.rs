use actix_web::{web, Responder};
use serde::Deserialize;
use super::common::{AppStateData, json_ok, json_err};

#[derive(Debug, Deserialize)]
pub struct AlertQuery {
    pub limit: Option<i64>,
}

pub async fn get_alerts(state: AppStateData, query: web::Query<AlertQuery>) -> impl Responder {
    let limit = query.limit.unwrap_or(100);
    match state.repository.get_recent_alerts(limit).await {
        Ok(alerts) => json_ok(alerts),
        Err(e) => json_err(500, format!("Failed to get alerts: {}", e)),
    }
}
