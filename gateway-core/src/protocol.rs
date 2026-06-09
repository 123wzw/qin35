use async_trait::async_trait;
use std::collections::HashMap;
use crate::data::DataPoint;
use crate::device::{Device, TagConfig};
use crate::errors::GatewayError;

#[async_trait]
pub trait ProtocolPlugin: Send + Sync {
    fn name(&self) -> &str;
    fn version(&self) -> &str;
    fn description(&self) -> &str;

    async fn connect(&self, device: &Device) -> Result<Box<dyn DeviceConnection>, GatewayError>;

    fn validate_config(&self, config: &HashMap<String, String>) -> Result<(), GatewayError>;
}

#[async_trait]
pub trait DeviceConnection: Send + Sync {
    async fn read_tag(&self, tag: &TagConfig) -> Result<DataPoint, GatewayError>;
    async fn read_tags(&self, tags: &[TagConfig]) -> Result<Vec<DataPoint>, GatewayError>;
    async fn write_tag(&self, tag: &str, value: crate::DataValue) -> Result<(), GatewayError>;
    async fn close(&self) -> Result<(), GatewayError>;

    fn is_connected(&self) -> bool;
}

pub type PluginCreateFn = unsafe fn() -> *mut dyn ProtocolPlugin;

pub const PLUGIN_CREATE_SYMBOL: &[u8] = b"_plugin_create";
