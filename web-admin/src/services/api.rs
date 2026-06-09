use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use yew::prelude::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum DeviceStatus {
    Online,
    Offline,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: Uuid,
    pub name: String,
    pub protocol: String,
    pub status: DeviceStatus,
    pub last_seen: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AlertLevel {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    pub id: Uuid,
    pub level: AlertLevel,
    pub device: String,
    pub tag: String,
    pub message: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_devices: u32,
    pub online_devices: u32,
    pub total_data_points: u64,
    pub today_alerts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopologyNode {
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopologyLink {
    pub source: usize,
    pub target: usize,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopologyData {
    pub nodes: Vec<TopologyNode>,
    pub links: Vec<TopologyLink>,
}

pub fn get_mock_topology() -> TopologyData {
    let nodes = vec![
        TopologyNode { name: "PLC-车间A".to_string(), category: "device".to_string(), value: 100.0 },
        TopologyNode { name: "传感器-温度01".to_string(), category: "device".to_string(), value: 80.0 },
        TopologyNode { name: "OPC-UA服务器".to_string(), category: "device".to_string(), value: 120.0 },
        TopologyNode { name: "PLC-包装线".to_string(), category: "device".to_string(), value: 60.0 },
        TopologyNode { name: "传感器-流量02".to_string(), category: "device".to_string(), value: 90.0 },

        TopologyNode { name: "Modbus TCP".to_string(), category: "protocol".to_string(), value: 160.0 },
        TopologyNode { name: "MQTT".to_string(), category: "protocol".to_string(), value: 170.0 },
        TopologyNode { name: "OPC UA".to_string(), category: "protocol".to_string(), value: 120.0 },

        TopologyNode { name: "数据清洗".to_string(), category: "cleaner".to_string(), value: 400.0 },

        TopologyNode { name: "5秒窗口聚合".to_string(), category: "aggregator".to_string(), value: 200.0 },
        TopologyNode { name: "1分钟窗口聚合".to_string(), category: "aggregator".to_string(), value: 150.0 },

        TopologyNode { name: "原始数据存储".to_string(), category: "storage".to_string(), value: 200.0 },
        TopologyNode { name: "聚合数据存储".to_string(), category: "storage".to_string(), value: 150.0 },
    ];

    let links = vec![
        TopologyLink { source: 0, target: 5, value: 100.0 },
        TopologyLink { source: 3, target: 5, value: 60.0 },
        TopologyLink { source: 1, target: 6, value: 80.0 },
        TopologyLink { source: 4, target: 6, value: 90.0 },
        TopologyLink { source: 2, target: 7, value: 120.0 },

        TopologyLink { source: 5, target: 8, value: 160.0 },
        TopologyLink { source: 6, target: 8, value: 170.0 },
        TopologyLink { source: 7, target: 8, value: 120.0 },

        TopologyLink { source: 8, target: 9, value: 200.0 },
        TopologyLink { source: 8, target: 10, value: 150.0 },

        TopologyLink { source: 8, target: 11, value: 200.0 },
        TopologyLink { source: 9, target: 12, value: 200.0 },
        TopologyLink { source: 10, target: 12, value: 150.0 },
    ];

    TopologyData { nodes, links }
}

pub fn get_mock_devices() -> Vec<Device> {
    vec![
        Device {
            id: Uuid::new_v4(),
            name: "PLC-车间A".to_string(),
            protocol: "Modbus TCP".to_string(),
            status: DeviceStatus::Online,
            last_seen: Utc::now(),
        },
        Device {
            id: Uuid::new_v4(),
            name: "传感器-温度01".to_string(),
            protocol: "MQTT".to_string(),
            status: DeviceStatus::Online,
            last_seen: Utc::now(),
        },
        Device {
            id: Uuid::new_v4(),
            name: "OPC-UA服务器".to_string(),
            protocol: "OPC-UA".to_string(),
            status: DeviceStatus::Online,
            last_seen: Utc::now(),
        },
        Device {
            id: Uuid::new_v4(),
            name: "PLC-车间B".to_string(),
            protocol: "Modbus RTU".to_string(),
            status: DeviceStatus::Offline,
            last_seen: Utc::now() - chrono::Duration::hours(2),
        },
        Device {
            id: Uuid::new_v4(),
            name: "传感器-压力03".to_string(),
            protocol: "MQTT".to_string(),
            status: DeviceStatus::Error,
            last_seen: Utc::now() - chrono::Duration::minutes(15),
        },
        Device {
            id: Uuid::new_v4(),
            name: "网关-东区".to_string(),
            protocol: "OPC-UA".to_string(),
            status: DeviceStatus::Online,
            last_seen: Utc::now(),
        },
        Device {
            id: Uuid::new_v4(),
            name: "PLC-包装线".to_string(),
            protocol: "Modbus TCP".to_string(),
            status: DeviceStatus::Offline,
            last_seen: Utc::now() - chrono::Duration::days(1),
        },
        Device {
            id: Uuid::new_v4(),
            name: "传感器-流量02".to_string(),
            protocol: "MQTT".to_string(),
            status: DeviceStatus::Online,
            last_seen: Utc::now(),
        },
    ]
}

pub fn get_mock_alerts() -> Vec<Alert> {
    vec![
        Alert {
            id: Uuid::new_v4(),
            level: AlertLevel::Critical,
            device: "传感器-压力03".to_string(),
            tag: "PT-003".to_string(),
            message: "压力超过上限阈值".to_string(),
            timestamp: Utc::now() - chrono::Duration::minutes(5),
        },
        Alert {
            id: Uuid::new_v4(),
            level: AlertLevel::Error,
            device: "PLC-车间B".to_string(),
            tag: "COMM-002".to_string(),
            message: "设备通信中断".to_string(),
            timestamp: Utc::now() - chrono::Duration::hours(2),
        },
        Alert {
            id: Uuid::new_v4(),
            level: AlertLevel::Warning,
            device: "传感器-温度01".to_string(),
            tag: "TT-001".to_string(),
            message: "温度接近警告阈值".to_string(),
            timestamp: Utc::now() - chrono::Duration::minutes(30),
        },
        Alert {
            id: Uuid::new_v4(),
            level: AlertLevel::Info,
            device: "OPC-UA服务器".to_string(),
            tag: "SYS-001".to_string(),
            message: "系统启动完成".to_string(),
            timestamp: Utc::now() - chrono::Duration::hours(8),
        },
        Alert {
            id: Uuid::new_v4(),
            level: AlertLevel::Warning,
            device: "网关-东区".to_string(),
            tag: "GW-001".to_string(),
            message: "内存使用率超过80%".to_string(),
            timestamp: Utc::now() - chrono::Duration::minutes(45),
        },
        Alert {
            id: Uuid::new_v4(),
            level: AlertLevel::Error,
            device: "PLC-包装线".to_string(),
            tag: "COMM-005".to_string(),
            message: "连接超时".to_string(),
            timestamp: Utc::now() - chrono::Duration::days(1),
        },
    ]
}

pub fn get_mock_dashboard_stats() -> DashboardStats {
    DashboardStats {
        total_devices: 24,
        online_devices: 18,
        total_data_points: 1_245_678,
        today_alerts: 12,
    }
}

pub async fn fetch_devices() -> Result<Vec<Device>, String> {
    Ok(get_mock_devices())
}

pub async fn fetch_alerts() -> Result<Vec<Alert>, String> {
    Ok(get_mock_alerts())
}

pub async fn fetch_dashboard_stats() -> Result<DashboardStats, String> {
    Ok(get_mock_dashboard_stats())
}
