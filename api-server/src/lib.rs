pub mod handlers;

use std::net::SocketAddr;
use std::sync::Arc;
use actix_web::{web, App, HttpServer};
use actix_cors::Cors;
use gateway_core::GatewayMetrics;
use storage::TimescaleRepository;
use plugin_loader::PluginManager;
use handlers::common::AppState;
use handlers::*;

pub struct ApiServer {
    repository: TimescaleRepository,
    metrics: GatewayMetrics,
    plugin_manager: Arc<PluginManager>,
    bind_addr: SocketAddr,
}

impl ApiServer {
    pub fn new(
        repository: TimescaleRepository,
        metrics: GatewayMetrics,
        plugin_manager: Arc<PluginManager>,
        bind_addr: SocketAddr,
    ) -> Self {
        Self {
            repository,
            metrics,
            plugin_manager,
            bind_addr,
        }
    }

    pub async fn run(self) -> anyhow::Result<()> {
        let repository = self.repository.clone();
        let metrics = self.metrics.clone();
        let plugin_manager = self.plugin_manager.clone();
        let bind_addr = self.bind_addr;

        HttpServer::new(move || {
            let state = AppState {
                repository: repository.clone(),
                metrics: metrics.clone(),
                plugin_manager: plugin_manager.clone(),
            };

            let cors = Cors::permissive();

            App::new()
                .app_data(web::Data::new(state))
                .wrap(cors)
                .service(
                    web::scope("/api")
                        .route("/devices", web::get().to(get_devices))
                        .route("/devices/{id}", web::get().to(get_device))
                        .route("/devices/{id}/realtime", web::get().to(get_realtime_data))
                        .route("/devices/{id}/history", web::get().to(get_history_data))
                        .route("/devices/{id}/aggregate", web::get().to(get_aggregate_data))
                        .route("/alerts", web::get().to(get_alerts))
                        .route("/metrics", web::get().to(get_metrics))
                        .route("/plugins", web::get().to(get_plugins))
                )
        })
        .bind(bind_addr)?
        .run()
        .await?;

        Ok(())
    }
}
