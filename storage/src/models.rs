use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use gateway_core::{DataPoint, DataValue, Quality, AggregatedData};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DataPointRecord {
    pub id: Uuid,
    pub device_id: String,
    pub tag: String,
    pub value: f64,
    pub value_type: String,
    pub timestamp: DateTime<Utc>,
    pub quality: String,
    pub metadata: Option<serde_json::Value>,
}

impl From<DataPointRecord> for DataPoint {
    fn from(record: DataPointRecord) -> Self {
        let value = match record.value_type.as_str() {
            "int" => DataValue::Int(record.value as i64),
            "float" => DataValue::Float(record.value),
            "bool" => DataValue::Bool(record.value != 0.0),
            _ => DataValue::Float(record.value),
        };

        let quality = match record.quality.as_str() {
            "good" => Quality::Good,
            "bad" => Quality::Bad,
            "uncertain" => Quality::Uncertain,
            _ => Quality::Uncertain,
        };

        let metadata = record.metadata
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();

        DataPoint {
            id: record.id,
            device_id: record.device_id,
            tag: record.tag,
            value,
            timestamp: record.timestamp,
            quality,
            metadata,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AggregatedRecord {
    pub device_id: String,
    pub tag: String,
    pub window_start: DateTime<Utc>,
    pub window_end: DateTime<Utc>,
    pub avg: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub count: i64,
}

impl From<AggregatedRecord> for AggregatedData {
    fn from(record: AggregatedRecord) -> Self {
        AggregatedData {
            device_id: record.device_id,
            tag: record.tag,
            window_start: record.window_start,
            window_end: record.window_end,
            avg: record.avg,
            min: record.min,
            max: record.max,
            count: record.count as u64,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DeviceRecord {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub status: String,
    pub host: String,
    pub port: i32,
    pub config: Option<serde_json::Value>,
    pub last_seen: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AlertRecord {
    pub id: Uuid,
    pub device_id: String,
    pub tag: String,
    pub level: String,
    pub message: String,
    pub value: Option<f64>,
    pub timestamp: DateTime<Utc>,
    pub acknowledged: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QueryParams {
    pub device_id: Option<String>,
    pub tag: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AggregateQueryParams {
    pub device_id: String,
    pub tag: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub bucket_size: Option<String>,
}
