use sqlx::{PgPool, postgres::PgPoolOptions};
use gateway_core::{DataPoint, AggregatedData, GatewayError, Device, DeviceStatus};
use crate::models::*;
use tracing::{info, debug};

#[derive(Clone)]
pub struct TimescaleRepository {
    pool: PgPool,
}

impl TimescaleRepository {
    pub async fn new(database_url: &str, max_connections: u32) -> Result<Self, GatewayError> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .connect(database_url)
            .await
            .map_err(|e| GatewayError::DatabaseError(format!("Failed to connect: {}", e)))?;

        info!("Connected to TimescaleDB");
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn insert_data_point(&self, dp: &DataPoint) -> Result<(), GatewayError> {
        let value = dp.value.as_f64().unwrap_or(0.0);
        let value_type = dp.value.type_name().to_string();
        let quality = match dp.quality {
            gateway_core::Quality::Good => "good",
            gateway_core::Quality::Bad => "bad",
            gateway_core::Quality::Uncertain => "uncertain",
        };
        let metadata = serde_json::to_value(&dp.metadata).ok();

        let sql = "INSERT INTO data_points (id, device_id, tag, value, value_type, timestamp, quality, metadata) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)";

        sqlx::query(sql)
            .bind(dp.id)
            .bind(&dp.device_id)
            .bind(&dp.tag)
            .bind(value)
            .bind(&value_type)
            .bind(dp.timestamp)
            .bind(quality)
            .bind(metadata)
            .execute(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(format!("Insert data point failed: {}", e)))?;

        debug!("Inserted data point: {}:{} = {}", dp.device_id, dp.tag, value);
        Ok(())
    }

    pub async fn insert_data_points_batch(&self, points: &[DataPoint]) -> Result<(), GatewayError> {
        if points.is_empty() {
            return Ok(());
        }

        let mut tx = self.pool.begin()
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        for dp in points {
            let value = dp.value.as_f64().unwrap_or(0.0);
            let value_type = dp.value.type_name().to_string();
            let quality = match dp.quality {
                gateway_core::Quality::Good => "good",
                gateway_core::Quality::Bad => "bad",
                gateway_core::Quality::Uncertain => "uncertain",
            };
            let metadata = serde_json::to_value(&dp.metadata).ok();

            let sql = "INSERT INTO data_points (id, device_id, tag, value, value_type, timestamp, quality, metadata) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)";

            sqlx::query(sql)
                .bind(dp.id)
                .bind(&dp.device_id)
                .bind(&dp.tag)
                .bind(value)
                .bind(&value_type)
                .bind(dp.timestamp)
                .bind(quality)
                .bind(metadata)
                .execute(&mut *tx)
                .await
                .map_err(|e| GatewayError::DatabaseError(format!("Batch insert failed: {}", e)))?;
        }

        tx.commit()
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(())
    }

    pub async fn insert_aggregated(&self, agg: &AggregatedData) -> Result<(), GatewayError> {
        let sql = r#"
            INSERT INTO aggregated_data (device_id, tag, window_start, window_end, avg, min, max, count)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (device_id, tag, window_start) DO UPDATE
            SET avg = EXCLUDED.avg, min = EXCLUDED.min, max = EXCLUDED.max, count = EXCLUDED.count
        "#;

        sqlx::query(sql)
            .bind(&agg.device_id)
            .bind(&agg.tag)
            .bind(agg.window_start)
            .bind(agg.window_end)
            .bind(agg.avg)
            .bind(agg.min)
            .bind(agg.max)
            .bind(agg.count as i64)
            .execute(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(format!("Insert aggregated failed: {}", e)))?;

        Ok(())
    }

    pub async fn query_data_points(&self, params: QueryParams) -> Result<Vec<DataPoint>, GatewayError> {
        let mut sql = String::from("SELECT id, device_id, tag, value, value_type, timestamp, quality, metadata FROM data_points WHERE 1=1");

        if params.device_id.is_some() {
            sql.push_str(" AND device_id = $1");
        }
        if params.tag.is_some() {
            sql.push_str(" AND tag = $2");
        }
        if params.start_time.is_some() {
            sql.push_str(" AND timestamp >= $3");
        }
        if params.end_time.is_some() {
            sql.push_str(" AND timestamp <= $4");
        }

        sql.push_str(" ORDER BY timestamp DESC");

        if let Some(limit) = params.limit {
            sql.push_str(" LIMIT ");
            sql.push_str(&limit.to_string());
        }
        if let Some(offset) = params.offset {
            sql.push_str(" OFFSET ");
            sql.push_str(&offset.to_string());
        }

        let mut query = sqlx::query_as::<_, DataPointRecord>(&sql);

        if let Some(ref device_id) = params.device_id {
            query = query.bind(device_id);
        }
        if let Some(ref tag) = params.tag {
            query = query.bind(tag);
        }
        if let Some(ref start_time) = params.start_time {
            query = query.bind(start_time);
        }
        if let Some(ref end_time) = params.end_time {
            query = query.bind(end_time);
        }

        let records = query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(records.into_iter().map(DataPoint::from).collect())
    }

