use sqlx::PgPool;
use tracing::info;
use gateway_core::GatewayError;

pub async fn run_migrations(pool: &PgPool) -> Result<(), GatewayError> {
    info!("Running database migrations...");

    create_extensions(pool).await?;
    create_devices_table(pool).await?;
    create_data_points_table(pool).await?;
    create_aggregated_data_table(pool).await?;
    create_alerts_table(pool).await?;
    create_indexes(pool).await?;
    configure_hypertables(pool).await?;
    create_continuous_aggregates(pool).await?;
    create_retention_policies(pool).await?;

    info!("Migrations completed successfully");
    Ok(())
}

async fn create_extensions(pool: &PgPool) -> Result<(), GatewayError> {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS timescaledb")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create timescaledb extension: {}", e)))?;

    sqlx::query("CREATE EXTENSION IF NOT EXISTS pgcrypto")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create pgcrypto extension: {}", e)))?;

    info!("Extensions created");
    Ok(())
}

async fn create_devices_table(pool: &PgPool) -> Result<(), GatewayError> {
    let sql = r#"
        CREATE TABLE IF NOT EXISTS devices (
            id VARCHAR(255) PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            protocol VARCHAR(100) NOT NULL,
            status VARCHAR(20) NOT NULL DEFAULT 'unknown',
            host VARCHAR(255) NOT NULL,
            port INTEGER NOT NULL,
            config JSONB,
            last_seen TIMESTAMPTZ,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
    "#;

    sqlx::query(sql)
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create devices table: {}", e)))?;

    info!("Devices table created");
    Ok(())
}

async fn create_data_points_table(pool: &PgPool) -> Result<(), GatewayError> {
    let sql = r#"
        CREATE TABLE IF NOT EXISTS data_points (
            id UUID PRIMARY KEY,
            device_id VARCHAR(255) NOT NULL,
            tag VARCHAR(255) NOT NULL,
            value DOUBLE PRECISION NOT NULL,
            value_type VARCHAR(20) NOT NULL DEFAULT 'float',
            timestamp TIMESTAMPTZ NOT NULL,
            quality VARCHAR(20) NOT NULL DEFAULT 'good',
            metadata JSONB
        )
    "#;

    sqlx::query(sql)
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create data_points table: {}", e)))?;

    let result = sqlx::query(
        "SELECT 1 FROM timescaledb_information.hypertables WHERE hypertable_name = 'data_points'"
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

    if result.is_none() {
        sqlx::query("SELECT create_hypertable('data_points', 'timestamp', if_not_exists => TRUE)")
            .execute(pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(format!("Failed to create hypertable: {}", e)))?;
        info!("data_points hypertable created");
    }

    Ok(())
}

async fn create_aggregated_data_table(pool: &PgPool) -> Result<(), GatewayError> {
    let sql = r#"
        CREATE TABLE IF NOT EXISTS aggregated_data (
            device_id VARCHAR(255) NOT NULL,
            tag VARCHAR(255) NOT NULL,
            window_start TIMESTAMPTZ NOT NULL,
            window_end TIMESTAMPTZ NOT NULL,
            avg DOUBLE PRECISION,
            min DOUBLE PRECISION,
            max DOUBLE PRECISION,
            count BIGINT NOT NULL DEFAULT 0,
            PRIMARY KEY (device_id, tag, window_start)
        )
    "#;

    sqlx::query(sql)
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create aggregated_data table: {}", e)))?;

    let result = sqlx::query(
        "SELECT 1 FROM timescaledb_information.hypertables WHERE hypertable_name = 'aggregated_data'"
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| GatewayError::DatabaseError(e.to_string()))?;

    if result.is_none() {
        sqlx::query("SELECT create_hypertable('aggregated_data', 'window_start', if_not_exists => TRUE)")
            .execute(pool)
            .await
            .map_err(|e| GatewayError::DatabaseError(format!("Failed to create aggregated_data hypertable: {}", e)))?;
        info!("aggregated_data hypertable created");
    }

    Ok(())
}

async fn create_alerts_table(pool: &PgPool) -> Result<(), GatewayError> {
    let sql = r#"
        CREATE TABLE IF NOT EXISTS alerts (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            device_id VARCHAR(255) NOT NULL,
            tag VARCHAR(255) NOT NULL,
            level VARCHAR(20) NOT NULL,
            message TEXT NOT NULL,
            value DOUBLE PRECISION,
            timestamp TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            acknowledged BOOLEAN NOT NULL DEFAULT FALSE
        )
    "#;

    sqlx::query(sql)
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create alerts table: {}", e)))?;

    info!("alerts table created");
    Ok(())
}

async fn create_indexes(pool: &PgPool) -> Result<(), GatewayError> {
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_data_points_device_tag ON data_points (device_id, tag)")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create index: {}", e)))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_data_points_device_tag_ts ON data_points (device_id, tag, timestamp DESC)")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create composite index: {}", e)))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_aggregated_device_tag ON aggregated_data (device_id, tag)")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create aggregated index: {}", e)))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_alerts_device ON alerts (device_id)")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create index: {}", e)))?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_alerts_timestamp ON alerts (timestamp DESC)")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to create index: {}", e)))?;

    info!("Indexes created");
    Ok(())
}

async fn configure_hypertables(pool: &PgPool) -> Result<(), GatewayError> {
    sqlx::query("SELECT set_chunk_time_interval('data_points', INTERVAL '1 hour')")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to set data_points chunk interval: {}", e)))?;

    sqlx::query("SELECT set_chunk_time_interval('aggregated_data', INTERVAL '1 day')")
        .execute(pool)
        .await
        .map_err(|e| GatewayError::DatabaseError(format!("Failed to set aggregated_data chunk interval: {}", e)))?;

    info!("Hypertables configured");
    Ok(())
}

