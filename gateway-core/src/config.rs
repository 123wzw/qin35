use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConfig {
    pub http: HttpConfig,
    pub database: DatabaseConfig,
    pub plugins: PluginsConfig,
    pub stream: StreamConfig,
    pub devices: Vec<DeviceEntryConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpConfig {
    pub bind_address: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginsConfig {
    pub directory: PathBuf,
    pub enabled: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamConfig {
    pub window_size_seconds: u64,
    pub window_slide_seconds: u64,
    #[serde(default = "default_window_ttl_seconds")]
    pub window_ttl_seconds: u64,
}

fn default_window_ttl_seconds() -> u64 {
    300
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceEntryConfig {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub tags: Vec<TagEntryConfig>,
    pub extra: Option<std::collections::HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagEntryConfig {
    pub name: String,
    pub address: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub read_interval_ms: u64,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            http: HttpConfig {
                bind_address: "0.0.0.0".to_string(),
                port: 8080,
            },
            database: DatabaseConfig {
                url: "postgres://postgres:password@localhost:5432/iot_gateway".to_string(),
                max_connections: 10,
            },
            plugins: PluginsConfig {
                directory: PathBuf::from("./plugins"),
                enabled: vec![],
            },
            stream: StreamConfig {
                window_size_seconds: 5,
                window_slide_seconds: 5,
                window_ttl_seconds: 300,
            },
            devices: vec![],
        }
    }
}
