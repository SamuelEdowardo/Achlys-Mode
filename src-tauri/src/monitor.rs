use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use sysinfo::{Components, CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

use crate::models::SystemMetricsSample;

const MAX_RING_BUFFER_SAMPLES: usize = 120;
const FPS_WINDOW_MS: u64 = 1500;
const FPS_WARMUP_MS: u64 = 500;
const FPS_IDLE_TIMEOUT_MS: i64 = 15_000;

struct MonitorInner {
    system: System,
    components: Components,
    pdh_gpu: PdhGpuSampler,
    nvml_probe: NvmlTempProbe,
    fps_sampler: DxgiFpsSampler,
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
        let fps_sampler = DxgiFpsSampler::new();

        Self {
            inner: Mutex::new(MonitorInner {
                system,
                components,
                pdh_gpu,
                nvml_probe,
                fps_sampler,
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
        let (fps, fps_source, fps_note) = guard.fps_sampler.sample_fps();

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
        if let Some(note) = fps_note {
            sensor_notes.push(note);
        }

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
            fps,
            fps_source,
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

    pub fn latest_or_refresh(&self, max_age_ms: i64) -> SystemMetricsSample {
        if let Ok(guard) = self.inner.lock() {
            if let Some(last) = guard.history.back() {
                if Utc::now().timestamp_millis() - last.timestamp_ms < max_age_ms {
                    return last.clone();
                }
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
            fps_source: None,
            sensor_notes: vec![note.to_string()],
        }
    }
}

pub(crate) fn compute_fps_from_events(
    capture_active: bool,
    activated_at: Option<Instant>,
    events: &VecDeque<(Instant, u32)>,
    now: Instant,
) -> Option<f32> {
    if !capture_active {
        return None;
    }
    let started = activated_at?;
    let elapsed = now.saturating_duration_since(started);
    if elapsed < Duration::from_millis(FPS_WARMUP_MS) {
        return None;
    }

    let window = Duration::from_millis(FPS_WINDOW_MS);
    let effective_secs = elapsed.min(window).as_secs_f64();
    if effective_secs <= 0.0 {
        return None;
    }

    let cutoff = now.checked_sub(window).unwrap_or(started);
    let total_frames: u64 = events
        .iter()
        .filter(|(ts, _)| *ts >= cutoff)
        .map(|(_, frames)| *frames as u64)
        .sum();

    Some(((total_frames as f64 / effective_secs) as f32).clamp(0.0, 1000.0))
}

struct DxgiFpsState {
    capture_active: bool,
    activated_at: Option<Instant>,
    events: VecDeque<(Instant, u32)>,
    source_note: Option<String>,
}

struct DxgiFpsShared {
    last_requested_ms: AtomicI64,
    shutdown: AtomicBool,
    state: Mutex<DxgiFpsState>,
}

struct DxgiFpsSampler {
    shared: Arc<DxgiFpsShared>,
    started: bool,
}

impl DxgiFpsSampler {
    fn new() -> Self {
        Self {
            shared: Arc::new(DxgiFpsShared {
                last_requested_ms: AtomicI64::new(0),
                shutdown: AtomicBool::new(false),
                state: Mutex::new(DxgiFpsState {
                    capture_active: false,
                    activated_at: None,
                    events: VecDeque::with_capacity(256),
                    source_note: None,
                }),
            }),
            started: false,
        }
    }

    fn sample_fps(&mut self) -> (Option<f32>, Option<String>, Option<String>) {
        self.shared
            .last_requested_ms
            .store(Utc::now().timestamp_millis(), Ordering::Relaxed);

        #[cfg(windows)]
        if !self.started {
            self.started = true;
            let shared = Arc::clone(&self.shared);
            let _ = std::thread::Builder::new()
                .name("achlys-dxgi-fps".to_string())
                .spawn(move || run_dxgi_fps_loop(shared));
        }

        let Ok(mut state) = self.shared.state.lock() else {
            return (
                None,
                None,
                Some("FPS sampler lock unavailable.".to_string()),
            );
        };

        let now = Instant::now();
        let cutoff = now
            .checked_sub(Duration::from_millis(FPS_WINDOW_MS))
            .unwrap_or(now);
        while state.events.front().is_some_and(|(ts, _)| *ts < cutoff) {
            state.events.pop_front();
        }

        let fps = compute_fps_from_events(state.capture_active, state.activated_at, &state.events, now);
        if let Some(value) = fps {
            return (
                Some(value),
                Some("DXGI Display Output".to_string()),
                None,
            );
        }

        let note = state.source_note.clone().or_else(|| {
            Some("DXGI display frame counter warming up; values are never estimated.".to_string())
        });
        (None, None, note)
    }
}

impl Drop for DxgiFpsSampler {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Release);
    }
}

#[cfg(windows)]
fn open_dxgi_duplication(
) -> Result<windows::Win32::Graphics::Dxgi::IDXGIOutputDuplication, String> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION,
    };
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory1, IDXGIOutput1,
        DXGI_ADAPTER_FLAG_SOFTWARE,
    };

    let factory: IDXGIFactory1 =
        unsafe { CreateDXGIFactory1() }.map_err(|_| "DXGI factory unavailable".to_string())?;

    let mut last_err = String::from(
        "Desktop DXGI display output capture unavailable (exclusive fullscreen, lock screen, or headless session).",
    );

    for adapter_idx in 0..8 {
        let Ok(adapter1) = (unsafe { factory.EnumAdapters1(adapter_idx) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter1.GetDesc1() }) else {
            continue;
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let Ok(adapter) = adapter1.cast::<IDXGIAdapter>() else {
            continue;
        };

        for output_idx in 0..8 {
            let Ok(output) = (unsafe { adapter1.EnumOutputs(output_idx) }) else {
                break;
            };
            let Ok(out_desc) = (unsafe { output.GetDesc() }) else {
                continue;
            };
            if !out_desc.AttachedToDesktop.as_bool() {
                continue;
            }
            let Ok(output1) = output.cast::<IDXGIOutput1>() else {
                continue;
            };

            let mut d3d_device: Option<ID3D11Device> = None;
            let dev_res = unsafe {
                D3D11CreateDevice(
                    &adapter,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    None,
                    D3D11_CREATE_DEVICE_FLAG(0),
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d_device),
                    None,
                    None,
                )
            };
            if let Err(err) = dev_res {
                last_err = format!("D3D11CreateDevice failed (0x{:08x})", err.code().0 as u32);
                continue;
            }
            let Some(device) = d3d_device else {
                continue;
            };

            match unsafe { output1.DuplicateOutput(&device) } {
                Ok(dupl) => {
                    tracing::info!("DXGI Output Duplication FPS monitor attached cleanly");
                    return Ok(dupl);
                }
                Err(err) => {
                    last_err = format!(
                        "DXGI DuplicateOutput unavailable (0x{:08x}; exclusive fullscreen or lock screen)",
                        err.code().0 as u32
                    );
                }
            }
        }
    }

    Err(last_err)
}

