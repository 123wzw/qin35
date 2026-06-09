use actix_web::{web, Responder};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use super::common::{AppStateData, json_ok, json_err};
use storage::{QueryParams, AggregateQueryParams};

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub tag: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AggregateQuery {
    pub tag: String,
    pub start: String,
    pub end: String,
    pub bucket: Option<String>,
}

pub async fn get_realtime_data(state: AppStateData, path: web::Path<String>) -> impl Responder {
    let device_id = path.into_inner();
    match state.repository.get_latest_values(&device_id).await {
        Ok(data) => json_ok(data),
        Err(e) => json_err(500, format!("Failed to get realtime data: {}", e)),
    }
}

fn parse_datetime(s: &str) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| format!("Invalid datetime format: {}", s))
}

pub async fn get_history_data(
    state: AppStateData,
    path: web::Path<String>,
    query: web::Query<HistoryQuery>,
) -> impl Responder {
    let device_id = path.into_inner();

    let start_time = match &query.start {
        Some(s) => match parse_datetime(s) {
            Ok(dt) => Some(dt),
            Err(e) => return json_err(400, e),
        },
        None => None,
    };

    let end_time = match &query.end {
        Some(s) => match parse_datetime(s) {
            Ok(dt) => Some(dt),
            Err(e) => return json_err(400, e),
        },
        None => None,
    };

    let params = QueryParams {
        device_id: Some(device_id),
        tag: query.tag.clone(),
        start_time,
        end_time,
        limit: query.limit,
        offset: None,
    };

    match state.repository.query_data_points(params).await {
        Ok(data) => json_ok(data),
        Err(e) => json_err(500, format!("Failed to query history data: {}", e)),
    }
}

pub async fn get_aggregate_data(
    state: AppStateData,
    path: web::Path<String>,
    query: web::Query<AggregateQuery>,
) -> impl Responder {
    let device_id = path.into_inner();

    let start_time = match parse_datetime(&query.start) {
        Ok(dt) => dt,
        Err(e) => return json_err(400, e),
    };

    let end_time = match parse_datetime(&query.end) {
        Ok(dt) => dt,
        Err(e) => return json_err(400, e),
    };

    let bucket_size = query.bucket.clone().map(|b| {
        if b.ends_with('m') {
            format!("{} minutes", b.trim_end_matches('m'))
        } else if b.ends_with('h') {
            format!("{} hours", b.trim_end_matches('h'))
        } else if b.ends_with('d') {
            format!("{} days", b.trim_end_matches('d'))
        } else {
            b
        }
    });

    let params = AggregateQueryParams {
        device_id,
        tag: query.tag.clone(),
        start_time,
        end_time,
        bucket_size,
    };

    match state.repository.query_aggregated(params).await {
        Ok(data) => json_ok(data),
        Err(e) => json_err(500, format!("Failed to query aggregate data: {}", e)),
    }
}