    pub async fn query_aggregated(&self, params: AggregateQueryParams) -> Result<Vec<AggregatedData>, GatewayError> {
        let bucket_size = params.bucket_size.clone().unwrap_or_else(|| "5 minutes".to_string());

        let cagg_view = self.select_cagg_view(&params.start_time, &params.end_time, &bucket_size);

        let sql = if let Some(view) = cagg_view {
            format!(
                r#"
                SELECT
                    device_id,
                    tag,
                    bucket as window_start,
                    bucket + interval '{}' as window_end,
                    avg,
                    min,
                    max,
                    count
                FROM {}
                WHERE device_id = $1 AND tag = $2 AND bucket >= $3 AND bucket <= $4
                ORDER BY bucket DESC
                "#,
                bucket_size, view
            )
        } else {
            format!(
                r#"
                SELECT
                    device_id,
                    tag,
                    time_bucket('{}', timestamp) as window_start,
                    time_bucket('{}', timestamp) + interval '{}' as window_end,
                    avg(value) as avg,
                    min(value) as min,
                    max(value) as max,
                    count(*) as count
                FROM data_points
                WHERE device_id = $1 AND tag = $2 AND timestamp >= $3 AND timestamp <= $4
                GROUP BY device_id, tag, window_start
                ORDER BY window_start DESC
                "#,
                bucket_size, bucket_size, bucket_size
            )
        };

        let records = sqlx::query_as::<_, AggregatedRecord>(&sql)
            .bind(&params.device_id)
            .bind(&params.tag)
            .bind(params.start_time)
            .bind(params.end_time)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(records.into_iter().map(AggregatedData::from).collect())
    }

    fn select_cagg_view(&self, start: &chrono::DateTime<chrono::Utc>, end: &chrono::DateTime<chrono::Utc>, bucket: &str) -> Option<&'static str> {
        let duration = *end - *start;
        let days = duration.num_seconds() / 86400;

        match bucket {
            b if b.contains("minute") && days <= 7 => Some("data_points_5m"),
            b if b.contains("minute") && days <= 30 => Some("data_points_5m"),
            b if b.contains("hour") && days <= 90 => Some("data_points_1h"),
            b if b.contains("day") => Some("data_points_1d"),
            _ => {
                if days <= 1 {
                    Some("data_points_1m")
                } else if days <= 7 {
                    Some("data_points_5m")
                } else if days <= 30 {
                    Some("data_points_1h")
                } else {
                    Some("data_points_1d")
                }
            }
        }
    }

    pub async fn get_latest_values(&self, device_id: &str) -> Result<Vec<DataPoint>, GatewayError> {
        let sql = r#"
            SELECT DISTINCT ON (tag)
                id, device_id, tag, value, value_type, timestamp, quality, metadata
            FROM data_points
            WHERE device_id = $1
            ORDER BY tag, timestamp DESC
        "#;

        let records = sqlx::query_as::<_, DataPointRecord>(sql)
            .bind(device_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(records.into_iter().map(DataPoint::from).collect())
    }

    pub async fn upsert_device(&self, device: &Device) -> Result<(), GatewayError> {
        let status = match device.status {
            DeviceStatus::Online => "online",
            DeviceStatus::Offline => "offline",
            DeviceStatus::Error => "error",
            DeviceStatus::Unknown => "unknown",
        };

        let config = serde_json::to_value(&device.config.extra).ok();

        let sql = r#"
            INSERT INTO devices (id, name, protocol, status, host, port, config, last_seen)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE
            SET name = EXCLUDED.name,
                status = EXCLUDED.status,
                host = EXCLUDED.host,
                port = EXCLUDED.port,
                config = EXCLUDED.config,
                last_seen = EXCLUDED.last_seen,
                updated_at = NOW()
        "#;

        sqlx::query(sql)
            .bind(&device.id)
            .bind(&device.name)
            .bind(&device.protocol)
            .bind(status)
            .bind(&device.config.host)
            .bind(device.config.port as i32)
            .bind(config)
            .bind(device.last_seen)
            .execute(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(())
    }

    pub async fn get_all_devices(&self) -> Result<Vec<DeviceRecord>, GatewayError> {
        let sql = r#"
            SELECT id, name, protocol, status, host, port, config, last_seen, created_at, updated_at
            FROM devices
            ORDER BY name
        "#;

        let records = sqlx::query_as::<_, DeviceRecord>(sql)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(records)
    }

    pub async fn get_device(&self, device_id: &str) -> Result<Option<DeviceRecord>, GatewayError> {
        let sql = r#"
            SELECT id, name, protocol, status, host, port, config, last_seen, created_at, updated_at
            FROM devices
            WHERE id = $1
        "#;

        let record = sqlx::query_as::<_, DeviceRecord>(sql)
            .bind(device_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(record)
    }

    pub async fn update_device_status(&self, device_id: &str, status: DeviceStatus) -> Result<(), GatewayError> {
        let status_str = match status {
            DeviceStatus::Online => "online",
            DeviceStatus::Offline => "offline",
            DeviceStatus::Error => "error",
            DeviceStatus::Unknown => "unknown",
        };

        let sql = r#"
            UPDATE devices
            SET status = $1, last_seen = NOW(), updated_at = NOW()
            WHERE id = $2
        "#;

        sqlx::query(sql)
            .bind(status_str)
            .bind(device_id)
            .execute(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(())
    }

    pub async fn insert_alert(
        &self,
        device_id: &str,
        tag: &str,
        level: &str,
        message: &str,
        value: Option<f64>,
    ) -> Result<(), GatewayError> {
        let sql = r#"
            INSERT INTO alerts (id, device_id, tag, level, message, value, timestamp, acknowledged)
            VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, NOW(), false)
        "#;

        sqlx::query(sql)
            .bind(device_id)
            .bind(tag)
            .bind(level)
            .bind(message)
            .bind(value)
            .execute(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(())
    }

    pub async fn get_recent_alerts(&self, limit: i64) -> Result<Vec<AlertRecord>, GatewayError> {
        let sql = r#"
            SELECT id, device_id, tag, level, message, value, timestamp, acknowledged
            FROM alerts
            ORDER BY timestamp DESC
            LIMIT $1
        "#;

        let records = sqlx::query_as::<_, AlertRecord>(sql)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

        Ok(records)
    }
}
