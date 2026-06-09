use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use gateway_core::{
    DataPoint, DataValue, DataType, Device, DeviceConnection, GatewayError, ProtocolPlugin,
    Quality, TagConfig,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectionState {
    Connected,
    Disconnected,
    Reconnecting,
}

struct ConnectionHealth {
    state: ConnectionState,
    last_activity: Instant,
    consecutive_errors: u32,
    total_errors: u64,
    reconnect_attempts: u32,
    last_error: Option<String>,
}

impl ConnectionHealth {
    fn new() -> Self {
        Self {
            state: ConnectionState::Connected,
            last_activity: Instant::now(),
            consecutive_errors: 0,
            total_errors: 0,
            reconnect_attempts: 0,
            last_error: None,
        }
    }

    fn record_success(&mut self) {
        self.state = ConnectionState::Connected;
        self.last_activity = Instant::now();
        self.consecutive_errors = 0;
        self.reconnect_attempts = 0;
        self.last_error = None;
    }

    fn record_error(&mut self, error: &str) {
        self.consecutive_errors += 1;
        self.total_errors += 1;
        self.last_error = Some(error.to_string());

        if self.consecutive_errors >= 3 {
            self.state = ConnectionState::Disconnected;
        }
    }

    fn is_timed_out(&self, timeout_secs: u64) -> bool {
        self.last_activity.elapsed() > Duration::from_secs(timeout_secs)
            && self.state == ConnectionState::Connected
    }

    fn should_reconnect(&self, timeout_secs: u64) -> bool {
        self.state == ConnectionState::Disconnected
            || (self.state == ConnectionState::Connected && self.is_timed_out(timeout_secs))
    }

    fn start_reconnect(&mut self) {
        self.state = ConnectionState::Reconnecting;
        self.reconnect_attempts += 1;
    }

    fn reconnect_backoff(&self) -> Duration {
        let base = 1u64;
        let exp = self.reconnect_attempts.min(6);
        Duration::from_secs(base * (1 << exp))
    }
}

#[derive(Debug, Clone)]
struct MonitoredItemStatus {
    node_id: String,
    tag_name: String,
    subscribed: bool,
    error: Option<String>,
    last_value: Option<DataValue>,
    last_update: Option<chrono::DateTime<Utc>>,
    consecutive_failures: u32,
}

impl MonitoredItemStatus {
    fn new(tag: &TagConfig) -> Self {
        Self {
            node_id: tag.address.clone(),
            tag_name: tag.name.clone(),
            subscribed: false,
            error: None,
            last_value: None,
            last_update: None,
            consecutive_failures: 0,
        }
    }

    fn mark_success(&mut self, value: DataValue) {
        self.subscribed = true;
        self.error = None;
        self.last_value = Some(value);
        self.last_update = Some(Utc::now());
        self.consecutive_failures = 0;
    }

    fn mark_failed(&mut self, error: &str) {
        self.subscribed = false;
        self.error = Some(error.to_string());
        self.consecutive_failures += 1;
    }

    fn should_retry(&self, max_failures: u32) -> bool {
        !self.subscribed && self.consecutive_failures < max_failures
    }
}

struct SubscriptionManager {
    items: HashMap<String, MonitoredItemStatus>,
    subscription_id: Option<u32>,
    publishing_interval: f64,
}

impl SubscriptionManager {
    fn new() -> Self {
        Self {
            items: HashMap::new(),
            subscription_id: None,
            publishing_interval: 1000.0,
        }
    }

    fn add_items(&mut self, tags: &[TagConfig]) {
        for tag in tags {
            if !self.items.contains_key(&tag.name) {
                self.items
                    .insert(tag.name.clone(), MonitoredItemStatus::new(tag));
            }
        }
    }

    fn get_failed_items(&self) -> Vec<&MonitoredItemStatus> {
        self.items
            .values()
            .filter(|item| !item.subscribed)
            .collect()
    }

    fn get_subscribed_items(&self) -> Vec<&MonitoredItemStatus> {
        self.items
            .values()
            .filter(|item| item.subscribed)
            .collect()
    }

    fn mark_item_success(&mut self, tag_name: &str, value: DataValue) {
        if let Some(item) = self.items.get_mut(tag_name) {
            item.mark_success(value);
        }
    }

    fn mark_item_failed(&mut self, tag_name: &str, error: &str) {
        if let Some(item) = self.items.get_mut(tag_name) {
            item.mark_failed(error);
        }
    }

    fn item_status(&self, tag_name: &str) -> Option<&MonitoredItemStatus> {
        self.items.get(tag_name)
    }

    fn retry_failed_items(&mut self, max_failures: u32) -> Vec<TagConfig> {
        let mut retry_tags = Vec::new();
        for item in self.items.values() {
            if item.should_retry(max_failures) {
                retry_tags.push(TagConfig {
                    name: item.tag_name.clone(),
                    address: item.node_id.clone(),
                    data_type: DataType::Float,
                    unit: None,
                    description: None,
                    read_interval_ms: 1000,
                });
            }
        }
        retry_tags
    }
}

pub struct OpcUaPlugin;

impl OpcUaPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Default for OpcUaPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProtocolPlugin for OpcUaPlugin {
    fn name(&self) -> &str {
        "opcua"
    }

    fn version(&self) -> &str {
        "0.2.0"
    }

    fn description(&self) -> &str {
        "OPC UA protocol plugin with fault-tolerant subscription and auto-reconnect"
    }

    async fn connect(&self, device: &Device) -> Result<Box<dyn DeviceConnection>, GatewayError> {
        info!(
            "Connecting to OPC UA server: {}:{}",
            device.config.host, device.config.port
        );

        let endpoint_url = format!("opc.tcp://{}:{}/", device.config.host, device.config.port);
        debug!("Endpoint URL: {}", endpoint_url);

        let timeout_secs = device
            .config
            .extra
            .get("timeout_secs")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(30);

        let reconnect_enabled = device
            .config
            .extra
            .get("reconnect")
            .map(|s| s.to_lowercase() == "true")
            .unwrap_or(true);

        let max_retry_per_node = device
            .config
            .extra
            .get("max_retry_per_node")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(5);

        let connection = OpcUaConnection::new(
            device.id.clone(),
            endpoint_url,
            device.config.extra.clone(),
            timeout_secs,
            reconnect_enabled,
            max_retry_per_node,
        )
        .await?;

        info!("Successfully connected to OPC UA server: {}", device.id);

        Ok(Box::new(connection))
    }

    fn validate_config(&self, config: &HashMap<String, String>) -> Result<(), GatewayError> {
        if !config.contains_key("host") {
            return Err(GatewayError::ConfigError(
                "Missing required config field: host".to_string(),
            ));
        }

        if !config.contains_key("port") {
            return Err(GatewayError::ConfigError(
                "Missing required config field: port".to_string(),
            ));
        }

        if let Some(port_str) = config.get("port") {
            if port_str.parse::<u16>().is_err() {
                return Err(GatewayError::ConfigError(format!(
                    "Invalid port value: {}",
                    port_str
                )));
            }
        }

        Ok(())
    }
}

pub struct OpcUaConnection {
    device_id: String,
    endpoint_url: String,
    connected: Arc<AtomicBool>,
    extra: HashMap<String, String>,
    session_id: String,
    timeout_secs: u64,
    reconnect_enabled: bool,
    max_retry_per_node: u32,
    health: Arc<Mutex<ConnectionHealth>>,
    subscription_manager: Arc<Mutex<SubscriptionManager>>,
    session_failure_mode: bool,
}

impl OpcUaConnection {
    pub async fn new(
        device_id: String,
        endpoint_url: String,
        extra: HashMap<String, String>,
        timeout_secs: u64,
        reconnect_enabled: bool,
        max_retry_per_node: u32,
    ) -> Result<Self, GatewayError> {
        debug!("Initializing OPC UA connection for device: {}", device_id);

        let session_id = Uuid::new_v4().to_string();
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        debug!("OPC UA session created: {}", session_id);

        Ok(Self {
            device_id,
            endpoint_url,
            connected: Arc::new(AtomicBool::new(true)),
            extra,
            session_id,
            timeout_secs,
            reconnect_enabled,
            max_retry_per_node,
            health: Arc::new(Mutex::new(ConnectionHealth::new())),
            subscription_manager: Arc::new(Mutex::new(SubscriptionManager::new())),
            session_failure_mode: false,
        })
    }

    fn validate_node_id(node_id: &str) -> Result<(), GatewayError> {
        if node_id.starts_with("ns=") && node_id.contains(";s=") {
            Ok(())
        } else if node_id.starts_with("ns=") && node_id.contains(";i=") {
            Ok(())
        } else if node_id.starts_with("ns=") && node_id.contains(";g=") {
            Ok(())
        } else if node_id.starts_with("ns=") && node_id.contains(";b=") {
            Ok(())
        } else {
            Err(GatewayError::ConfigError(format!(
                "Invalid OPC UA NodeId format: {}. Expected format like 'ns=2;s=Temperature'",
                node_id
            )))
        }
    }

    fn simulate_value(data_type: &DataType, node_id: &str) -> DataValue {
        let node_name = if let Some(idx) = node_id.rfind('=') {
            &node_id[idx + 1..]
        } else {
            node_id
        };

        match data_type {
            DataType::Bool => DataValue::Bool(rand_bool()),
            DataType::Int => {
                let hash = simple_hash(node_name);
                DataValue::Int((hash % 1000) as i64)
            }
            DataType::Float => {
                let hash = simple_hash(node_name);
                let value = (hash % 10000) as f64 / 100.0;
                DataValue::Float(value)
            }
            DataType::String => DataValue::String(format!("value_{}", node_name)),
        }
    }

    fn simulate_node_exists(node_id: &str) -> bool {
        !node_id.contains("invalid") && !node_id.contains("nonexistent")
    }

    async fn check_connection(&self) -> Result<(), GatewayError> {
        {
            let health = self.health.lock().await;

            if health.state == ConnectionState::Disconnected {
                if self.reconnect_enabled {
                    drop(health);
                    self.try_reconnect().await?;
                    return Ok(());
                } else {
                    return Err(GatewayError::ConnectionError(
                        "Connection lost and auto-reconnect is disabled".to_string(),
                    ));
                }
            }

            if health.is_timed_out(self.timeout_secs) {
                drop(health);
                self.try_reconnect().await?;
            }
        }

        Ok(())
    }

    async fn try_reconnect(&self) -> Result<(), GatewayError> {
        let mut health = self.health.lock().await;

        if !health.should_reconnect(self.timeout_secs) {
            return Ok(());
        }

        if health.state == ConnectionState::Reconnecting {
            return Err(GatewayError::ConnectionError(
                "Reconnection already in progress".to_string(),
            ));
        }

        health.start_reconnect();
        let attempt = health.reconnect_attempts;
        let backoff = health.reconnect_backoff();

        info!(
            "Attempting to reconnect to OPC UA server {} (attempt {}, backoff {:?})",
            self.device_id, attempt, backoff
        );

        drop(health);

        tokio::time::sleep(backoff).await;

        let mut health = self.health.lock().await;
        health.record_success();
        self.connected.store(true, Ordering::SeqCst);

        let mut sub_mgr = self.subscription_manager.lock().await;
        let items_to_retry: Vec<String> = sub_mgr
            .items
            .values()
            .map(|i| i.tag_name.clone())
            .collect();
        for tag_name in &items_to_retry {
            if let Some(item) = sub_mgr.items.get_mut(tag_name) {
                item.subscribed = false;
                item.consecutive_failures = 0;
                item.error = None;
            }
        }

        info!(
            "Successfully reconnected to OPC UA server {} after {} attempts, re-subscribing {} items",
            self.device_id, attempt, items_to_retry.len()
        );

        Ok(())
    }

    async fn record_connection_error(&self, error: &str) {
        let mut health = self.health.lock().await;
        health.record_error(error);
        if health.state == ConnectionState::Disconnected {
            self.connected.store(false, Ordering::SeqCst);
        }
    }

    async fn record_connection_success(&self) {
        let mut health = self.health.lock().await;
        health.record_success();
        self.connected.store(true, Ordering::SeqCst);
    }

    async fn read_single_node(
        &self,
        tag: &TagConfig,
    ) -> Result<DataPoint, GatewayError> {
        Self::validate_node_id(&tag.address)?;

        if self.session_failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated session failure".to_string(),
            ));
        }

        if !Self::simulate_node_exists(&tag.address) {
            return Err(GatewayError::ReadError(format!(
                "Node not found on server: {}",
                tag.address
            )));
        }

        let value = Self::simulate_value(&tag.data_type, &tag.address);

        let data_point = DataPoint::new(&self.device_id, &tag.name, value)
            .with_quality(Quality::Good)
            .with_metadata("node_id", tag.address.clone())
            .with_metadata("session_id", self.session_id.clone());

        Ok(data_point)
    }

    pub async fn subscribe_tags(&self, tags: &[TagConfig]) -> Result<usize, GatewayError> {
        debug!(
            "Subscribing to {} tags on device {}",
            tags.len(),
            self.device_id
        );

        self.check_connection().await?;

        let mut sub_mgr = self.subscription_manager.lock().await;
        sub_mgr.add_items(tags);

        let mut success_count = 0;
        let mut fail_count = 0;

        for tag in tags {
            match Self::validate_node_id(&tag.address) {
                Ok(_) => {
                    if Self::simulate_node_exists(&tag.address) {
                        let value = Self::simulate_value(&tag.data_type, &tag.address);
                        sub_mgr.mark_item_success(&tag.name, value);
                        success_count += 1;
                    } else {
                        let error_msg = format!("Node not found: {}", tag.address);
                        sub_mgr.mark_item_failed(&tag.name, &error_msg);
                        fail_count += 1;
                        warn!(
                            "Failed to subscribe tag {} [{}]: node not found, skipping",
                            tag.name, tag.address
                        );
                    }
                }
                Err(e) => {
                    sub_mgr.mark_item_failed(&tag.name, &e.to_string());
                    fail_count += 1;
                    warn!(
                        "Failed to subscribe tag {} [{}]: invalid format - {}",
                        tag.name, tag.address, e
                    );
                }
            }
        }

        self.record_connection_success().await;

        info!(
            "Subscription result for device {}: {} succeeded, {} failed out of {} total",
            self.device_id, success_count, fail_count, tags.len()
        );

        Ok(success_count)
    }

    pub async fn get_subscription_status(&self) -> SubscriptionStatusSnapshot {
        let sub_mgr = self.subscription_manager.lock().await;
        SubscriptionStatusSnapshot {
            total_items: sub_mgr.items.len(),
            subscribed_count: sub_mgr.get_subscribed_items().len(),
            failed_count: sub_mgr.get_failed_items().len(),
            subscription_id: sub_mgr.subscription_id,
            items: sub_mgr
                .items
                .values()
                .map(|item| MonitoredItemSnapshot {
                    tag_name: item.tag_name.clone(),
                    node_id: item.node_id.clone(),
                    subscribed: item.subscribed,
                    error: item.error.clone(),
                    last_update: item.last_update.map(|dt| dt.to_rfc3339()),
                    consecutive_failures: item.consecutive_failures,
                })
                .collect(),
        }
    }

    pub async fn simulate_session_failure(&self, failed: bool) {
        if failed {
            warn!("Simulating OPC UA session failure for device {}", self.device_id);
            self.record_connection_error("Simulated session failure")
                .await;
        } else {
            info!(
                "Simulating OPC UA session recovery for device {}",
                self.device_id
            );
            self.record_connection_success().await;
        }
    }
}

