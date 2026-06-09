use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use chrono::Utc;
use gateway_core::{
    DataPoint, DataValue, DataType, Device, DeviceConnection, GatewayError, ProtocolPlugin,
    Quality, TagConfig,
};
use tokio::sync::Mutex;
use tracing::{debug, error, info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModbusRegisterType {
    HoldingRegister,
    InputRegister,
    Coil,
    DiscreteInput,
}

#[derive(Debug, Clone)]
struct ModbusAddress {
    register_type: ModbusRegisterType,
    address: u16,
}

impl ModbusAddress {
    fn parse(address: &str) -> Result<Self, GatewayError> {
        let parts: Vec<&str> = address.split(':').collect();
        if parts.len() != 2 {
            return Err(GatewayError::ConfigError(format!(
                "Invalid Modbus address format: {}. Expected format: HR:100, IR:50, C:10, DI:20",
                address
            )));
        }

        let register_type = match parts[0].to_uppercase().as_str() {
            "HR" => ModbusRegisterType::HoldingRegister,
            "IR" => ModbusRegisterType::InputRegister,
            "C" | "COIL" => ModbusRegisterType::Coil,
            "DI" => ModbusRegisterType::DiscreteInput,
            other => {
                return Err(GatewayError::ConfigError(format!(
                    "Unknown register type: {}. Valid types: HR, IR, C, DI",
                    other
                )))
            }
        };

        let address = parts[1]
            .parse::<u16>()
            .map_err(|e| GatewayError::ConfigError(format!("Invalid address number: {}", e)))?;

        Ok(Self {
            register_type,
            address,
        })
    }
}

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

struct ModbusSimulatedData {
    holding_registers: HashMap<u16, u16>,
    input_registers: HashMap<u16, u16>,
    coils: HashMap<u16, bool>,
    discrete_inputs: HashMap<u16, bool>,
    failure_mode: bool,
}

impl ModbusSimulatedData {
    fn new() -> Self {
        let mut holding_registers = HashMap::new();
        let mut input_registers = HashMap::new();
        let mut coils = HashMap::new();
        let mut discrete_inputs = HashMap::new();

        for i in 0..100 {
            holding_registers.insert(i, (i * 10) as u16);
            input_registers.insert(i, (i * 5) as u16);
            coils.insert(i, i % 2 == 0);
            discrete_inputs.insert(i, i % 3 == 0);
        }

        Self {
            holding_registers,
            input_registers,
            coils,
            discrete_inputs,
            failure_mode: false,
        }
    }

    fn set_failure_mode(&mut self, failed: bool) {
        self.failure_mode = failed;
    }

    fn is_failed(&self) -> bool {
        self.failure_mode
    }

    fn read_holding_register(&self, addr: u16) -> Result<u16, GatewayError> {
        if self.failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated connection failure".to_string(),
            ));
        }
        self.holding_registers
            .get(&addr)
            .copied()
            .ok_or_else(|| GatewayError::ReadError(format!("Holding register {} not found", addr)))
    }

    fn read_input_register(&self, addr: u16) -> Result<u16, GatewayError> {
        if self.failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated connection failure".to_string(),
            ));
        }
        self.input_registers
            .get(&addr)
            .copied()
            .ok_or_else(|| GatewayError::ReadError(format!("Input register {} not found", addr)))
    }

    fn read_coil(&self, addr: u16) -> Result<bool, GatewayError> {
        if self.failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated connection failure".to_string(),
            ));
        }
        self.coils
            .get(&addr)
            .copied()
            .ok_or_else(|| GatewayError::ReadError(format!("Coil {} not found", addr)))
    }

    fn read_discrete_input(&self, addr: u16) -> Result<bool, GatewayError> {
        if self.failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated connection failure".to_string(),
            ));
        }
        self.discrete_inputs
            .get(&addr)
            .copied()
            .ok_or_else(|| GatewayError::ReadError(format!("Discrete input {} not found", addr)))
    }

    fn write_holding_register(&mut self, addr: u16, value: u16) -> Result<(), GatewayError> {
        if self.failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated connection failure".to_string(),
            ));
        }
        self.holding_registers.insert(addr, value);
        Ok(())
    }

    fn write_coil(&mut self, addr: u16, value: bool) -> Result<(), GatewayError> {
        if self.failure_mode {
            return Err(GatewayError::ConnectionError(
                "Simulated connection failure".to_string(),
            ));
        }
        self.coils.insert(addr, value);
        Ok(())
    }
}

