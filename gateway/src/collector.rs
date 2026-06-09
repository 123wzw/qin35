use gateway_core::{GatewayConfig, GatewayMetrics, Device, DeviceConfig, TagConfig, DeviceStatus, DataType, ProtocolPlugin, DeviceConnection};
use plugin_loader::PluginManager;
use storage::TimescaleRepository;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::time::{interval, Duration};
use tracing::{info, warn, error, debug};
use stream_processor::{WindowAggregator, OutlierFilter, QualityFilter, UnitConverter, PipelineStage};

pub async fn run_collectors(
    plugin_manager: Arc<PluginManager>,
    config: Arc<GatewayConfig>,
    metrics: Arc<GatewayMetrics>,
    repository: TimescaleRepository,
) -> Result<(), Box<dyn std::error::Error>> {
    let (raw_tx, raw_rx) = mpsc::channel::<gateway_core::DataPoint>(1000);
    let (storage_tx, storage_rx) = mpsc::channel::<gateway_core::DataPoint>(1000);

    let outlier_filter = Arc::new(OutlierFilter::new());
    let quality_filter = Arc::new(QualityFilter::new());
    let unit_converter = Arc::new(UnitConverter::new());

    let devices = build_devices(config.as_ref());
    let active_count = devices.len() as u64;
    metrics.set_active_devices(active_count);

    for device in &devices {
        repository.upsert_device(device).await.ok();
    }

    for device in devices.clone() {
        let plugin_opt = plugin_manager.get_plugin(&device.protocol);
        let plugin = match plugin_opt {
            Some(p) => p,
            None => {
                warn!("No plugin found for protocol '{}', skipping device {}", device.protocol, device.id);
                continue;
            }
        };

        let raw_tx_clone = raw_tx.clone();
        let metrics_clone = metrics.clone();
        let device_clone = device.clone();
        let plugin_clone = plugin.clone();
        let repo_clone = repository.clone();

        tokio::spawn(async move {
            run_device_collector(
                device_clone,
                plugin_clone,
                raw_tx_clone,
                metrics_clone,
                repo_clone,
            ).await;
        });
    }

    let (aggregator, agg_input_tx, agg_output_rx) = WindowAggregator::new(
        config.stream.window_size_seconds,
        config.stream.window_slide_seconds,
        config.stream.window_ttl_seconds,
        1000,
    );

    let repo_storage = repository.clone();
    let repo_agg = repository.clone();

    tokio::spawn(async move {
        if let Err(e) = run_storage_writer(storage_rx, repo_storage).await {
            error!("Storage writer error: {}", e);
        }
    });

    tokio::spawn(async move {
        aggregator.run().await;
    });

    tokio::spawn(async move {
        if let Err(e) = run_aggregation_storage(agg_output_rx, repo_agg).await {
            error!("Aggregation storage error: {}", e);
        }
    });

    {
        let outlier_filter_clone = outlier_filter.clone();
        let quality_filter_clone = quality_filter.clone();
        let unit_converter_clone = unit_converter.clone();

        tokio::spawn(async move {
            run_cleaning_pipeline(
                raw_rx,
                storage_tx,
                agg_input_tx,
                outlier_filter_clone,
                quality_filter_clone,
                unit_converter_clone,
            ).await;
        });
    }

    Ok(())
}

fn build_devices(config: &GatewayConfig) -> Vec<Device> {
    let mut devices = Vec::new();

    for dev_cfg in &config.devices {
        let tags: Vec<TagConfig> = dev_cfg.tags.iter().map(|tag| {
            let data_type = match tag.data_type.to_lowercase().as_str() {
                "bool" => DataType::Bool,
                "int" => DataType::Int,
                "float" => DataType::Float,
                "string" => DataType::String,
                _ => DataType::Float,
            };

            TagConfig {
                name: tag.name.clone(),
                address: tag.address.clone(),
                data_type,
                unit: tag.unit.clone(),
                description: None,
                read_interval_ms: tag.read_interval_ms,
            }
        }).collect();

        let device = Device {
            id: dev_cfg.id.clone(),
            name: dev_cfg.name.clone(),
            protocol: dev_cfg.protocol.clone(),
            status: DeviceStatus::Unknown,
            config: DeviceConfig {
                host: dev_cfg.host.clone(),
                port: dev_cfg.port,
                extra: dev_cfg.extra.clone().unwrap_or_default(),
            },
            tags,
            last_seen: None,
        };

        devices.push(device);
    }

    devices
}

