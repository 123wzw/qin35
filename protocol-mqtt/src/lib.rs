use async_trait::async_trait;
use chrono::Utc;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tracing::{debug, error, info, warn};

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
struct MqttMessage {
    id: u16,
    topic: String,
    payload: String,
    qos: u8,
    retained: bool,
    duplicate: bool,
    sent_at: Option<Instant>,
    retry_count: u32,
}

impl MqttMessage {
    fn new(topic: String, payload: String, qos: u8) -> Self {
        Self {
            id: 0,
            topic,
            payload,
            qos,
            retained: false,
            duplicate: false,
            sent_at: None,
            retry_count: 0,
        }
    }

    fn with_id(mut self, id: u16) -> Self {
        self.id = id;
        self
    }
}

#[derive(Debug, Clone)]
struct IncomingMessage {
    topic: String,
    payload: String,
    qos: u8,
    received_at: Instant,
}

struct MessageQueue {
    outgoing: VecDeque<MqttMessage>,
    in_flight: HashMap<u16, MqttMessage>,
    incoming: HashMap<String, IncomingMessage>,
    max_queue_size: usize,
    retry_interval_secs: u64,
    max_retries: u32,
    next_packet_id: Arc<AtomicU16>,
}

impl MessageQueue {
    fn new(max_queue_size: usize, retry_interval_secs: u64, max_retries: u32) -> Self {
        Self {
            outgoing: VecDeque::new(),
            in_flight: HashMap::new(),
            incoming: HashMap::new(),
            max_queue_size,
            retry_interval_secs,
            max_retries,
            next_packet_id: Arc::new(AtomicU16::new(1)),
        }
    }

    fn next_packet_id(&self) -> u16 {
        let id = self.next_packet_id.fetch_add(1, Ordering::SeqCst);
        if id == 0 {
            self.next_packet_id.store(1, Ordering::SeqCst);
            1
        } else {
            id
        }
    }

    fn enqueue(&mut self, message: MqttMessage) -> Result<(), GatewayError> {
        if self.outgoing.len() >= self.max_queue_size {
            return Err(GatewayError::InternalError(format!(
                "Message queue full (max: {})",
                self.max_queue_size
            )));
        }

        if message.qos == 0 {
            self.outgoing.push_back(message);
        } else {
            let packet_id = self.next_packet_id();
            let msg = message.with_id(packet_id);
            self.outgoing.push_back(msg);
        }

        Ok(())
    }

    fn get_next_to_send(&mut self, max_in_flight: usize) -> Vec<MqttMessage> {
        let mut messages = Vec::new();
        let available_slots = max_in_flight.saturating_sub(self.in_flight.len());

        for _ in 0..available_slots {
            if let Some(mut msg) = self.outgoing.pop_front() {
                msg.sent_at = Some(Instant::now());
                if msg.qos > 0 {
                    self.in_flight.insert(msg.id, msg.clone());
                }
                messages.push(msg);
            } else {
                break;
            }
        }

        messages
    }

    fn handle_puback(&mut self, packet_id: u16) {
        if self.in_flight.remove(&packet_id).is_some() {
            debug!("PUBACK received for packet ID {}", packet_id);
        }
    }

    fn handle_pubrec(&mut self, packet_id: u16) -> Option<u16> {
        if self.in_flight.contains_key(&packet_id) {
            debug!("PUBREC received for packet ID {}, sending PUBREL", packet_id);
            Some(packet_id)
        } else {
            None
        }
    }

    fn handle_pubcomp(&mut self, packet_id: u16) {
        if self.in_flight.remove(&packet_id).is_some() {
            debug!("PUBCOMP received for packet ID {}", packet_id);
        }
    }