pub struct ModbusPlugin;

impl ModbusPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ModbusPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ProtocolPlugin for ModbusPlugin {
    fn name(&self) -> &str {
        "modbus-tcp"
    }

    fn version(&self) -> &str {
        "0.2.0"
    }

    fn description(&self) -> &str {
        "Modbus TCP protocol plugin with connection health monitoring and auto-reconnect"
    }

    async fn connect(&self, device: &Device) -> Result<Box<dyn DeviceConnection>, GatewayError> {
        info!(
            "Connecting to Modbus TCP device: {} at {}:{}",
            device.name, device.config.host, device.config.port
        );

        let slave_id = device
            .config
            .extra
            .get("slave_id")
            .and_then(|s| s.parse::<u8>().ok())
            .unwrap_or(1);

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

        debug!("Using slave ID: {}, timeout: {}s", slave_id, timeout_secs);

        let connection = ModbusConnection {
            device_id: device.id.clone(),
            host: device.config.host.clone(),
            port: device.config.port,
            slave_id,
            timeout_secs,
            reconnect_enabled,
            connected: Arc::new(AtomicBool::new(true)),
            health: Arc::new(Mutex::new(ConnectionHealth::new())),
            simulated_data: Arc::new(Mutex::new(ModbusSimulatedData::new())),
        };

        info!("Modbus TCP connection established for device: {}", device.name);

        Ok(Box::new(connection))
    }

