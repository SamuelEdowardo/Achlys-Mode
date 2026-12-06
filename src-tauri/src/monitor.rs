use std::collections::VecDeque;
use std::sync::Mutex;

use chrono::Utc;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

use crate::models::SystemMetricsSample;

const MAX_RING_BUFFER_SAMPLES: usize = 120;

struct MonitorInner {
    system: System,
    history: VecDeque<SystemMetricsSample>,
}

/// Collects CPU and RAM samples in an in-memory ring buffer without per-second disk writes.
pub struct PerformanceMonitoringEngine {
    inner: Mutex<MonitorInner>,
}

impl PerformanceMonitoringEngine {
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything());
        let mut system = System::new_with_specifics(refresh);
        system.refresh_cpu_usage();
        system.refresh_memory();

        Self {
            inner: Mutex::new(MonitorInner {
                system,
                history: VecDeque::with_capacity(MAX_RING_BUFFER_SAMPLES),
            }),
        }
    }

    pub fn sample_now(&self) -> SystemMetricsSample {
        let Ok(mut guard) = self.inner.lock() else {
            return Self::fallback_sample("Monitoring mutex unavailable; returning empty fallback.");
        };

        guard.system.refresh_cpu_usage();
        guard.system.refresh_memory();

        let cpu_usage_pct = guard.system.global_cpu_usage().clamp(0.0, 100.0);
        let ram_used_bytes = guard.system.used_memory();
        let ram_total_bytes = guard.system.total_memory();
        let ram_usage_pct = if ram_total_bytes > 0 {
            ((ram_used_bytes as f64 / ram_total_bytes as f64) * 100.0) as f32
        } else {
            0.0
        };

        let sample = SystemMetricsSample {
            timestamp_ms: Utc::now().timestamp_millis(),
            cpu_usage_pct,
            ram_used_bytes,
            ram_total_bytes,
            ram_usage_pct,
            gpu_usage_pct: None,
            vram_used_bytes: None,
            vram_total_bytes: None,
            cpu_temp_c: None,
            gpu_temp_c: None,
            fps: None,
            sensor_notes: vec![
                "GPU, VRAM, and temperature sensors are scheduled for P1.".to_string(),
                "FPS telemetry requires a compatible capture source and is never estimated.".to_string(),
            ],
        };

        if guard.history.len() >= MAX_RING_BUFFER_SAMPLES {
            guard.history.pop_front();
        }
        guard.history.push_back(sample.clone());

        sample
    }

    pub fn recent_samples(&self, limit: usize) -> Vec<SystemMetricsSample> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        let take_count = limit.min(guard.history.len());
        guard
            .history
            .iter()
            .skip(guard.history.len().saturating_sub(take_count))
            .cloned()
            .collect()
    }

    fn fallback_sample(note: &str) -> SystemMetricsSample {
        SystemMetricsSample {
            timestamp_ms: Utc::now().timestamp_millis(),
            cpu_usage_pct: 0.0,
            ram_used_bytes: 0,
            ram_total_bytes: 0,
            ram_usage_pct: 0.0,
            gpu_usage_pct: None,
            vram_used_bytes: None,
            vram_total_bytes: None,
            cpu_temp_c: None,
            gpu_temp_c: None,
            fps: None,
            sensor_notes: vec![note.to_string()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_ring_buffer_and_keeps_missing_sensors_none() {
        let engine = PerformanceMonitoringEngine::new();
        for _ in 0..(MAX_RING_BUFFER_SAMPLES + 10) {
            let s = engine.sample_now();
            assert!(s.gpu_usage_pct.is_none());
            assert!(s.fps.is_none());
        }
        let history = engine.recent_samples(200);
        assert_eq!(history.len(), MAX_RING_BUFFER_SAMPLES);
    }
}
