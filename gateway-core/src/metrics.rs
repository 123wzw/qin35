use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use serde::Serialize;

#[derive(Debug, Clone, Default)]
pub struct GatewayMetrics {
    inner: Arc<MetricsInner>,
}

#[derive(Debug, Default)]
struct MetricsInner {
    total_data_points: AtomicU64,
    active_devices: AtomicU64,
    errors_total: AtomicU64,
    bytes_received: AtomicU64,
    bytes_sent: AtomicU64,
}

impl GatewayMetrics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_data_point(&self) {
        self.inner.total_data_points.fetch_add(1, Ordering::Relaxed);
    }

    pub fn increment_errors(&self) {
        self.inner.errors_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_active_devices(&self, count: u64) {
        self.inner.active_devices.store(count, Ordering::Relaxed);
    }

    pub fn add_bytes_received(&self, bytes: u64) {
        self.inner.bytes_received.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn add_bytes_sent(&self, bytes: u64) {
        self.inner.bytes_sent.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            total_data_points: self.inner.total_data_points.load(Ordering::Relaxed),
            active_devices: self.inner.active_devices.load(Ordering::Relaxed),
            errors_total: self.inner.errors_total.load(Ordering::Relaxed),
            bytes_received: self.inner.bytes_received.load(Ordering::Relaxed),
            bytes_sent: self.inner.bytes_sent.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MetricsSnapshot {
    pub total_data_points: u64,
    pub active_devices: u64,
    pub errors_total: u64,
    pub bytes_received: u64,
    pub bytes_sent: u64,
}
