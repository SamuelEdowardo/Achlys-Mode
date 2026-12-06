use std::collections::VecDeque;
use std::sync::Mutex;

use chrono::Utc;
use sysinfo::{Components, CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

use crate::models::SystemMetricsSample;

const MAX_RING_BUFFER_SAMPLES: usize = 120;

struct MonitorInner {
    system: System,
    components: Components,
    pdh_gpu: PdhGpuSampler,
    nvml_probe: NvmlTempProbe,
    history: VecDeque<SystemMetricsSample>,
}

/// Collects CPU, RAM, GPU, VRAM, and optional temperature samples in memory without per-second SQLite writes.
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
        // Defer temperature sensor refresh off the main startup thread so sysinfo WMI COM (MTA) does not conflict with Tauri OleInitialize (STA).
        let components = Components::new();
        let pdh_gpu = PdhGpuSampler::new();
        let nvml_probe = NvmlTempProbe::new();

        Self {
            inner: Mutex::new(MonitorInner {
                system,
                components,
                pdh_gpu,
                nvml_probe,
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
        guard.components.refresh(true);

        let cpu_usage_pct = guard.system.global_cpu_usage().clamp(0.0, 100.0);
        let ram_used_bytes = guard.system.used_memory();
        let ram_total_bytes = guard.system.total_memory();
        let ram_usage_pct = if ram_total_bytes > 0 {
            ((ram_used_bytes as f64 / ram_total_bytes as f64) * 100.0) as f32
        } else {
            0.0
        };

        let (cpu_temp_c, mut gpu_temp_c) = extract_temperatures(&guard.components);
        if gpu_temp_c.is_none() {
            gpu_temp_c = guard.nvml_probe.sample_gpu_temp_c();
        }
        let (vram_used_bytes, vram_total_bytes) = query_dxgi_vram();
        let gpu_usage_pct = guard.pdh_gpu.sample_3d_utilization();

        let mut sensor_notes = Vec::new();
        if gpu_usage_pct.is_none() {
            sensor_notes.push("GPU 3D utilization counter unavailable on this adapter.".to_string());
        }
        if vram_total_bytes.is_none() {
            sensor_notes.push("DXGI local VRAM telemetry unavailable on this device.".to_string());
        }
        if cpu_temp_c.is_none() && gpu_temp_c.is_none() {
            sensor_notes.push("Temperature sensors are not exposed by Windows without vendor drivers.".to_string());
        }
        sensor_notes.push(
            "FPS telemetry requires a compatible capture source and is never estimated.".to_string(),
        );

        let sample = SystemMetricsSample {
            timestamp_ms: Utc::now().timestamp_millis(),
            cpu_usage_pct,
            ram_used_bytes,
            ram_total_bytes,
            ram_usage_pct,
            gpu_usage_pct,
            vram_used_bytes,
            vram_total_bytes,
            cpu_temp_c,
            gpu_temp_c,
            fps: None,
            sensor_notes,
        };

        if guard.history.len() >= MAX_RING_BUFFER_SAMPLES {
            guard.history.pop_front();
        }
        guard.history.push_back(sample.clone());

        sample
    }

    pub fn latest_or_sample(&self) -> SystemMetricsSample {
        if let Ok(guard) = self.inner.lock() {
            if let Some(last) = guard.history.back() {
                return last.clone();
            }
        }
        self.sample_now()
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

fn extract_temperatures(components: &Components) -> (Option<f32>, Option<f32>) {
    let mut cpu_temp: Option<f32> = None;
    let mut gpu_temp: Option<f32> = None;

    for comp in components.iter() {
        let Some(temp) = comp.temperature() else {
            continue;
        };
        if !temp.is_finite() || temp <= 0.0 || temp > 150.0 {
            continue;
        }
        let label = comp.label().to_ascii_lowercase();
        if (label.contains("gpu")
            || label.contains("nvidia")
            || label.contains("radeon")
            || label.contains("amd gpu"))
            && gpu_temp.is_none()
        {
            gpu_temp = Some(temp);
        } else if (label.contains("cpu")
            || label.contains("package")
            || label.contains("tctl")
            || label.contains("tdie")
            || label.contains("core"))
            && cpu_temp.is_none()
        {
            cpu_temp = Some(temp);
        }
    }

    (cpu_temp, gpu_temp)
}

#[cfg(windows)]
fn query_dxgi_vram() -> (Option<u64>, Option<u64>) {
    use windows::core::Interface;
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
        DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
    };

    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return (None, None);
    };

    let mut index = 0u32;
    while let Ok(adapter1) = unsafe { factory.EnumAdapters1(index) } {
        index += 1;
        let Ok(desc) = (unsafe { adapter1.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let Ok(adapter3) = adapter1.cast::<IDXGIAdapter3>() else {
            continue;
        };
        let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        if unsafe {
            adapter3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
        }
        .is_ok()
        {
            let total = if desc.DedicatedVideoMemory > 0 {
                desc.DedicatedVideoMemory as u64
            } else {
                info.Budget
            };
            return (Some(info.CurrentUsage), Some(total));
        }
    }

    (None, None)
}

#[cfg(not(windows))]
fn query_dxgi_vram() -> (Option<u64>, Option<u64>) {
    (None, None)
}

#[cfg(windows)]
struct PdhGpuSampler {
    query: isize,
    counter: isize,
    primed: bool,
}

#[cfg(windows)]
impl PdhGpuSampler {
    fn new() -> Self {
        use windows::core::w;
        use windows::Win32::System::Performance::{
            PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW,
        };

        let mut query: isize = 0;
        let mut counter: isize = 0;
        let open_ok = unsafe { PdhOpenQueryW(None, 0, &mut query) } == 0;
        if !open_ok {
            return Self {
                query: 0,
                counter: 0,
                primed: false,
            };
        }

        let add_ok = unsafe {
            PdhAddEnglishCounterW(
                query,
                w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"),
                0,
                &mut counter,
            )
        } == 0;
        if !add_ok {
            return Self {
                query,
                counter: 0,
                primed: false,
            };
        }

        let primed = unsafe { PdhCollectQueryData(query) } == 0;
        Self {
            query,
            counter,
            primed,
        }
    }

    fn sample_3d_utilization(&mut self) -> Option<f32> {
        use windows::Win32::System::Performance::{
            PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_DOUBLE, PDH_MORE_DATA,
        };

        if self.query == 0 || self.counter == 0 {
            return None;
        }
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        if !self.primed {
            self.primed = true;
            return None;
        }

        let mut buffer_size: u32 = 0;
        let mut item_count: u32 = 0;
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            )
        };
        if status != PDH_MORE_DATA || buffer_size == 0 || item_count == 0 {
            return None;
        }

        let elem_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let capacity = (buffer_size as usize).div_ceil(elem_size);
        let mut buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![unsafe { std::mem::zeroed() }; capacity];

        let read_status = unsafe {
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(buffer.as_mut_ptr()),
            )
        };
        if read_status != 0 {
            return None;
        }

        let total: f64 = buffer
            .iter()
            .take(item_count as usize)
            .filter_map(|item| {
                let val = unsafe { item.FmtValue.Anonymous.doubleValue };
                if val.is_finite() && val >= 0.0 {
                    Some(val)
                } else {
                    None
                }
            })
            .sum();

        Some((total as f32).clamp(0.0, 100.0))
    }
}

#[cfg(windows)]
impl Drop for PdhGpuSampler {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                let _ = windows::Win32::System::Performance::PdhCloseQuery(self.query);
            }
        }
    }
}