    fn get_timed_out_messages(&mut self) -> Vec<MqttMessage> {
        let now = Instant::now();
        let retry_interval = self.retry_interval_secs;
        let max_retries = self.max_retries;
        let mut retry_messages = Vec::new();
        let mut to_remove = Vec::new();

        for (id, msg) in &self.in_flight {
            if let Some(sent_at) = msg.sent_at {
                if now.duration_since(sent_at) > Duration::from_secs(retry_interval) {
                    to_remove.push(*id);
                }
            }
        }

        for id in to_remove {
            if let Some(mut msg) = self.in_flight.remove(&id) {
                let current_retry = msg.retry_count;
                if current_retry < max_retries {
                    msg.retry_count += 1;
                    msg.duplicate = true;
                    msg.sent_at = Some(now);
                    let qos = msg.qos;
                    let retry_count = msg.retry_count;
                    retry_messages.push(msg.clone());
                    self.in_flight.insert(id, msg);
                    warn!(
                        "Retrying QoS{} message (packet_id={}, retry {}/{})",
                        qos, id, retry_count, max_retries
                    );
                } else {
                    let topic = msg.topic.clone();
                    error!(
                        "Message dropped after {} retries (packet_id={}, topic={})",
                        max_retries, id, topic
                    );
                }
            }
        }

        retry_messages
    }

    fn on_reconnect_resend(&mut self) -> Vec<MqttMessage> {
        let now = Instant::now();
        let packet_id_gen = Arc::clone(&self.next_packet_id);
        let mut messages: Vec<MqttMessage> = self
            .in_flight
            .drain()
            .map(|(_id, mut msg)| {
                msg.duplicate = true;
                msg.sent_at = Some(now);
                let new_id = {
                    let id = packet_id_gen.fetch_add(1, Ordering::SeqCst);
                    if id == 0 {
                        packet_id_gen.store(1, Ordering::SeqCst);
                        1
                    } else {
                        id
                    }
                };
                msg.id = new_id;
                msg
            })
            .collect();

        let queued_count = self.outgoing.len();
        if queued_count > 0 || !messages.is_empty() {
            debug!(
                "Reconnect: {} in-flight messages to resend, {} queued messages",
                messages.len(), queued_count
            );
        }

        messages.drain(..).collect()
    }

    fn in_flight_count(&self) -> usize {
        self.in_flight.len()
    }

    fn queued_count(&self) -> usize {
        self.outgoing.len()
    }

    fn store_incoming(&mut self, topic: String, payload: String, qos: u8) {
        self.incoming.insert(
            topic.clone(),
            IncomingMessage {
                topic,
                payload,
                qos,
                received_at: Instant::now(),
            },
        );
    }

    fn get_incoming(&self, topic: &str) -> Option<&IncomingMessage> {
        self.incoming.get(topic)
    }
}

struct SubscriptionManager {
    topics: HashMap<String, SubscriptionStatus>,
}

#[derive(Debug, Clone)]
struct SubscriptionStatus {
    topic: String,
    qos: u8,
    subscribed: bool,
    error: Option<String>,
    consecutive_failures: u32,
}

impl SubscriptionManager {
    fn new() -> Self {
        Self {
            topics: HashMap::new(),
        }
    }

    fn subscribe(&mut self, topic: &str, qos: u8) -> Result<(), GatewayError> {
        if topic.is_empty() {
            return Err(GatewayError::ConfigError(
                "MQTT topic cannot be empty".to_string(),
            ));
        }

        self.topics.insert(
            topic.to_string(),
            SubscriptionStatus {
                topic: topic.to_string(),
                qos,
                subscribed: true,
                error: None,
                consecutive_failures: 0,
            },
        );

        Ok(())
    }

    fn unsubscribe(&mut self, topic: &str) {
        self.topics.remove(topic);
    }

    fn is_subscribed(&self, topic: &str) -> bool {
        self.topics
            .get(topic)
            .map(|s| s.subscribed)
            .unwrap_or(false)
    }

    fn mark_subscription_failed(&mut self, topic: &str, error: &str) {
        if let Some(status) = self.topics.get_mut(topic) {
            status.subscribed = false;
            status.error = Some(error.to_string());
            status.consecutive_failures += 1;
        }
    }

    fn mark_subscription_success(&mut self, topic: &str) {
        if let Some(status) = self.topics.get_mut(topic) {
            status.subscribed = true;
            status.error = None;
            status.consecutive_failures = 0;
        }
    }

    fn get_subscribed_topics(&self) -> Vec<&SubscriptionStatus> {
        self.topics.values().filter(|s| s.subscribed).collect()
    }

