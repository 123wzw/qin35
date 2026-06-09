mod collector;
mod config;

use clap::Parser;
use tracing::{info, error, warn};
use tracing_subscriber::EnvFilter;
use plugin_loader::PluginManager;
use storage::{TimescaleRepository, run_migrations};
use gateway_core::GatewayMetrics;
use std::sync::Arc;
use std::path::PathBuf;
use std::net::SocketAddr;
use std::str::FromStr;

#[derive(Parser, Debug)]
#[command(name = "iot-gateway")]
#[command(about = "Industrial IoT Edge Gateway", long_about = None)]
struct Cli {
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive(tracing::Level::INFO.into()))
        .with_target(true)
        .init();

    let cli = Cli::parse();

    info!("Industrial IoT Edge Gateway starting...");

    let config = config::load_config(&cli.config)
        .map_err(|e| anyhow::anyhow!("Failed to load config: {}", e))?;

    info!("Configuration loaded from {:?}", cli.config);

    let metrics = GatewayMetrics::new();
    let metrics_arc = Arc::new(metrics.clone());

    info!("Loading protocol plugins from {:?}", config.plugins.directory);
    let mut plugin_manager = PluginManager::new(&config.plugins.directory);
    plugin_manager.load_plugins()?;
    info!("Loaded {} plugins", plugin_manager.plugin_count());

    for plugin in plugin_manager.list_plugins() {
        info!("  - {} v{}: {}", plugin.name, plugin.version, plugin.description);
    }

    let plugin_manager_arc = Arc::new(plugin_manager);
    let config_arc = Arc::new(config);

    info!("Connecting to TimescaleDB...");
    let repository = TimescaleRepository::new(
        &config_arc.database.url,
        config_arc.database.max_connections,
    ).await?;

    info!("Running database migrations...");
    run_migrations(repository.pool()).await?;

    let metrics_clone = metrics_arc.clone();
    let repo_clone = repository.clone();
    let plugin_manager_clone = plugin_manager_arc.clone();
    let config_clone = config_arc.clone();

    info!("Starting device collectors...");
    let collector_handle = tokio::spawn(async move {
        if let Err(e) = collector::run_collectors(
            plugin_manager_clone,
            config_clone,
            metrics_clone,
            repo_clone,
        ).await {
            error!("Collector error: {}", e);
        }
    });

    let bind_addr_str = format!("{}:{}", config_arc.http.bind_address, config_arc.http.port);
    let bind_addr = SocketAddr::from_str(&bind_addr_str)
        .map_err(|e| anyhow::anyhow!("Invalid bind address: {}", e))?;
    info!("Starting HTTP API server on {}", bind_addr);

    let api_server = api_server::ApiServer::new(
        repository.clone(),
        metrics,
        plugin_manager_arc.clone(),
        bind_addr,
    );

    info!("Gateway started successfully!");
    info!("  HTTP API: http://{}", bind_addr_str);
    info!("  Press Ctrl+C to stop");

    tokio::select! {
        _ = collector_handle => {
            warn!("Collector task finished");
        }
        res = api_server.run() => {
            if let Err(e) = res {
                error!("API server error: {}", e);
            }
            warn!("API server task finished");
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Shutdown signal received, stopping gateway...");
        }
    }

    info!("Gateway stopped.");
    Ok(())
}
