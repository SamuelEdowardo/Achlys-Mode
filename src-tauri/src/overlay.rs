use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

use crate::models::{OverlaySettings, OverlayStatus, OverlayWindowPayload};

const OVERLAY_WIDTH: f64 = 248.0;
const OVERLAY_HEIGHT: f64 = 176.0;
const OVERLAY_MARGIN: i32 = 18;

/// Synchronizes the separate always-on-top External Gaming Overlay window without game injection.
pub fn sync_overlay_window(
    app: &AppHandle,
    status: OverlayStatus,
    settings: &OverlaySettings,
    payload: &OverlayWindowPayload,
) {
    if status != OverlayStatus::Enabled {
        if let Some(win) = app.get_webview_window("overlay") {
            let _ = win.hide();
            let _ = win.emit("achlys-overlay-update", payload);
        }
        return;
    }

    let window = if let Some(existing) = app.get_webview_window("overlay") {
        existing
    } else {
        let builder = WebviewWindowBuilder::new(
            app,
            "overlay",
            WebviewUrl::App("index.html?window=overlay".into()),
        )
        .title("Achlys Gaming Overlay")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .inner_size(OVERLAY_WIDTH, OVERLAY_HEIGHT);

        match builder.build() {
            Ok(created) => created,
            Err(_) => return,
        }
    };

    position_overlay_window(&window, &settings.position);
    let _ = window.show();
    let _ = window.emit("achlys-overlay-update", payload);
}

fn position_overlay_window(window: &tauri::WebviewWindow, position: &str) {
    let Ok(Some(monitor)) = window.primary_monitor() else {
        return;
    };
    let screen = monitor.size();
    let scale = monitor.scale_factor();
    let w_px = (OVERLAY_WIDTH * scale) as i32;
    let h_px = (OVERLAY_HEIGHT * scale) as i32;

    let max_x = (screen.width as i32 - w_px - OVERLAY_MARGIN).max(OVERLAY_MARGIN);
    let max_y = (screen.height as i32 - h_px - OVERLAY_MARGIN).max(OVERLAY_MARGIN);

    let (x, y) = match position {
        "top-left" => (OVERLAY_MARGIN, OVERLAY_MARGIN),
        "bottom-left" => (OVERLAY_MARGIN, max_y),
        "bottom-right" => (max_x, max_y),
        _ => (max_x, OVERLAY_MARGIN),
    };

    let _ = window.set_position(PhysicalPosition::new(x, y));
}