#[cfg(not(windows))]
struct PdhGpuSampler;

#[cfg(not(windows))]
impl PdhGpuSampler {
    fn new() -> Self {
        Self
    }
    fn sample_3d_utilization(&mut self) -> Option<f32> {
        None
    }
}

#[cfg(windows)]
struct NvmlTempProbe {
    cli_path: Option<std::path::PathBuf>,
    last_checked: Option<std::time::Instant>,
    cached_temp: Option<f32>,
}

#[cfg(windows)]
impl NvmlTempProbe {
    fn new() -> Self {
        let candidates = [
            std::path::Path::new("C:\\Windows\\System32\\nvidia-smi.exe"),
            std::path::Path::new("C:\\Program Files\\NVIDIA Corporation\\NVSMI\\nvidia-smi.exe"),
        ];
        let cli_path = candidates.iter().find(|p| p.is_file()).map(|p| p.to_path_buf());
        Self {
            cli_path,
            last_checked: None,
            cached_temp: None,
        }
    }

    fn sample_gpu_temp_c(&mut self) -> Option<f32> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let path = self.cli_path.as_ref()?;
        let now = std::time::Instant::now();
        if let Some(prev) = self.last_checked {
            if now.duration_since(prev) < std::time::Duration::from_secs(3) {
                return self.cached_temp;
            }
        }
        self.last_checked = Some(now);

        let output = std::process::Command::new(path)
            .args(["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;

        if !output.status.success() {
            self.cached_temp = None;
            return None;
        }

        let parsed = String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .and_then(|line| line.trim().parse::<f32>().ok())
            .filter(|t| t.is_finite() && *t > 0.0 && *t <= 135.0);
        self.cached_temp = parsed;
        parsed
    }
}

#[cfg(not(windows))]
struct NvmlTempProbe;

#[cfg(not(windows))]
impl NvmlTempProbe {
    fn new() -> Self {
        Self
    }
    fn sample_gpu_temp_c(&mut self) -> Option<f32> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_ring_buffer_and_never_estimates_fps() {
        let engine = PerformanceMonitoringEngine::new();
        for _ in 0..(MAX_RING_BUFFER_SAMPLES + 10) {
            let s = engine.sample_now();
            assert!(s.fps.is_none());
        }
        let history = engine.recent_samples(200);
        assert_eq!(history.len(), MAX_RING_BUFFER_SAMPLES);
    }
}
