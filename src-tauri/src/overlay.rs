use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::models::{OverlaySettings, OverlayStatus, OverlayWindowPayload};

const OVERLAY_WIDTH: f64 = 204.0;
const OVERLAY_HEIGHT: f64 = 138.0;
const OVERLAY_MARGIN: i32 = 14;

static CREATING_OVERLAY: AtomicBool = AtomicBool::new(false);
static PENDING_OVERLAY: OnceLock<Mutex<Option<(OverlayStatus, OverlaySettings, OverlayWindowPayload)>>> =
    OnceLock::new();

fn pending_slot() -> &'static Mutex<Option<(OverlayStatus, OverlaySettings, OverlayWindowPayload)>> {
    PENDING_OVERLAY.get_or_init(|| Mutex::new(None))
}

/// Synchronizes the separate always-on-top External Gaming Overlay window without blocking IPC threads or injecting into games.
pub fn sync_overlay_window(
    app: &AppHandle,
    status: OverlayStatus,
    settings: &OverlaySettings,
    payload: &OverlayWindowPayload,
) {
    if let Ok(mut slot) = pending_slot().lock() {
        *slot = Some((status, settings.clone(), payload.clone()));
    }

    if let Some(existing) = app.get_webview_window("overlay") {
        apply_overlay_state(&existing, status, settings, payload);
        return;
    }

    if status != OverlayStatus::Enabled {
        return;
    }

    // Build WebView2 overlay windows off the synchronous IPC callback thread to avoid Windows WebView2 controller creation deadlocks.
    if CREATING_OVERLAY
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    let app_handle = app.clone();
    std::thread::spawn(move || {
        let builder = WebviewWindowBuilder::new(
            &app_handle,
            "overlay",
            WebviewUrl::App("index.html?window=overlay".into()),
        )
        .title("Achlys Gaming Overlay")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .inner_size(OVERLAY_WIDTH, OVERLAY_HEIGHT);

        let result = builder.build();
        CREATING_OVERLAY.store(false, Ordering::SeqCst);

        match result {
            Ok(created) => {
                let latest = pending_slot().lock().ok().and_then(|g| g.clone());
                if let Some((cur_status, cur_settings, cur_payload)) = latest {
                    apply_overlay_state(&created, cur_status, &cur_settings, &cur_payload);
                }
            }
            Err(err) => {
                tracing::error!("Failed to create external overlay window: {err}");
            }
        }
    });
}

fn apply_overlay_state(
    window: &WebviewWindow,
    status: OverlayStatus,
    settings: &OverlaySettings,
    payload: &OverlayWindowPayload,
) {
    if status != OverlayStatus::Enabled {
        let _ = window.hide();
        let _ = window.emit("achlys-overlay-update", payload);
        return;
    }

    let _ = window.set_ignore_cursor_events(true);
    apply_win32_overlay_styles(window);
    position_overlay_window(window, &settings.position);
    show_overlay_topmost_noactivate(window);
    let _ = window.emit("achlys-overlay-update", payload);
}

#[cfg(windows)]
fn apply_win32_overlay_styles(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    let Ok(raw_hwnd) = window.hwnd() else {
        return;
    };
    let hwnd = HWND(raw_hwnd.0);
    unsafe {
        let current = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let desired = current | (WS_EX_NOACTIVATE.0 as i32) | (WS_EX_TOOLWINDOW.0 as i32);
        if current != desired {
            SetWindowLongW(hwnd, GWL_EXSTYLE, desired);
        }
    }
}

#[cfg(not(windows))]
fn apply_win32_overlay_styles(_window: &WebviewWindow) {}

#[cfg(windows)]
fn show_overlay_topmost_noactivate(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    };

    if !window.is_visible().unwrap_or(false) {
        let _ = window.show();
    }
    let _ = window.set_always_on_top(true);
    if let Ok(raw_hwnd) = window.hwnd() {
        let hwnd = HWND(raw_hwnd.0);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

#[cfg(not(windows))]
fn show_overlay_topmost_noactivate(window: &WebviewWindow) {
    let _ = window.set_always_on_top(true);
    let _ = window.show();
}

fn position_overlay_window(window: &WebviewWindow, position: &str) {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .or_else(|| window.available_monitors().ok().and_then(|m| m.into_iter().next()));

    let Some(monitor) = monitor else {
        return;
    };

    let origin = monitor.position();
    let screen = monitor.size();
    let scale = monitor.scale_factor();
    let w_px = (OVERLAY_WIDTH * scale) as i32;
    let h_px = (OVERLAY_HEIGHT * scale) as i32;

    let min_x = origin.x + OVERLAY_MARGIN;
    let min_y = origin.y + OVERLAY_MARGIN;
    let max_x = (origin.x + screen.width as i32 - w_px - OVERLAY_MARGIN).max(min_x);
    let max_y = (origin.y + screen.height as i32 - h_px - OVERLAY_MARGIN).max(min_y);

    let (x, y) = match position {
        "top-left" => (min_x, min_y),
        "bottom-left" => (min_x, max_y),
        "bottom-right" => (max_x, max_y),
        _ => (max_x, min_y),
    };

    let _ = window.set_position(PhysicalPosition::new(x, y));
}