async fn run_device_collector(
    device: Device,
    plugin: Arc<dyn ProtocolPlugin>,
    tx: mpsc::Sender<gateway_core::DataPoint>,
    metrics: Arc<GatewayMetrics>,
    repository: TimescaleRepository,
) {
    info!("Starting collector for device {} ({})", device.id, device.name);

    let connection: Arc<dyn DeviceConnection> = match plugin.connect(&device).await {
        Ok(conn) => {
            info!("Device {} connected successfully", device.id);
            let _ = repository.update_device_status(&device.id, DeviceStatus::Online).await;
            Arc::from(conn)
        }
        Err(e) => {
            error!("Failed to connect to device {}: {}", device.id, e);
            let _ = repository.update_device_status(&device.id, DeviceStatus::Error).await;
            return;
        }
    };

    let tags_by_interval = group_tags_by_interval(&device.tags);

    let mut handles = Vec::new();

    for (interval_ms, tags) in tags_by_interval {
        let conn = connection.clone();
        let tx = tx.clone();
        let metrics = metrics.clone();
        let device_id = device.id.clone();
        let repo = repository.clone();

        let handle = tokio::spawn(async move {
            let mut ticker = interval(Duration::from_millis(interval_ms));

            loop {
                ticker.tick().await;

                match conn.read_tags(&tags).await {
                    Ok(points) => {
                        for point in points {
                            metrics.record_data_point();
                            if tx.send(point).await.is_err() {
                                return;
                            }
                        }
                        let _ = repo.update_device_status(&device_id, DeviceStatus::Online).await;
                    }
                    Err(e) => {
                        metrics.increment_errors();
                        warn!("Error reading tags from device {}: {}", device_id, e);
                        let _ = repo.update_device_status(&device_id, DeviceStatus::Error).await;
                    }
                }
            }
        });

        handles.push(handle);
    }

    for handle in handles {
        let _ = handle.await;
    }

    let _ = connection.close().await;
    let _ = repository.update_device_status(&device.id, DeviceStatus::Offline).await;
    info!("Device {} collector stopped", device.id);
}

fn group_tags_by_interval(tags: &[TagConfig]) -> HashMap<u64, Vec<TagConfig>> {
    let mut groups: HashMap<u64, Vec<TagConfig>> = HashMap::new();

    for tag in tags {
        groups.entry(tag.read_interval_ms)
            .or_default()
            .push(tag.clone());
    }

    groups
}

async fn run_cleaning_pipeline(
    mut rx: mpsc::Receiver<gateway_core::DataPoint>,
    storage_tx: mpsc::Sender<gateway_core::DataPoint>,
    agg_tx: mpsc::Sender<gateway_core::DataPoint>,
    outlier_filter: Arc<OutlierFilter>,
    quality_filter: Arc<QualityFilter>,
    unit_converter: Arc<UnitConverter>,
) {
    while let Some(dp) = rx.recv().await {
        let result = PipelineStage::process(outlier_filter.as_ref(), dp).await;
        let dp = match result {
            Ok(Some(dp)) => dp,
            Ok(None) => continue,
            Err(e) => {
                debug!("Outlier filter error: {}", e);
                continue;
            }
        };

        let result = PipelineStage::process(quality_filter.as_ref(), dp).await;
        let dp = match result {
            Ok(Some(dp)) => dp,
            Ok(None) => continue,
            Err(e) => {
                debug!("Quality filter error: {}", e);
                continue;
            }
        };

        let result = PipelineStage::process(unit_converter.as_ref(), dp).await;
        let dp = match result {
            Ok(Some(dp)) => dp,
            Ok(None) => continue,
            Err(e) => {
                debug!("Unit converter error: {}", e);
                continue;
            }
        };

        let dp_clone = dp.clone();
        let storage_closed = storage_tx.send(dp).await.is_err();
        let agg_closed = agg_tx.send(dp_clone).await.is_err();

        if storage_closed && agg_closed {
            break;
        }
    }
}

async fn run_storage_writer(
    mut rx: mpsc::Receiver<gateway_core::DataPoint>,
    repository: TimescaleRepository,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut buffer = Vec::with_capacity(100);
    let mut flush_interval = interval(Duration::from_secs(1));

    loop {
        tokio::select! {
            Some(dp) = rx.recv() => {
                buffer.push(dp);
                if buffer.len() >= 100 {
                    if let Err(e) = repository.insert_data_points_batch(&buffer).await {
                        error!("Failed to write batch: {}", e);
                    }
                    buffer.clear();
                }
            }
            _ = flush_interval.tick() => {
                if !buffer.is_empty() {
                    if let Err(e) = repository.insert_data_points_batch(&buffer).await {
                        error!("Failed to write batch: {}", e);
                    }
                    buffer.clear();
                }
            }
            else => break,
        }
    }

    Ok(())
}

async fn run_aggregation_storage(
    mut rx: mpsc::Receiver<gateway_core::AggregatedData>,
    repository: TimescaleRepository,
) -> Result<(), Box<dyn std::error::Error>> {
    while let Some(agg) = rx.recv().await {
        if let Err(e) = repository.insert_aggregated(&agg).await {
            error!("Failed to insert aggregated data: {}", e);
        }
    }
    Ok(())
}