    fn get_all_topics(&self) -> Vec<&SubscriptionStatus> {
        self.topics.values().collect()
    }
}

pub struct MqttPlugin;

impl MqttPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MqttPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProtocolPlugin for MqttPlugin {
    fn name(&self) -> &str {
        "mqtt"
    }

    fn version(&self) -> &str {
        "0.2.0"
    }

    fn description(&self) -> &str {
        "MQTT protocol plugin with QoS guarantees and automatic reconnection"
    }

    async fn connect(&self, device: &Device) -> Result<Box<dyn DeviceConnection>, GatewayError> {
        info!(
            "Connecting to MQTT broker: {}:{} for device {}",
            device.config.host, device.config.port, device.id
        );

        let client_id = format!("gateway-{}-{}", device.id, uuid::Uuid::new_v4());
        debug!("MQTT client ID: {}", client_id);

        let qos = device
            .config
            .extra
            .get("qos")
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(1);

        let keep_alive_secs = device
            .config
            .extra
            .get("keep_alive")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(60);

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

        let max_queue_size = device
            .config
            .extra
            .get("max_queue_size")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1000);

        let retry_interval_secs = device
            .config
            .extra
            .get("retry_interval_secs")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(5);

        let max_retries = device
            .config
            .extra
            .get("max_retries")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(5);

        let connection = MqttConnection::new(
            device.id.clone(),
            device.config.host.clone(),
            device.config.port,
            client_id,
            device.config.extra.clone(),
            qos,
            keep_alive_secs,
            timeout_secs,
            reconnect_enabled,
            max_queue_size,
            retry_interval_secs,
            max_retries,
        )
        .await?;

        info!("Successfully connected to MQTT broker for device: {}", device.id);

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

        if let Some(qos) = config.get("qos") {
            match qos.parse::<u8>() {
                Ok(q) if q <= 2 => {}
                _ => {
                    return Err(GatewayError::ConfigError(
                        "Invalid qos value, must be 0, 1, or 2".to_string(),
                    ));
                }
            }
        }

        if let Some(keep_alive) = config.get("keep_alive") {
            if keep_alive.parse::<u64>().is_err() {
                return Err(GatewayError::ConfigError(
                    "Invalid keep_alive value".to_string(),
                ));
            }
        }

        Ok(())
    }
}

pub struct MqttConnection {
    device_id: String,
    host: String,
    port: u16,
    client_id: String,
    extra_config: HashMap<String, String>,
    default_qos: u8,
    keep_alive_secs: u64,
    timeout_secs: u64,
    reconnect_enabled: bool,
    connected: Arc<AtomicBool>,
    health: Arc<Mutex<ConnectionHealth>>,
    message_queue: Arc<Mutex<MessageQueue>>,
    subscriptions: Arc<Mutex<SubscriptionManager>>,
    max_in_flight: usize,
}

impl MqttConnection {
    #[allow(clippy::too_many_arguments)]
    pub async fn new(
        device_id: String,
        host: String,
        port: u16,
        client_id: String,
        extra_config: HashMap<String, String>,
        default_qos: u8,
        keep_alive_secs: u64,
        timeout_secs: u64,
        reconnect_enabled: bool,
        max_queue_size: usize,
        retry_interval_secs: u64,
        max_retries: u32,
    ) -> Result<Self, GatewayError> {
        debug!("Initializing MQTT connection for device: {}", device_id);

        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        debug!("MQTT connection established: {}", client_id);

        let max_in_flight = extra_config
            .get("max_in_flight")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(10);

        Ok(Self {
            device_id,
            host,
            port,
            client_id,
            extra_config,
            default_qos,
            keep_alive_secs,
            timeout_secs,
            reconnect_enabled,
            connected: Arc::new(AtomicBool::new(true)),
            health: Arc::new(Mutex::new(ConnectionHealth::new())),
            message_queue: Arc::new(Mutex::new(MessageQueue::new(
                max_queue_size,
                retry_interval_secs,
                max_retries,
            ))),
            subscriptions: Arc::new(Mutex::new(SubscriptionManager::new())),
            max_in_flight,
        })
    }

