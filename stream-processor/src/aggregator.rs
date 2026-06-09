use gateway_core::{DataPoint, AggregatedData};
use std::collections::HashMap;
use chrono::{DateTime, Duration, Utc};
use tokio::sync::mpsc;
use tokio::time::{self};
use tracing::{debug, info, warn};

pub struct WindowAggregator {
    window_size: Duration,
    window_slide: Duration,
    ttl_duration: Duration,
    windows: HashMap<String, WindowState>,
    input_rx: Option<mpsc::Receiver<DataPoint>>,
    output_tx: mpsc::Sender<AggregatedData>,
    cleanup_interval_secs: u64,
}

struct WindowState {
    current_window_start: DateTime<Utc>,
    values: Vec<f64>,
    count: u64,
    last_activity: DateTime<Utc>,
}

impl WindowAggregator {
    pub fn new(
        window_size_seconds: u64,
        window_slide_seconds: u64,
        ttl_seconds: u64,
        buffer_size: usize,
    ) -> (Self, mpsc::Sender<DataPoint>, mpsc::Receiver<AggregatedData>) {
        let (input_tx, input_rx) = mpsc::channel(buffer_size);
        let (output_tx, output_rx) = mpsc::channel(buffer_size);

        let aggregator = Self {
            window_size: Duration::seconds(window_size_seconds as i64),
            window_slide: Duration::seconds(window_slide_seconds as i64),
            ttl_duration: Duration::seconds(ttl_seconds as i64),
            windows: HashMap::new(),
            input_rx: Some(input_rx),
            output_tx,
            cleanup_interval_secs: (ttl_seconds / 2).max(10),
        };

        (aggregator, input_tx, output_rx)
    }

    pub async fn run(mut self) {
        let mut rx = match self.input_rx.take() {
            Some(rx) => rx,
            None => {
                warn!("WindowAggregator: input receiver already taken");
                return;
            }
        };

        let mut cleanup_interval = time::interval(
            time::Duration::from_secs(self.cleanup_interval_secs)
        );
        cleanup_interval.set_missed_tick_behavior(time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                Some(dp) = rx.recv() => {
                    self.process_data_point(dp).await;
                }
                _ = cleanup_interval.tick() => {
                    let cleaned = self.cleanup_expired_windows();
                    if cleaned > 0 {
                        debug!("WindowAggregator: cleaned up {} expired windows", cleaned);
                    }
                }
                else => {
                    info!("WindowAggregator: input channel closed, shutting down");
                    break;
                }
            }
        }

        self.flush_all_windows().await;
    }

    async fn process_data_point(&mut self, dp: DataPoint) {
        let key = format!("{}:{}", dp.device_id, dp.tag);

        if let Some(value) = dp.value.as_f64() {
            let new_window_start = self.calculate_window_start(dp.timestamp);
            let now = Utc::now();

            if !self.windows.contains_key(&key) {
                self.windows.insert(key.clone(), WindowState {
                    current_window_start: new_window_start,
                    values: Vec::new(),
                    count: 0,
                    last_activity: now,
                });
            }

            let needs_evict = {
                let state = self.windows.get(&key).unwrap();
                dp.timestamp >= state.current_window_start + self.window_size
            };

            if needs_evict {
                let (window_start, values, count, window_size) = {
                    let state = self.windows.get_mut(&key).unwrap();
                    let ws = state.current_window_start;
                    let vals = std::mem::take(&mut state.values);
                    let cnt = state.count;
                    state.current_window_start = new_window_start;
                    state.count = 0;
                    state.last_activity = now;
                    (ws, vals, cnt, self.window_size)
                };

                self.emit_aggregated(&key, window_start, window_size, &values, count).await;

                let state = self.windows.get_mut(&key).unwrap();
                state.values.push(value);
                state.count += 1;
                state.last_activity = now;
            } else {
                let state = self.windows.get_mut(&key).unwrap();
                state.values.push(value);
                state.count += 1;
                state.last_activity = now;
            }
        }
    }

    fn cleanup_expired_windows(&mut self) -> usize {
        let now = Utc::now();
        let ttl = self.ttl_duration;
        let mut removed = 0;

        self.windows.retain(|key, state| {
            let expired = now - state.last_activity > ttl;
            if expired {
                debug!("WindowAggregator: expiring window {} (last activity: {})", key, state.last_activity);
                removed += 1;
            }
            !expired
        });

        removed
    }

    async fn flush_all_windows(&mut self) {
        let keys: Vec<String> = self.windows.keys().cloned().collect();
        for key in keys {
            if let Some(state) = self.windows.remove(&key) {
                if !state.values.is_empty() {
                    self.emit_aggregated(
                        &key,
                        state.current_window_start,
                        self.window_size,
                        &state.values,
                        state.count,
                    ).await;
                }
            }
        }
    }

    fn calculate_window_start(&self, timestamp: DateTime<Utc>) -> DateTime<Utc> {
        let secs = timestamp.timestamp();
        let slide_secs = self.window_slide.num_seconds();
        let window_start_secs = (secs / slide_secs) * slide_secs;
        DateTime::from_timestamp(window_start_secs, 0).unwrap_or(timestamp)
    }

    async fn emit_aggregated(
        &self,
        key: &str,
        window_start: DateTime<Utc>,
        window_size: Duration,
        values: &[f64],
        count: u64,
    ) {
        if values.is_empty() {
            return;
        }

        let parts: Vec<&str> = key.splitn(2, ':').collect();
        if parts.len() != 2 {
            return;
        }

        let device_id = parts[0].to_string();
        let tag = parts[1].to_string();

        let avg = values.iter().sum::<f64>() / values.len() as f64;
        let min = values.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

        let aggregated = AggregatedData {
            device_id,
            tag,
            window_start,
            window_end: window_start + window_size,
            avg: Some(avg),
            min: Some(min),
            max: Some(max),
            count,
        };

        debug!("Emitting aggregated data for {}: avg={:.2}, min={:.2}, max={:.2}", key, avg, min, max);

        if self.output_tx.send(aggregated).await.is_err() {
            warn!("Aggregated data channel closed");
        }
    }

    pub fn window_count(&self) -> usize {
        self.windows.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_window_start_calculation() {
        let (aggregator, _, _) = WindowAggregator::new(5, 5, 60, 100);

        let ts = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 3).unwrap();
        let window_start = aggregator.calculate_window_start(ts);
        assert_eq!(window_start, Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap());

        let ts = Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 6).unwrap();
        let window_start = aggregator.calculate_window_start(ts);
        assert_eq!(window_start, Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 5).unwrap());
    }

    #[tokio::test]
    async fn test_cleanup_expired_windows() {
        let (mut aggregator, tx, _rx) = WindowAggregator::new(5, 5, 1, 100);

        let dp = DataPoint::new("dev1", "tag1", gateway_core::DataValue::Float(42.0));
        tx.send(dp).await.unwrap();
        drop(tx);

        aggregator.run().await;

        assert_eq!(aggregator.window_count(), 0);
    }
}