async fn create_continuous_aggregates(pool: &PgPool) -> Result<(), GatewayError> {
    let cagg_1m = r#"
        CREATE MATERIALIZED VIEW IF NOT EXISTS data_points_1m
        WITH (timescaledb.continuous) AS
        SELECT
            device_id,
            tag,
            time_bucket('1 minute', timestamp) as bucket,
            avg(value) as avg,
            min(value) as min,
            max(value) as max,
            count(*) as count,
            sum(value) as sum
        FROM data_points
        GROUP BY device_id, tag, bucket
        WITH NO DATA
    "#;

    let cagg_5m = r#"
        CREATE MATERIALIZED VIEW IF NOT EXISTS data_points_5m
        WITH (timescaledb.continuous) AS
        SELECT
            device_id,
            tag,
            time_bucket('5 minutes', timestamp) as bucket,
            avg(value) as avg,
            min(value) as min,
            max(value) as max,
            count(*) as count,
            sum(value) as sum
        FROM data_points
        GROUP BY device_id, tag, bucket
        WITH NO DATA
    "#;

    let cagg_1h = r#"
        CREATE MATERIALIZED VIEW IF NOT EXISTS data_points_1h
        WITH (timescaledb.continuous) AS
        SELECT
            device_id,
            tag,
            time_bucket('1 hour', timestamp) as bucket,
            avg(value) as avg,
            min(value) as min,
            max(value) as max,
            count(*) as count,
            sum(value) as sum
        FROM data_points
        GROUP BY device_id, tag, bucket
        WITH NO DATA
    "#;

    let cagg_1d = r#"
        CREATE MATERIALIZED VIEW IF NOT EXISTS data_points_1d
        WITH (timescaledb.continuous) AS
        SELECT
            device_id,
            tag,
            time_bucket('1 day', timestamp) as bucket,
            avg(value) as avg,
            min(value) as min,
            max(value) as max,
            count(*) as count,
            sum(value) as sum
        FROM data_points
        GROUP BY device_id, tag, bucket
        WITH NO DATA
    "#;

    for (name, sql) in [
        ("data_points_1m", cagg_1m),
        ("data_points_5m", cagg_5m),
        ("data_points_1h", cagg_1h),
        ("data_points_1d", cagg_1d),
    ] {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM timescaledb_information.continuous_aggregates
                WHERE view_name = $1
            )"
        )
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap_or(false);

        if !exists {
            match sqlx::query(sql).execute(pool).await {
                Ok(_) => info!("Continuous aggregate {} created", name),
                Err(e) => tracing::warn!("Failed to create continuous aggregate {}: {}", name, e),
            }
        }
    }

    let policies = [
        ("data_points_1m", "30 minutes"),
        ("data_points_5m", "1 hour"),
        ("data_points_1h", "6 hours"),
        ("data_points_1d", "1 day"),
    ];

    for (view_name, interval) in policies {
        let policy_exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM timescaledb_information.jobs
                WHERE hypertable_name = $1 AND job_type = 'continuous_aggregate'
            )"
        )
        .bind(view_name)
        .fetch_one(pool)
        .await
        .unwrap_or(false);

        if !policy_exists {
            let sql = format!(
                "SELECT add_continuous_aggregate_policy('{}', start_offset => NULL, end_offset => INTERVAL '{}', schedule_interval => INTERVAL '{}')",
                view_name, interval, interval
            );
            let _ = sqlx::query(&sql).execute(pool).await;
        }
    }

    info!("Continuous aggregates configured");
    Ok(())
}

async fn create_retention_policies(pool: &PgPool) -> Result<(), GatewayError> {
    let data_points_retention = "90 days";
    let agg_retention = "365 days";

    let dp_policy = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM timescaledb_information.jobs
            WHERE hypertable_name = 'data_points' AND job_type = 'retention'
        )"
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    if !dp_policy {
        let sql = format!(
            "SELECT add_retention_policy('data_points', INTERVAL '{}', if_not_exists => TRUE)",
            data_points_retention
        );
        let _ = sqlx::query(&sql).execute(pool).await;
    }

    let agg_policy = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 FROM timescaledb_information.jobs
            WHERE hypertable_name = 'aggregated_data' AND job_type = 'retention'
        )"
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false);

    if !agg_policy {
        let sql = format!(
            "SELECT add_retention_policy('aggregated_data', INTERVAL '{}', if_not_exists => TRUE)",
            agg_retention
        );
        let _ = sqlx::query(&sql).execute(pool).await;
    }

    let cagg_retentions = [
        ("data_points_1m", "7 days"),
        ("data_points_5m", "30 days"),
        ("data_points_1h", "90 days"),
        ("data_points_1d", "365 days"),
    ];

    for (view_name, retention) in cagg_retentions {
        let policy_exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (
                SELECT 1 FROM timescaledb_information.jobs
                WHERE hypertable_name = $1 AND job_type = 'retention'
            )"
        )
        .bind(view_name)
        .fetch_one(pool)
        .await
        .unwrap_or(false);

        if !policy_exists {
            let sql = format!(
                "SELECT add_retention_policy('{}', INTERVAL '{}', if_not_exists => TRUE)",
                view_name, retention
            );
            let _ = sqlx::query(&sql).execute(pool).await;
        }
    }

    info!("Retention policies configured");
    Ok(())
}