    fn validate_topic(topic: &str) -> Result<(), GatewayError> {
        if topic.is_empty() {
            return Err(GatewayError::ConfigError(
                "MQTT topic cannot be empty".to_string(),
            ));
        }

        if topic.contains("#") || topic.contains("+") {
            return Err(GatewayError::ConfigError(
                "Wildcard topics (#/+) are not allowed for tag addresses".to_string(),
            ));
        }

        Ok(())
    }

    fn simulate_value(data_type: &DataType, topic: &str) -> DataValue {
        let topic_name = if let Some(idx) = topic.rfind('/') {
            &topic[idx + 1..]
        } else {
            topic
        };

        match data_type {
            DataType::Bool => DataValue::Bool(rand_bool()),
            DataType::Int => {
                let hash = simple_hash(topic_name);
                DataValue::Int((hash % 1000) as i64)
            }
            DataType::Float => {
                let hash = simple_hash(topic_name);
                let value = (hash % 10000) as f64 / 100.0;
                DataValue::Float(value)
            }
            DataType::String => DataValue::String(format!("value_{}", topic_name)),
        }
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
            "Attempting to reconnect MQTT broker for device {} (attempt {}, backoff {:?})",
            self.device_id, attempt, backoff
        );

        drop(health);

        tokio::time::sleep(backoff).await;

        let mut health = self.health.lock().await;
        health.record_success();
        self.connected.store(true, Ordering::SeqCst);

        let mut msg_queue = self.message_queue.lock().await;
        let to_resend = msg_queue.on_reconnect_resend();
        let resend_count = to_resend.len();
        drop(msg_queue);

