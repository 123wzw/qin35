use actix_web::Responder;
use super::common::{AppStateData, json_ok};

pub async fn get_metrics(state: AppStateData) -> impl Responder {
    let snapshot = state.metrics.snapshot();
    json_ok(snapshot)
}
