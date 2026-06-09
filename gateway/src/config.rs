use gateway_core::GatewayConfig;
use gateway_core::GatewayError;
use std::path::Path;

pub fn load_config<P: AsRef<Path>>(path: P) -> Result<GatewayConfig, GatewayError> {
    let content = std::fs::read_to_string(path)
        .map_err(GatewayError::IoError)?;

    let config: GatewayConfig = toml::from_str(&content)
        .map_err(|e| GatewayError::ConfigError(format!("Failed to parse config: {}", e)))?;

    Ok(config)
}