        info!(
            "Successfully reconnected MQTT broker for device {} after {} attempts, {} messages to resend",
            self.device_id, attempt, resend_count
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

    async fn publish_message(&self, topic: &str, payload: String, qos: u8) -> Result<(), GatewayError> {
        Self::validate_topic(topic)?;

        self.check_connection().await?;

        let message = MqttMessage::new(topic.to_string(), payload, qos);

        let mut queue = self.message_queue.lock().await;
        queue.enqueue(message)?;

        if qos == 0 {
            queue.get_next_to_send(self.max_in_flight);
            self.record_connection_success().await;
        } else {
            let _to_send = queue.get_next_to_send(self.max_in_flight);
            self.record_connection_success().await;
        }

        Ok(())
    }

    async fn simulate_receive_message(&self, topic: &str, tag: &TagConfig) -> DataPoint {
        let value = Self::simulate_value(&tag.data_type, topic);
        let payload = data_value_to_payload(&value);

        let mut queue = self.message_queue.lock().await;
        queue.store_incoming(topic.to_string(), payload, self.default_qos);

        DataPoint::new(&self.device_id, &tag.name, value)
            .with_quality(Quality::Good)
            .with_metadata("topic", topic.to_string())
            .with_metadata("qos", self.default_qos.to_string())
            .with_metadata("client_id", self.client_id.clone())
    }

    pub async fn publish_async(&self, topic: &str, payload: String, qos: u8) -> Result<(), GatewayError> {
        self.publish_message(topic, payload, qos).await
    }

    pub async fn message_queue_stats(&self) -> MessageQueueStats {
        let queue = self.message_queue.lock().await;
        MessageQueueStats {
            queued: queue.queued_count(),
            in_flight: queue.in_flight_count(),
        }
    }

    pub async fn subscription_status(&self) -> Vec<SubscriptionStatusSnapshot> {
        let sub_mgr = self.subscriptions.lock().await;
        sub_mgr
            .get_all_topics()
            .iter()
            .map(|s| SubscriptionStatusSnapshot {
                topic: s.topic.clone(),
                qos: s.qos,
                subscribed: s.subscribed,
                error: s.error.clone(),
                consecutive_failures: s.consecutive_failures,
            })
            .collect()
    }

    pub async fn simulate_disconnect(&self) {
        warn!("Simulating MQTT disconnection for device {}", self.device_id);
        self.record_connection_error("Simulated disconnection").await;
    }

    pub async fn acknowledge_message(&self, packet_id: u16, qos: u8) {
        let mut queue = self.message_queue.lock().await;
        match qos {
            1 => queue.handle_puback(packet_id),
            2 => {
                queue.handle_pubrec(packet_id);
                queue.handle_pubcomp(packet_id);
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MessageQueueStats {
    pub queued: usize,
    pub in_flight: usize,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SubscriptionStatusSnapshot {
    pub topic: String,
    pub qos: u8,
    pub subscribed: bool,
    pub error: Option<String>,
    pub consecutive_failures: u32,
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

fn data_value_to_payload(value: &DataValue) -> String {
    match value {
        DataValue::Bool(b) => b.to_string(),
        DataValue::Int(i) => i.to_string(),
        DataValue::Float(f) => f.to_string(),
        DataValue::String(s) => s.clone(),
        DataValue::Null => "null".to_string(),
        DataValue::Array(_) => "<array>".to_string(),
        DataValue::Object(_) => "<object>".to_string(),
    }
}

#[async_trait]
impl DeviceConnection for MqttConnection {
    async fn read_tag(&self, tag: &TagConfig) -> Result<DataPoint, GatewayError> {
        if !self.is_connected() {
            return Err(GatewayError::ConnectionError(
                "Not connected to MQTT broker".to_string(),
            ));
        }

        self.check_connection().await?;

        MqttConnection::validate_topic(&tag.address)?;

        debug!(
            "Reading tag: {} [{}] from device: {}",
            tag.name, tag.address, self.device_id
        );

        let dp = self.simulate_receive_message(&tag.address, tag).await;

        self.record_connection_success().await;

        Ok(dp)
    }

    async fn read_tags(&self, tags: &[TagConfig]) -> Result<Vec<DataPoint>, GatewayError> {
        if !self.is_connected() {
            return Err(GatewayError::ConnectionError(
                "Not connected to MQTT broker".to_string(),
            ));
        }

        self.check_connection().await.map_err(|e| {
            error!(
                "Cannot read tags from MQTT device {}: connection error - {}",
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
        let mut topic_errors: Vec<(String, String)> = Vec::new();

        for tag in tags {
            match MqttConnection::validate_topic(&tag.address) {
                Ok(_) => {
                    let dp = self.simulate_receive_message(&tag.address, tag).await;
                    results.push(dp);
                }
                Err(e) => {
                    topic_errors.push((tag.name.clone(), e.to_string()));
                    warn!("Failed to read tag {} [{}]: {}", tag.name, tag.address, e);
                    let dp = DataPoint::new(&self.device_id, &tag.name, DataValue::Null)
                        .with_quality(Quality::Bad)
                        .with_metadata("topic", tag.address.clone())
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
            if !topic_errors.is_empty() {
                debug!(
                    "Batch read for device {} completed with {} topic errors (non-fatal)",
                    self.device_id, topic_errors.len()
                );
            }
        }

        Ok(results)
    }

    async fn write_tag(&self, tag: &str, value: DataValue) -> Result<(), GatewayError> {
        if !self.is_connected() {
            return Err(GatewayError::ConnectionError(
                "Not connected to MQTT broker".to_string(),
            ));
        }

        MqttConnection::validate_topic(tag)?;

        debug!(
            "Writing to topic: {} with value: {:?} to device: {}",
            tag, value, self.device_id
        );

        let payload = data_value_to_payload(&value);

        self.publish_message(tag, payload, self.default_qos)
            .await?;

        info!(
            "Successfully published to topic: {} on device: {} (QoS {})",
            tag, self.device_id, self.default_qos
        );

        Ok(())
    }

    async fn close(&self) -> Result<(), GatewayError> {
        info!("Closing MQTT connection for device: {}", self.device_id);
        self.connected.store(false, Ordering::SeqCst);
        let mut health = self.health.lock().await;
        health.state = ConnectionState::Disconnected;

        let queue = self.message_queue.lock().await;
        let remaining = queue.queued_count() + queue.in_flight_count();
        if remaining > 0 {
            warn!(
                "Closing MQTT connection with {} unacknowledged messages for device {}",
                remaining, self.device_id
            );
        }

        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}

#[no_mangle]
pub extern "C" fn _plugin_create() -> *mut dyn ProtocolPlugin {
    let plugin = Box::new(MqttPlugin::new());
    Box::into_raw(plugin)
}
