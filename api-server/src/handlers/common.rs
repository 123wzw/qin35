use actix_web::{web, HttpResponse};
use serde::Serialize;
use gateway_core::GatewayMetrics;
use storage::TimescaleRepository;
use plugin_loader::PluginManager;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub repository: TimescaleRepository,
    pub metrics: GatewayMetrics,
    pub plugin_manager: Arc<PluginManager>,
}

#[derive(Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<String>,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(message.into()),
        }
    }
}

pub fn json_ok<T: Serialize>(data: T) -> HttpResponse {
    HttpResponse::Ok().json(ApiResponse::ok(data))
}

pub fn json_err(status: u16, message: impl Into<String>) -> HttpResponse {
    let response = ApiResponse::<()>::err(message);
    match status {
        400 => HttpResponse::BadRequest().json(response),
        404 => HttpResponse::NotFound().json(response),
        500 => HttpResponse::InternalServerError().json(response),
        _ => HttpResponse::InternalServerError().json(response),
    }
}

pub type AppStateData = web::Data<AppState>;