#[cfg(windows)]
fn run_dxgi_fps_loop(shared: Arc<DxgiFpsShared>) {
    use windows::Win32::Graphics::Dxgi::{
        IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
    };

    let mut dupl: Option<IDXGIOutputDuplication> = None;

    while !shared.shutdown.load(Ordering::Acquire) {
        let now_ms = Utc::now().timestamp_millis();
        let last_req = shared.last_requested_ms.load(Ordering::Relaxed);
        if now_ms - last_req > FPS_IDLE_TIMEOUT_MS {
            if dupl.take().is_some() {
                if let Ok(mut st) = shared.state.lock() {
                    st.capture_active = false;
                    st.activated_at = None;
                    st.events.clear();
                }
            }
            std::thread::sleep(Duration::from_millis(350));
            continue;
        }

        if dupl.is_none() {
            match open_dxgi_duplication() {
                Ok(d) => {
                    dupl = Some(d);
                    if let Ok(mut st) = shared.state.lock() {
                        st.capture_active = true;
                        st.activated_at = Some(Instant::now());
                        st.events.clear();
                        st.source_note = None;
                    }
                }
                Err(msg) => {
                    if let Ok(mut st) = shared.state.lock() {
                        st.capture_active = false;
                        st.activated_at = None;
                        st.events.clear();
                        st.source_note = Some(msg);
                    }
                    std::thread::sleep(Duration::from_millis(1000));
                    continue;
                }
            }
        }

        let Some(ref active_dupl) = dupl else {
            continue;
        };

        let mut frame_info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        let acquire_res = unsafe { active_dupl.AcquireNextFrame(120, &mut frame_info, &mut resource) };

        match acquire_res {
            Ok(()) => {
                drop(resource);
                let _ = unsafe { active_dupl.ReleaseFrame() };
                if frame_info.LastPresentTime != 0 && frame_info.AccumulatedFrames > 0 {
                    if let Ok(mut st) = shared.state.lock() {
                        let now = Instant::now();
                        st.events.push_back((now, frame_info.AccumulatedFrames));
                        let cutoff = now
                            .checked_sub(Duration::from_millis(FPS_WINDOW_MS))
                            .unwrap_or(now);
                        while st.events.front().is_some_and(|(ts, _)| *ts < cutoff) {
                            st.events.pop_front();
                        }
                    }
                }
            }
            Err(err) if err.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                if let Ok(mut st) = shared.state.lock() {
                    let now = Instant::now();
                    let cutoff = now
                        .checked_sub(Duration::from_millis(FPS_WINDOW_MS))
                        .unwrap_or(now);
                    while st.events.front().is_some_and(|(ts, _)| *ts < cutoff) {
                        st.events.pop_front();
                    }
                }
            }
            Err(_) => {
                // Exclusive fullscreen, UAC, or resolution switch drops DXGI duplication cleanly until display reattaches.
                dupl = None;
                if let Ok(mut st) = shared.state.lock() {
                    st.capture_active = false;
                    st.activated_at = None;
                    st.events.clear();
                    st.source_note = Some(
                        "DXGI display capture paused (exclusive fullscreen or display switch)."
                            .to_string(),
                    );
                }
                std::thread::sleep(Duration::from_millis(500));
            }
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
    fn computes_real_fps_only_from_measured_window_and_respects_warmup() {
        let start = Instant::now();
        let mut events = VecDeque::new();
        assert!(compute_fps_from_events(false, Some(start), &events, start + Duration::from_secs(1)).is_none());
        assert!(compute_fps_from_events(true, Some(start), &events, start + Duration::from_millis(200)).is_none());

        let idle_fps = compute_fps_from_events(true, Some(start), &events, start + Duration::from_secs(1))
            .expect("after warmup idle desktop reads 0");
        assert_eq!(idle_fps, 0.0);

        for i in 1..=60 {
            events.push_back((start + Duration::from_millis(i * 16), 1));
        }
        let measured = compute_fps_from_events(true, Some(start), &events, start + Duration::from_secs(1))
            .expect("measured fps present");
        assert!((measured - 60.0).abs() < 0.01);
    }

    #[test]
    fn bounds_ring_buffer_and_never_estimates_fps() {
        let engine = PerformanceMonitoringEngine::new();
        for _ in 0..(MAX_RING_BUFFER_SAMPLES + 10) {
            let s = engine.sample_now();
            if let Some(fps) = s.fps {
                assert!(fps.is_finite() && (0.0..=1000.0).contains(&fps));
                assert!(s.fps_source.is_some());
            } else {
                assert!(s.fps_source.is_none());
            }
        }
        let history = engine.recent_samples(200);
        assert_eq!(history.len(), MAX_RING_BUFFER_SAMPLES);
    }
}
