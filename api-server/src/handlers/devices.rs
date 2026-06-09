use actix_web::{web, Responder};
use super::common::{AppStateData, json_ok, json_err};

pub async fn get_devices(state: AppStateData) -> impl Responder {
    match state.repository.get_all_devices().await {
        Ok(devices) => json_ok(devices),
        Err(e) => json_err(500, format!("Failed to get devices: {}", e)),
    }
}

pub async fn get_device(state: AppStateData, path: web::Path<String>) -> impl Responder {
    let device_id = path.into_inner();
    match state.repository.get_device(&device_id).await {
        Ok(Some(device)) => json_ok(device),
        Ok(None) => json_err(404, format!("Device not found: {}", device_id)),
        Err(e) => json_err(500, format!("Failed to get device: {}", e)),
    }
}