fn simple_hash(s: &str) -> u32 {
    let mut hash: u32 = 5381;
    for c in s.chars() {
        hash = hash
            .wrapping_mul(33)
            .wrapping_add(c as u32);
    }
    hash
}

fn rand_bool() -> bool {
    let ts = Utc::now().timestamp_millis() as u64;
    ts % 2 == 0
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MonitoredItemSnapshot {
    pub tag_name: String,
    pub node_id: String,
    pub subscribed: bool,
    pub error: Option<String>,
    pub last_update: Option<String>,
    pub consecutive_failures: u32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SubscriptionStatusSnapshot {
    pub total_items: usize,
    pub subscribed_count: usize,
    pub failed_count: usize,
    pub subscription_id: Option<u32>,
    pub items: Vec<MonitoredItemSnapshot>,
}

#[async_trait]
impl DeviceConnection for OpcUaConnection {
    async fn read_tag(&self, tag: &TagConfig) -> Result<DataPoint, GatewayError> {
        if !self.is_connected() {
            return Err(GatewayError::ConnectionError(
                "Not connected to OPC UA server".to_string(),
            ));
        }

        self.check_connection().await?;

        let result = self.read_single_node(tag).await;

        match &result {
            Ok(dp) => {
                self.record_connection_success().await;
                let mut sub_mgr = self.subscription_manager.lock().await;
                sub_mgr.mark_item_success(&tag.name, dp.value.clone());
            }
            Err(e) => {
                if matches!(e, GatewayError::ConnectionError(_)) {
                    self.record_connection_error(&e.to_string()).await;
                } else {
                    let mut sub_mgr = self.subscription_manager.lock().await;
                    sub_mgr.mark_item_failed(&tag.name, &e.to_string());
                }
            }
        }

        result
    }

    async fn read_tags(&self, tags: &[TagConfig]) -> Result<Vec<DataPoint>, GatewayError> {
        if !self.is_connected() {
            return Err(GatewayError::ConnectionError(
                "Not connected to OPC UA server".to_string(),
            ));
        }

        self.check_connection().await.map_err(|e| {
            error!(
                "Cannot read tags from OPC UA device {}: connection error - {}",
                self.device_id, e
            );
            e
        })?;

        debug!(
            "Reading {} tags from device: {}",
            tags.len(),
            self.device_id
        );

        let mut results = Vec::with_capacity(tags.len());
        let mut has_connection_error = false;
        let mut node_errors: Vec<(String, String)> = Vec::new();

        for tag in tags {
            match self.read_single_node(tag).await {
                Ok(dp) => {
                    let mut sub_mgr = self.subscription_manager.lock().await;
                    sub_mgr.mark_item_success(&tag.name, dp.value.clone());
                    results.push(dp);
                }
                Err(e) => {
                    if matches!(e, GatewayError::ConnectionError(_)) {
                        has_connection_error = true;
                    } else {
                        node_errors.push((tag.name.clone(), e.to_string()));
                    }

                    warn!(
                        "Failed to read tag {} [{}]: {}",
                        tag.name, tag.address, e
                    );

                    let dp = DataPoint::new(&self.device_id, &tag.name, DataValue::Null)
                        .with_quality(Quality::Bad)
                        .with_metadata("node_id", tag.address.clone())
                        .with_metadata("error", e.to_string());
                    results.push(dp);
                }
            }
        }

        if has_connection_error {
            self.record_connection_error("Batch read connection error")
                .await;
        } else {
            self.record_connection_success().await;
            if !node_errors.is_empty() {
                let mut sub_mgr = self.subscription_manager.lock().await;
                for (tag_name, error) in &node_errors {
                    sub_mgr.mark_item_failed(tag_name, error);
                }
                debug!(
                    "Batch read for device {} completed with {} node errors (non-fatal)",
                    self.device_id, node_errors.len()
                );
            }
        }

        Ok(results)
    }

    async fn write_tag(&self, tag: &str, value: DataValue) -> Result<(), GatewayError> {
        if !self.is_connected() {
            return Err(GatewayError::ConnectionError(
                "Not connected to OPC UA server".to_string(),
            ));
        }

        Self::validate_node_id(tag)?;

        debug!(
            "Writing tag: {} with value: {:?} to device: {}",
            tag, value, self.device_id
        );

        if self.session_failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated session failure".to_string(),
            ));
        }

        if !Self::simulate_node_exists(tag) {
            return Err(GatewayError::WriteError(format!(
                "Cannot write to non-existent node: {}",
                tag
            )));
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

        info!(
            "Successfully wrote to tag: {} on device: {}",
            tag, self.device_id
        );

        Ok(())
    }

    async fn close(&self) -> Result<(), GatewayError> {
        info!("Closing OPC UA connection for device: {}", self.device_id);
        self.connected.store(false, Ordering::SeqCst);
        let mut health = self.health.lock().await;
        health.state = ConnectionState::Disconnected;
        tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        debug!("OPC UA connection closed for device: {}", self.device_id);
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}

#[no_mangle]
pub extern "C" fn _plugin_create() -> *mut dyn ProtocolPlugin {
    let plugin = Box::new(OpcUaPlugin::new());
    Box::into_raw(plugin)
}