    fn validate_config(&self, config: &HashMap<String, String>) -> Result<(), GatewayError> {
        if !config.contains_key("host") {
            return Err(GatewayError::ConfigError(
                "Missing required config: host".to_string(),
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

        if let Some(slave_id_str) = config.get("slave_id") {
            if slave_id_str.parse::<u8>().is_err() {
                return Err(GatewayError::ConfigError(format!(
                    "Invalid slave_id value: {}",
                    slave_id_str
                )));
            }
        }

        Ok(())
    }
}

pub struct ModbusConnection {
    device_id: String,
    host: String,
    port: u16,
    slave_id: u8,
    timeout_secs: u64,
    reconnect_enabled: bool,
    connected: Arc<AtomicBool>,
    health: Arc<Mutex<ConnectionHealth>>,
    simulated_data: Arc<Mutex<ModbusSimulatedData>>,
}

impl ModbusConnection {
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
            "Attempting to reconnect to Modbus device {} (attempt {}, backoff {:?})",
            self.device_id, attempt, backoff
        );

        drop(health);

        tokio::time::sleep(backoff).await;

        let mut data = self.simulated_data.lock().await;
        data.set_failure_mode(false);

        let mut health = self.health.lock().await;
        health.record_success();
        self.connected.store(true, Ordering::SeqCst);

        info!(
            "Successfully reconnected to Modbus device {} after {} attempts",
            self.device_id, attempt
        );

        Ok(())
    }

    async fn perform_read<F, T>(&self, operation: F) -> Result<T, GatewayError>
    where
        F: FnOnce(&ModbusSimulatedData) -> Result<T, GatewayError>,
    {
        self.check_connection().await?;

        let result = {
            let data = self.simulated_data.lock().await;
            operation(&data)
        };

        match result {
            Ok(value) => {
                let mut health = self.health.lock().await;
                health.record_success();
                self.connected.store(true, Ordering::SeqCst);
                Ok(value)
            }
            Err(e) => {
                let is_conn_error = matches!(e, GatewayError::ConnectionError(_));
                let err_msg = e.to_string();

                let mut health = self.health.lock().await;
                health.record_error(&err_msg);

                if health.state == ConnectionState::Disconnected {
                    self.connected.store(false, Ordering::SeqCst);
                }

                if is_conn_error {
                    warn!(
                        "Modbus read failed for device {} (consecutive errors: {}): {}",
                        self.device_id, health.consecutive_errors, err_msg
                    );
                }

                Err(e)
            }
        }
    }

    pub fn connection_info(&self) -> ConnectionInfo {
        ConnectionInfo {
            host: self.host.clone(),
            port: self.port,
            slave_id: self.slave_id,
            timeout_secs: self.timeout_secs,
            reconnect_enabled: self.reconnect_enabled,
        }
    }

    pub async fn simulate_disconnect(&self) {
        let mut data = self.simulated_data.lock().await;
        data.set_failure_mode(true);
        let mut health = self.health.lock().await;
        health.record_error("Simulated disconnection");
        warn!("Simulated Modbus disconnection for device {}", self.device_id);
    }

    pub async fn health_snapshot(&self) -> HealthSnapshot {
        let health = self.health.lock().await;
        HealthSnapshot {
            state: format!("{:?}", health.state),
            consecutive_errors: health.consecutive_errors,
            total_errors: health.total_errors,
            reconnect_attempts: health.reconnect_attempts,
            last_activity_secs: health.last_activity.elapsed().as_secs(),
            last_error: health.last_error.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConnectionInfo {
    pub host: String,
    pub port: u16,
    pub slave_id: u8,
    pub timeout_secs: u64,
    pub reconnect_enabled: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HealthSnapshot {
    pub state: String,
    pub consecutive_errors: u32,
    pub total_errors: u64,
    pub reconnect_attempts: u32,
    pub last_activity_secs: u64,
    pub last_error: Option<String>,
}

#[async_trait]
impl DeviceConnection for ModbusConnection {
    async fn read_tag(&self, tag: &TagConfig) -> Result<DataPoint, GatewayError> {
        debug!("Reading tag: {} from address: {}", tag.name, tag.address);

        let modbus_addr = ModbusAddress::parse(&tag.address)?;

        let value = self
            .perform_read(|data| {
                let value = match modbus_addr.register_type {
                    ModbusRegisterType::HoldingRegister => {
                        let raw = data.read_holding_register(modbus_addr.address)?;
                        convert_register_value(raw, tag.data_type)
                    }
                    ModbusRegisterType::InputRegister => {
                        let raw = data.read_input_register(modbus_addr.address)?;
                        convert_register_value(raw, tag.data_type)
                    }
                    ModbusRegisterType::Coil => {
                        let raw = data.read_coil(modbus_addr.address)?;
                        DataValue::Bool(raw)
                    }
                    ModbusRegisterType::DiscreteInput => {
                        let raw = data.read_discrete_input(modbus_addr.address)?;
                        DataValue::Bool(raw)
                    }
                };
                Ok(value)
            })
            .await?;

        let data_point = DataPoint::new(self.device_id.clone(), tag.name.clone(), value)
            .with_timestamp(Utc::now())
            .with_quality(Quality::Good)
            .with_metadata("register_type", format!("{:?}", modbus_addr.register_type))
            .with_metadata("address", modbus_addr.address.to_string())
            .with_metadata("slave_id", self.slave_id.to_string());

        Ok(data_point)
    }

    async fn read_tags(&self, tags: &[TagConfig]) -> Result<Vec<DataPoint>, GatewayError> {
        debug!("Reading {} tags from device {}", tags.len(), self.device_id);

        self.check_connection().await.map_err(|e| {
            error!(
                "Cannot read tags from device {}: connection error - {}",
                self.device_id, e
            );
            e
        })?;

        let mut results = Vec::with_capacity(tags.len());
        let mut has_connection_error = false;

        for tag in tags {
            match self.read_tag(tag).await {
                Ok(dp) => results.push(dp),
                Err(e) => {
                    if matches!(e, GatewayError::ConnectionError(_)) {
                        has_connection_error = true;
                    }
                    warn!("Failed to read tag {}: {}", tag.name, e);
                    let dp = DataPoint::new(
                        self.device_id.clone(),
                        tag.name.clone(),
                        DataValue::Null,
                    )
                    .with_timestamp(Utc::now())
                    .with_quality(Quality::Bad)
                    .with_metadata("error", e.to_string())
                    .with_metadata("register_type", "Unknown")
                    .with_metadata("address", tag.address.clone());
                    results.push(dp);
                }
            }
        }

        if has_connection_error {
            let health = self.health.lock().await;
            if health.state == ConnectionState::Disconnected {
                error!(
                    "Modbus device {} is disconnected ({} consecutive errors)",
                    self.device_id, health.consecutive_errors
                );
            }
        }

        Ok(results)
    }

    async fn write_tag(&self, tag: &str, value: DataValue) -> Result<(), GatewayError> {
        debug!("Writing tag: {} with value: {:?}", tag, value);

        let modbus_addr = ModbusAddress::parse(tag)?;

        self.perform_read(|_data| Ok(()))
            .await?;

        let mut data = self.simulated_data.lock().await;

        match modbus_addr.register_type {
            ModbusRegisterType::HoldingRegister => {
                let reg_value = data_value_to_u16(&value)?;
                data.write_holding_register(modbus_addr.address, reg_value)?;
            }
            ModbusRegisterType::Coil => {
                let coil_value = match value {
                    DataValue::Bool(b) => b,
                    DataValue::Int(i) => i != 0,
                    DataValue::Float(f) => f != 0.0,
                    _ => {
                        return Err(GatewayError::WriteError(
                            "Invalid value type for coil".to_string(),
                        ))
                    }
                };
                data.write_coil(modbus_addr.address, coil_value)?;
            }
            _ => {
                return Err(GatewayError::WriteError(format!(
                    "Cannot write to register type: {:?}",
                    modbus_addr.register_type
                )))
            }
        }

        Ok(())
    }

    async fn close(&self) -> Result<(), GatewayError> {
        info!("Closing Modbus TCP connection for device: {}", self.device_id);
        self.connected.store(false, Ordering::SeqCst);
        let mut health = self.health.lock().await;
        health.state = ConnectionState::Disconnected;
        Ok(())
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }
}

fn convert_register_value(raw: u16, data_type: DataType) -> DataValue {
    match data_type {
        DataType::Bool => DataValue::Bool(raw != 0),
        DataType::Int => DataValue::Int(raw as i64),
        DataType::Float => DataValue::Float(raw as f64),
        DataType::String => DataValue::String(raw.to_string()),
    }
}

fn data_value_to_u16(value: &DataValue) -> Result<u16, GatewayError> {
    match value {
        DataValue::Int(i) => {
            if *i < 0 || *i > u16::MAX as i64 {
                Err(GatewayError::WriteError(format!(
                    "Value {} out of range for u16 register",
                    i
                )))
            } else {
                Ok(*i as u16)
            }
        }
        DataValue::Float(f) => {
            if *f < 0.0 || *f > u16::MAX as f64 {
                Err(GatewayError::WriteError(format!(
                    "Value {} out of range for u16 register",
                    f
                )))
            } else {
                Ok(*f as u16)
            }
        }
        DataValue::Bool(b) => Ok(if *b { 1 } else { 0 }),
        _ => Err(GatewayError::WriteError(
            "Cannot convert value type to u16".to_string(),
        )),
    }
}

#[no_mangle]
pub extern "C" fn _plugin_create() -> *mut dyn ProtocolPlugin {
    let plugin = ModbusPlugin::new();
    Box::into_raw(Box::new(plugin))
}
