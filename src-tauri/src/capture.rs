use crate::settings::SavedRegion;
use arboard::Clipboard;
#[cfg(not(target_os = "macos"))]
use arboard::ImageData;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
#[cfg(any(target_os = "macos", test))]
use image::imageops::FilterType as ResizeFilter;
use image::imageops;
#[cfg(target_os = "macos")]
use image::ImageFormat;
use image::{ColorType, ImageEncoder, RgbaImage};
use serde::{Deserialize, Serialize};
#[cfg(not(target_os = "macos"))]
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use xcap::{Monitor, Window};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverlayMode {
    Region,
    Window,
    RecordRegion,
    RecordWindow,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FullscreenScope {
    CurrentMonitor,
    AllMonitors,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DelayedTarget {
    Region,
    Window,
    CurrentMonitor,
    AllMonitors,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorSnapshotMeta {
    pub id: u32,
    pub name: String,
    pub logical_x: f64,
    pub logical_y: f64,
    pub logical_width: f64,
    pub logical_height: f64,
    pub physical_x: i32,
    pub physical_y: i32,
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowOverlayRect {
    pub id: u32,
    pub title: String,
    pub app_name: String,
    pub pixel_x: i32,
    pub pixel_y: i32,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayBootstrap {
    pub session_id: u64,
    pub mode: OverlayMode,
    pub monitor: MonitorSnapshotMeta,
    pub windows: Vec<WindowOverlayRect>,
    pub include_window_shadow: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureMetadata {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub mode: String,
    pub source_name: String,
    pub captured_at_ms: u64,
    pub saved_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountdownState {
    pub remaining: u32,
    pub total: u32,
    pub target: DelayedTarget,
}

pub struct FrozenMonitor {
    pub meta: MonitorSnapshotMeta,
    pub image: RgbaImage,
    pub png_bytes: Vec<u8>,
    pub windows: Vec<WindowOverlayRect>,
}

pub struct OverlaySession {
    pub id: u64,
    pub mode: OverlayMode,
    pub monitors: HashMap<u32, FrozenMonitor>,
}

pub struct CaptureArtifact {
    pub meta: CaptureMetadata,
    pub image: RgbaImage,
    pub png_bytes: Vec<u8>,
}

pub struct CaptureState {
    pub session: Mutex<Option<OverlaySession>>,
    pub latest: Mutex<Option<CaptureArtifact>>,
    pub restore_main_after_overlay: Mutex<bool>,
    pub countdown_generation: AtomicU64,
    pub countdown: Mutex<Option<CountdownState>>,
    next_id: AtomicU64,
}

impl Default for CaptureState {
    fn default() -> Self {
        Self {
            session: Mutex::new(None),
            latest: Mutex::new(None),
            restore_main_after_overlay: Mutex::new(false),
            countdown_generation: AtomicU64::new(0),
            countdown: Mutex::new(None),
            next_id: AtomicU64::new(1),
        }
    }
}

impl CaptureState {
    pub fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn store_capture(
        &self,
        image: RgbaImage,
        mode: &str,
        source_name: &str,
    ) -> Result<CaptureMetadata, String> {
        let png_bytes = encode_png_fast(&image)?;
        let meta = CaptureMetadata {
            id: self.next_id(),
            width: image.width(),
            height: image.height(),
            mode: mode.to_string(),
            source_name: source_name.to_string(),
            captured_at_ms: now_millis(),
            saved_path: None,
        };
        *self.latest.lock().expect("latest capture lock poisoned") = Some(CaptureArtifact {
            meta: meta.clone(),
            image,
            png_bytes,
        });
        Ok(meta)
    }

    pub fn copy_latest_to_clipboard(&self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        let png_bytes = {
            let guard = self.latest.lock().expect("latest capture lock poisoned");
            guard
                .as_ref()
                .ok_or_else(|| "No captured image available".to_string())?
                .png_bytes
                .clone()
        };
        #[cfg(target_os = "macos")]
        {
            write_png_bytes_to_clipboard(&png_bytes)
        }

        #[cfg(not(target_os = "macos"))]
        {
            let image = {
                let guard = self.latest.lock().expect("latest capture lock poisoned");
                guard
                    .as_ref()
                    .ok_or_else(|| "No captured image available".to_string())?
                    .image
                    .clone()
            };
            write_image_to_clipboard(&image)
        }
    }

    pub fn latest_png_bytes(&self) -> Result<Vec<u8>, String> {
        let guard = self.latest.lock().expect("latest capture lock poisoned");
        Ok(guard
            .as_ref()
            .ok_or_else(|| "No captured image available".to_string())?
            .png_bytes
            .clone())
    }

    pub fn latest_rgba_image(&self) -> Result<RgbaImage, String> {
        let guard = self.latest.lock().expect("latest capture lock poisoned");
        Ok(guard
            .as_ref()
            .ok_or_else(|| "No captured image available".to_string())?
            .image
            .clone())
    }

    pub fn set_latest_saved_path(&self, saved_path: String) {
        let mut guard = self.latest.lock().expect("latest capture lock poisoned");
        if let Some(artifact) = guard.as_mut() {
            artifact.meta.saved_path = Some(saved_path);
        }
    }
}

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn encode_png_fast(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, FilterType::Up);
    encoder
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ColorType::Rgba8.into(),
        )
        .map_err(|err| format!("Failed to encode PNG: {err}"))?;
    Ok(bytes)
}

pub fn encode_png_default(image: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let encoder = PngEncoder::new(&mut bytes);
    encoder
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ColorType::Rgba8.into(),
        )
        .map_err(|err| format!("Failed to encode PNG: {err}"))?;
    Ok(bytes)
}

#[cfg(target_os = "macos")]
pub fn has_screen_capture_permission() -> bool {
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
    }
    unsafe { CGPreflightScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
pub fn has_screen_capture_permission() -> bool {
    true
}

#[cfg(target_os = "macos")]
pub fn request_screen_capture_permission(open_settings_if_denied: bool) -> bool {
    unsafe extern "C" {
        fn CGRequestScreenCaptureAccess() -> bool;
    }
    let granted = unsafe { CGRequestScreenCaptureAccess() };
    if !granted && open_settings_if_denied {
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
            .spawn();
    }
    granted
}

#[cfg(not(target_os = "macos"))]
pub fn request_screen_capture_permission(_open_settings_if_denied: bool) -> bool {
    true
}

#[derive(Debug, Clone)]
struct RawMonitorBounds {
    id: u32,
    name: String,
    raw_x: i32,
    raw_y: i32,
    raw_width: u32,
    raw_height: u32,
    scale_factor: f32,
    is_primary: bool,
}

fn read_monitor_bounds(monitor: &Monitor) -> Result<RawMonitorBounds, String> {
    let id = monitor.id().map_err(|err| err.to_string())?;
    let name = monitor
        .friendly_name()
        .or_else(|_| monitor.name())
        .unwrap_or_else(|_| format!("Display {id}"));
    let raw_x = monitor.x().map_err(|err| err.to_string())?;
    let raw_y = monitor.y().map_err(|err| err.to_string())?;
    let raw_width = monitor.width().map_err(|err| err.to_string())?;
    let raw_height = monitor.height().map_err(|err| err.to_string())?;
    let scale_factor = monitor
        .scale_factor()
        .ok()
        .filter(|scale| *scale > 0.0)
        .unwrap_or(1.0);
    let is_primary = monitor.is_primary().unwrap_or(false);
    Ok(RawMonitorBounds {
        id,
        name,
        raw_x,
        raw_y,
        raw_width,
        raw_height,
        scale_factor,
        is_primary,
    })
}

fn to_monitor_meta(raw: &RawMonitorBounds, pixel_width: u32, pixel_height: u32) -> MonitorSnapshotMeta {
    // On macOS, xcap reports CoreGraphics logical points; on Windows and X11 it reports physical pixels.
    let scale = f64::from(raw.scale_factor.max(1.0));
    let (logical_x, logical_y, logical_width, logical_height, physical_x, physical_y) =
        if cfg!(target_os = "macos") {
            (
                raw.raw_x as f64,
                raw.raw_y as f64,
                raw.raw_width as f64,
                raw.raw_height as f64,
                (f64::from(raw.raw_x) * scale).round() as i32,
                (f64::from(raw.raw_y) * scale).round() as i32,
            )
        } else {
            (
                f64::from(raw.raw_x) / scale,
                f64::from(raw.raw_y) / scale,
                f64::from(raw.raw_width) / scale,
                f64::from(raw.raw_height) / scale,
                raw.raw_x,
                raw.raw_y,
            )
        };

    MonitorSnapshotMeta {
        id: raw.id,
        name: raw.name.clone(),
        logical_x,
        logical_y,
        logical_width,
        logical_height,
        physical_x,
        physical_y,
        pixel_width,
        pixel_height,
        scale_factor: raw.scale_factor,
        is_primary: raw.is_primary,
    }
}

#[derive(Debug, Clone)]
struct RawWindowInfo {
    id: u32,
    title: String,
    app_name: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

fn is_ignored_system_window(app_name: &str, title: &str, height: u32) -> bool {
    let app = app_name.trim();
    let trimmed_title = title.trim();
    if matches!(
        app,
        "Dock"
            | "Window Server"
            | "WindowServer"
            | "MenuBarAgent"
            | "Control Center"
            | "ControlCenter"
            | "Notification Center"
            | "NotificationCenter"
            | "SystemUIServer"
            | "Wallpaper"
            | "Spotlight"
            | "TextInputMenuAgent"
            | "AutoFill"
            | "Program Manager"
            | "Windows Input Experience"
            | "TextInputHost"
            | "TextInputHost.exe"
            | "NVIDIA GeForce Overlay"
            | "MSCTFIME UI"
            | "Default IME"
    ) {
        return true;
    }
    if matches!(
        trimmed_title,
        "Program Manager" | "Windows Input Experience" | "MSCTFIME UI" | "Default IME"
    ) {
        return true;
    }
    if trimmed_title.is_empty()
        && matches!(
            app,
            "ApplicationFrameHost"
                | "ApplicationFrameHost.exe"
                | "explorer"
                | "explorer.exe"
                | "Windows Explorer"
                | "ShellExperienceHost"
                | "ShellExperienceHost.exe"
                | "SearchHost"
                | "SearchHost.exe"
                | "StartMenuExperienceHost"
                | "StartMenuExperienceHost.exe"
        )
    {
        return true;
    }
    if cfg!(target_os = "macos") && trimmed_title.is_empty() && height <= 44 {
        return true;
    }
    false
}

fn collect_visible_windows() -> Vec<RawWindowInfo> {
    let current_pid = std::process::id();
    let Ok(windows) = Window::all() else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for window in windows {
        let Ok(id) = window.id() else { continue };
        if window.pid().ok() == Some(current_pid) {
            continue;
        }
        if window.is_minimized().unwrap_or(false) {
            continue;
        }
        let Ok(width) = window.width() else { continue };
        let Ok(height) = window.height() else { continue };
        if width < 24 || height < 24 {
            continue;
        }
        let Ok(x) = window.x() else { continue };
        let Ok(y) = window.y() else { continue };
        let title = window.title().unwrap_or_default();
        let app_name = window.app_name().unwrap_or_default();
        if title.trim().is_empty() && app_name.trim().is_empty() {
            continue;
        }
        if is_ignored_system_window(&app_name, &title, height) {
            continue;
        }
        result.push(RawWindowInfo {
            id,
            title,
            app_name,
            x,
            y,
            width,
            height,
        });
    }
    result
}

fn map_windows_to_monitor(
    raw_monitor: &RawMonitorBounds,
    pixel_width: u32,
    pixel_height: u32,
    windows: &[RawWindowInfo],
) -> Vec<WindowOverlayRect> {
    if raw_monitor.raw_width == 0 || raw_monitor.raw_height == 0 {
        return Vec::new();
    }
    let ratio_x = f64::from(pixel_width) / f64::from(raw_monitor.raw_width);
    let ratio_y = f64::from(pixel_height) / f64::from(raw_monitor.raw_height);

    let mon_right = raw_monitor.raw_x + raw_monitor.raw_width as i32;
    let mon_bottom = raw_monitor.raw_y + raw_monitor.raw_height as i32;

    let mut mapped = Vec::new();
    for win in windows {
        let win_right = win.x + win.width as i32;
        let win_bottom = win.y + win.height as i32;
        let inter_left = win.x.max(raw_monitor.raw_x);
        let inter_top = win.y.max(raw_monitor.raw_y);
        let inter_right = win_right.min(mon_right);
        let inter_bottom = win_bottom.min(mon_bottom);
        if inter_right <= inter_left || inter_bottom <= inter_top {
            continue;
        }

        let px = ((inter_left - raw_monitor.raw_x) as f64 * ratio_x).round() as i32;
        let py = ((inter_top - raw_monitor.raw_y) as f64 * ratio_y).round() as i32;
        let pw = ((inter_right - inter_left) as f64 * ratio_x).round().max(1.0) as u32;
        let ph = ((inter_bottom - inter_top) as f64 * ratio_y).round().max(1.0) as u32;

        mapped.push(WindowOverlayRect {
            id: win.id,
            title: win.title.clone(),
            app_name: win.app_name.clone(),
            pixel_x: px,
            pixel_y: py,
            pixel_width: pw.min(pixel_width.saturating_sub(px.max(0) as u32)),
            pixel_height: ph.min(pixel_height.saturating_sub(py.max(0) as u32)),
        });
    }
    mapped
}

pub fn capture_frozen_session(
    session_id: u64,
    mode: OverlayMode,
) -> Result<(OverlaySession, Vec<MonitorSnapshotMeta>), String> {
    let monitors = Monitor::all().map_err(|err| format!("Failed to list monitors: {err}"))?;
    if monitors.is_empty() {
        return Err("No active monitors found".to_string());
    }

    let (visible_windows, captured_results) = std::thread::scope(|scope| {
        let windows_handle = scope.spawn(collect_visible_windows);
        let mut encode_handles = Vec::with_capacity(monitors.len());

        for monitor in monitors {
            let raw = read_monitor_bounds(&monitor)?;
            let image = monitor
                .capture_image()
                .map_err(|err| format!("Failed to capture monitor {}: {err}", raw.name))?;
            encode_handles.push(scope.spawn(move || -> Result<(RawMonitorBounds, RgbaImage, Vec<u8>), String> {
                let png_bytes = encode_png_fast(&image)?;
                Ok((raw, image, png_bytes))
            }));
        }

        let visible_windows = windows_handle.join().unwrap_or_default();
        let mut results = Vec::with_capacity(encode_handles.len());
        for handle in encode_handles {
            results.push(
                handle
                    .join()
                    .map_err(|_| "PNG encode worker panicked".to_string())??,
            );
        }
        Ok::<_, String>((visible_windows, results))
    })?;

    let mut frozen_map = HashMap::new();
    let mut metas = Vec::with_capacity(captured_results.len());

    for (raw, image, png_bytes) in captured_results {
        let meta = to_monitor_meta(&raw, image.width(), image.height());
        let windows = map_windows_to_monitor(&raw, image.width(), image.height(), &visible_windows);
        metas.push(meta.clone());
        frozen_map.insert(
            raw.id,
            FrozenMonitor {
                meta,
                image,
                png_bytes,
                windows,
            },
        );
    }

    Ok((
        OverlaySession {
            id: session_id,
            mode,
            monitors: frozen_map,
        },
        metas,
    ))
}

pub fn crop_rgba_clamped(
    image: &RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<RgbaImage, String> {
    if width == 0 || height == 0 {
        return Err("Capture region must have non-zero width and height".to_string());
    }
    if x >= image.width() || y >= image.height() {
        return Err("Capture region origin is outside the monitor image".to_string());
    }
    let clamped_w = width.min(image.width() - x);
    let clamped_h = height.min(image.height() - y);
    if clamped_w == 0 || clamped_h == 0 {
        return Err("Clamped capture region is empty".to_string());
    }
    Ok(imageops::crop_imm(image, x, y, clamped_w, clamped_h).to_image())
}

pub fn capture_window_by_id(
    frozen_monitor: &FrozenMonitor,
    window_id: u32,
    include_shadow: bool,
) -> Result<(RgbaImage, String), String> {
    let target_rect = frozen_monitor
        .windows
        .iter()
        .find(|win| win.id == window_id)
        .ok_or_else(|| format!("Window {window_id} not found in frozen session"))?;

    let source_name = if !target_rect.title.is_empty() {
        target_rect.title.clone()
    } else {
        target_rect.app_name.clone()
    };

    if include_shadow
        && let Ok(windows) = Window::all()
        && let Some(native_window) = windows.into_iter().find(|win| win.id().ok() == Some(window_id))
        && let Ok(native_img) = native_window.capture_image()
        && native_img.width() > 0
        && native_img.height() > 0
    {
        return Ok((native_img, source_name));
    }

    let cropped = crop_rgba_clamped(
        &frozen_monitor.image,
        target_rect.pixel_x.max(0) as u32,
        target_rect.pixel_y.max(0) as u32,
        target_rect.pixel_width,
        target_rect.pixel_height,
    )?;
    Ok((cropped, source_name))
}

#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone)]
pub struct StitchTile {
    pub logical_x: f64,
    pub logical_y: f64,
    pub logical_width: f64,
    pub logical_height: f64,
    pub scale_factor: f32,
    pub image: RgbaImage,
}

#[cfg(any(target_os = "macos", test))]
pub fn stitch_monitors(tiles: &[StitchTile]) -> Result<RgbaImage, String> {
    if tiles.is_empty() {
        return Err("No monitors available to stitch".to_string());
    }
    if tiles.len() == 1 {
        return Ok(tiles[0].image.clone());
    }

    let max_scale = tiles
        .iter()
        .map(|tile| f64::from(tile.scale_factor.max(1.0)))
        .fold(1.0_f64, f64::max);

    let min_x = tiles
        .iter()
        .map(|tile| tile.logical_x)
        .fold(f64::INFINITY, f64::min);
    let min_y = tiles
        .iter()
        .map(|tile| tile.logical_y)
        .fold(f64::INFINITY, f64::min);
    let max_x = tiles
        .iter()
        .map(|tile| tile.logical_x + tile.logical_width)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = tiles
        .iter()
        .map(|tile| tile.logical_y + tile.logical_height)
        .fold(f64::NEG_INFINITY, f64::max);

    let total_w = ((max_x - min_x) * max_scale).round().max(1.0) as u32;
    let total_h = ((max_y - min_y) * max_scale).round().max(1.0) as u32;
    let mut canvas = RgbaImage::new(total_w, total_h);

    for tile in tiles {
        let target_w = (tile.logical_width * max_scale).round().max(1.0) as u32;
        let target_h = (tile.logical_height * max_scale).round().max(1.0) as u32;
        let offset_x = ((tile.logical_x - min_x) * max_scale).round() as i64;
        let offset_y = ((tile.logical_y - min_y) * max_scale).round() as i64;

        if tile.image.width() == target_w && tile.image.height() == target_h {
            imageops::overlay(&mut canvas, &tile.image, offset_x, offset_y);
        } else {
            let resized = imageops::resize(&tile.image, target_w, target_h, ResizeFilter::Triangle);
            imageops::overlay(&mut canvas, &resized, offset_x, offset_y);
        }
    }

    Ok(canvas)
}

#[cfg(any(not(target_os = "macos"), test))]
#[derive(Debug, Clone)]
pub struct PhysicalStitchTile {
    pub physical_x: i32,
    pub physical_y: i32,
    pub image: RgbaImage,
}

#[cfg(any(not(target_os = "macos"), test))]
pub fn stitch_monitors_physical(tiles: &[PhysicalStitchTile]) -> Result<RgbaImage, String> {
    if tiles.is_empty() {
        return Err("No monitors available to stitch".to_string());
    }
    if tiles.len() == 1 {
        return Ok(tiles[0].image.clone());
    }

    let min_x = tiles.iter().map(|tile| i64::from(tile.physical_x)).min().unwrap_or(0);
    let min_y = tiles.iter().map(|tile| i64::from(tile.physical_y)).min().unwrap_or(0);
    let max_x = tiles
        .iter()
        .map(|tile| i64::from(tile.physical_x) + i64::from(tile.image.width()))
        .max()
        .unwrap_or(1);
    let max_y = tiles
        .iter()
        .map(|tile| i64::from(tile.physical_y) + i64::from(tile.image.height()))
        .max()
        .unwrap_or(1);

    let total_w = (max_x - min_x).max(1) as u32;
    let total_h = (max_y - min_y).max(1) as u32;
    let mut canvas = RgbaImage::new(total_w, total_h);

    for tile in tiles {
        let offset_x = i64::from(tile.physical_x) - min_x;
        let offset_y = i64::from(tile.physical_y) - min_y;
        imageops::overlay(&mut canvas, &tile.image, offset_x, offset_y);
    }

    Ok(canvas)
}

pub fn capture_fullscreen_image(
    scope: FullscreenScope,
    cursor_physical: Option<(f64, f64)>,
) -> Result<(RgbaImage, String), String> {
    let monitors = Monitor::all().map_err(|err| format!("Failed to list monitors: {err}"))?;
    if monitors.is_empty() {
        return Err("No active monitors found".to_string());
    }

    match scope {
        FullscreenScope::CurrentMonitor => {
            let chosen = pick_monitor_for_cursor(&monitors, cursor_physical)?;
            let raw = read_monitor_bounds(chosen)?;
            let image = chosen
                .capture_image()
                .map_err(|err| format!("Failed to capture monitor {}: {err}", raw.name))?;
            Ok((image, raw.name))
        }
        FullscreenScope::AllMonitors => {
            #[cfg(target_os = "macos")]
            {
                let mut tiles = Vec::with_capacity(monitors.len());
                for monitor in &monitors {
                    let raw = read_monitor_bounds(monitor)?;
                    let image = monitor
                        .capture_image()
                        .map_err(|err| format!("Failed to capture monitor {}: {err}", raw.name))?;
                    let meta = to_monitor_meta(&raw, image.width(), image.height());
                    tiles.push(StitchTile {
                        logical_x: meta.logical_x,
                        logical_y: meta.logical_y,
                        logical_width: meta.logical_width,
                        logical_height: meta.logical_height,
                        scale_factor: meta.scale_factor,
                        image,
                    });
                }
                let stitched = stitch_monitors(&tiles)?;
                Ok((stitched, format!("All Monitors ({})", tiles.len())))
            }
            #[cfg(not(target_os = "macos"))]
            {
                let mut tiles = Vec::with_capacity(monitors.len());
                for monitor in &monitors {
                    let raw = read_monitor_bounds(monitor)?;
                    let image = monitor
                        .capture_image()
                        .map_err(|err| format!("Failed to capture monitor {}: {err}", raw.name))?;
                    tiles.push(PhysicalStitchTile {
                        physical_x: raw.raw_x,
                        physical_y: raw.raw_y,
                        image,
                    });
                }
                let stitched = stitch_monitors_physical(&tiles)?;
                Ok((stitched, format!("All Monitors ({})", tiles.len())))
            }
        }
    }
}

fn pick_monitor_for_cursor(
    monitors: &[Monitor],
    cursor_physical: Option<(f64, f64)>,
) -> Result<&Monitor, String> {
    if let Some((cx, cy)) = cursor_physical {
        for monitor in monitors {
            let Ok(raw) = read_monitor_bounds(monitor) else { continue };
            let scale = if cfg!(target_os = "macos") {
                f64::from(raw.scale_factor.max(1.0))
            } else {
                1.0
            };
            let min_x = f64::from(raw.raw_x) * scale;
            let min_y = f64::from(raw.raw_y) * scale;
            let max_x = min_x + f64::from(raw.raw_width) * scale;
            let max_y = min_y + f64::from(raw.raw_height) * scale;
            if cx >= min_x && cx < max_x && cy >= min_y && cy < max_y {
                return Ok(monitor);
            }
        }
    }
    if let Some(primary) = monitors.iter().find(|m| m.is_primary().unwrap_or(false)) {
        return Ok(primary);
    }
    monitors
        .first()
        .ok_or_else(|| "No monitor available".to_string())
}

pub fn recapture_saved_region(region: &SavedRegion) -> Result<(RgbaImage, String), String> {
    let monitors = Monitor::all().map_err(|err| format!("Failed to list monitors: {err}"))?;
    let monitor = monitors
        .into_iter()
        .find(|m| m.id().ok() == Some(region.monitor_id))
        .ok_or_else(|| {
            format!(
                "Previously captured monitor (id {}) is no longer connected",
                region.monitor_id
            )
        })?;
    let raw = read_monitor_bounds(&monitor)?;
    let full = monitor
        .capture_image()
        .map_err(|err| format!("Failed to capture monitor {}: {err}", raw.name))?;
    let cropped = crop_rgba_clamped(
        &full,
        region.pixel_x,
        region.pixel_y,
        region.pixel_width,
        region.pixel_height,
    )?;
    Ok((cropped, raw.name))
}

fn is_supported_image_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "tif" | "tiff" | "bmp" | "gif" | "heic" | "heif"
    )
}

#[cfg(target_os = "macos")]
fn decode_bitmap_rep_to_rgba(rep: &objc2_app_kit::NSBitmapImageRep) -> Result<RgbaImage, String> {
    use objc2_app_kit::NSBitmapImageFileType;
    use objc2_foundation::NSDictionary;

    let empty_props = NSDictionary::new();
    let png_data = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &empty_props)
    }
    .ok_or_else(|| "Failed to convert macOS bitmap representation to PNG".to_string())?;
    let bytes = unsafe { png_data.as_bytes_unchecked() };
    let decoded = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|err| format!("Failed to decode macOS PNG image: {err}"))?;
    Ok(decoded.to_rgba8())
}

#[cfg(target_os = "macos")]
fn decode_ns_image_to_rgba(ns_image: &objc2_app_kit::NSImage) -> Result<RgbaImage, String> {
    use objc2::AnyThread;
    use objc2_app_kit::NSBitmapImageRep;

    if let Some(cg_image) = unsafe {
        ns_image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None)
    } {
        let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg_image);
        return decode_bitmap_rep_to_rgba(&rep);
    }

    if let Some(tiff_data) = ns_image.TIFFRepresentation()
        && let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff_data)
    {
        return decode_bitmap_rep_to_rgba(&rep);
    }

    Err("macOS NSImage does not contain bitmap pixel data".to_string())
}

fn decode_image_file(path: &Path) -> Result<RgbaImage, String> {
    if let Ok(decoded) = image::open(path) {
        return Ok(decoded.to_rgba8());
    }

    #[cfg(target_os = "macos")]
    {
        use objc2::rc::autoreleasepool;
        use objc2::AnyThread;
        use objc2_app_kit::NSImage;
        use objc2_foundation::NSString;

        if let Some(path_str) = path.to_str() {
            return autoreleasepool(|_| {
                let ns_path = NSString::from_str(path_str);
                let ns_image = NSImage::initWithContentsOfFile(NSImage::alloc(), &ns_path)
                    .ok_or_else(|| format!("Failed to open image file {}", path.display()))?;
                decode_ns_image_to_rgba(&ns_image)
            });
        }
    }

    Err(format!("Failed to decode image file {}", path.display()))
}

pub(crate) fn open_clipboard_with_retry() -> Result<Clipboard, String> {
    let attempts = if cfg!(target_os = "windows") { 5 } else { 1 };
    let mut last_err = String::new();
    for attempt in 0..attempts {
        match Clipboard::new() {
            Ok(clipboard) => return Ok(clipboard),
            Err(err) => {
                last_err = format!("Failed to access clipboard: {err}");
                if attempt + 1 < attempts {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }
        }
    }
    Err(last_err)
}

pub(crate) fn with_clipboard_write_retry<F>(mut op: F) -> Result<(), String>
where
    F: FnMut(&mut Clipboard) -> Result<(), String>,
{
    let attempts = if cfg!(target_os = "windows") { 5 } else { 1 };
    let mut last_err = String::new();
    for attempt in 0..attempts {
        match open_clipboard_with_retry().and_then(|mut cb| op(&mut cb)) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_err = err;
                if attempt + 1 < attempts {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }
        }
    }
    Err(last_err)
}

fn read_image_from_clipboard_files() -> Option<Result<RgbaImage, String>> {
    let mut clipboard = open_clipboard_with_retry().ok()?;
    let paths = clipboard.get().file_list().ok()?;
    let image_path = paths
        .into_iter()
        .find(|path| path.is_file() && is_supported_image_extension(path))?;
    Some(decode_image_file(&image_path))
}

#[cfg(target_os = "macos")]
pub fn read_image_from_clipboard() -> Result<RgbaImage, String> {
    use objc2::rc::autoreleasepool;
    use objc2::AnyThread;
    use objc2_app_kit::{
        NSBitmapImageRep, NSImage, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeTIFF,
    };
    use objc2_foundation::ns_string;

    let pasteboard_result: Option<Result<RgbaImage, String>> = autoreleasepool(|_| {
        let pasteboard = NSPasteboard::generalPasteboard();

        if let Some(png_data) = pasteboard.dataForType(unsafe { NSPasteboardTypePNG }) {
            let bytes = unsafe { png_data.as_bytes_unchecked() };
            if let Ok(decoded) = image::load_from_memory_with_format(bytes, ImageFormat::Png) {
                return Some(Ok(decoded.to_rgba8()));
            }
        }

        if let Some(jpeg_data) = pasteboard.dataForType(ns_string!("public.jpeg")) {
            let bytes = unsafe { jpeg_data.as_bytes_unchecked() };
            if let Ok(decoded) = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg) {
                return Some(Ok(decoded.to_rgba8()));
            }
        }

        for webp_uti in [ns_string!("public.webp"), ns_string!("org.webmproject.webp")] {
            if let Some(webp_data) = pasteboard.dataForType(webp_uti) {
                let bytes = unsafe { webp_data.as_bytes_unchecked() };
                if let Ok(decoded) = image::load_from_memory_with_format(bytes, ImageFormat::WebP)
                {
                    return Some(Ok(decoded.to_rgba8()));
                }
            }
        }

        if let Some(tiff_data) = pasteboard.dataForType(unsafe { NSPasteboardTypeTIFF })
            && let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff_data)
            && let Ok(rgba) = decode_bitmap_rep_to_rgba(&rep)
        {
            return Some(Ok(rgba));
        }

        if let Some(ns_image) = NSImage::initWithPasteboard(NSImage::alloc(), &pasteboard) {
            return Some(decode_ns_image_to_rgba(&ns_image));
        }

        None
    });

    if let Some(result) = pasteboard_result {
        return result;
    }

    if let Some(file_result) = read_image_from_clipboard_files() {
        return file_result;
    }

    Err("Clipboard does not contain an image".to_string())
}

#[cfg(not(target_os = "macos"))]
pub fn read_image_from_clipboard() -> Result<RgbaImage, String> {
    let mut clipboard = open_clipboard_with_retry()?;
    if let Ok(img) = clipboard.get_image() {
        return RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into_owned())
            .ok_or_else(|| "Failed to decode RGBA image from clipboard".to_string());
    }
    if let Some(file_result) = read_image_from_clipboard_files() {
        return file_result;
    }
    Err("Clipboard does not contain an image".to_string())
}

#[cfg(target_os = "macos")]
pub fn write_png_bytes_to_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    use objc2::rc::autoreleasepool;
    use objc2::AnyThread;
    use objc2_app_kit::{NSImage, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeTIFF};
    use objc2_foundation::NSData;

    autoreleasepool(|_| {
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();

        let png_data = NSData::with_bytes(png_bytes);
        let wrote_png = pasteboard.setData_forType(Some(&png_data), unsafe { NSPasteboardTypePNG });

        let mut wrote_tiff = false;
        if let Some(ns_image) = NSImage::initWithData(NSImage::alloc(), &png_data)
            && let Some(tiff_data) = ns_image.TIFFRepresentation()
        {
            wrote_tiff =
                pasteboard.setData_forType(Some(&tiff_data), unsafe { NSPasteboardTypeTIFF });
        }

        if wrote_png || wrote_tiff {
            Ok(())
        } else {
            Err("Failed to copy image to macOS clipboard".to_string())
        }
    })
}

#[cfg(not(target_os = "macos"))]
pub fn write_image_to_clipboard(image: &RgbaImage) -> Result<(), String> {
    with_clipboard_write_retry(|clipboard| {
        let data = ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: Cow::Borrowed(image.as_raw()),
        };
        clipboard
            .set_image(data)
            .map_err(|err| format!("Failed to copy image to clipboard: {err}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn crop_clamps_to_image_bounds() {
        let mut img = RgbaImage::new(100, 80);
        img.put_pixel(10, 20, Rgba([255, 0, 0, 255]));
        let cropped = crop_rgba_clamped(&img, 10, 20, 200, 100).expect("crop failed");
        assert_eq!(cropped.width(), 90);
        assert_eq!(cropped.height(), 60);
        assert_eq!(*cropped.get_pixel(0, 0), Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn crop_rejects_empty_or_out_of_bounds_region() {
        let img = RgbaImage::new(100, 80);
        assert!(crop_rgba_clamped(&img, 0, 0, 0, 10).is_err());
        assert!(crop_rgba_clamped(&img, 100, 0, 10, 10).is_err());
    }

    #[test]
    fn stitch_two_monitors_with_different_scales() {
        let left = RgbaImage::from_pixel(200, 100, Rgba([255, 0, 0, 255]));
        let right = RgbaImage::from_pixel(100, 50, Rgba([0, 255, 0, 255]));

        let stitched = stitch_monitors(&[
            StitchTile {
                logical_x: 0.0,
                logical_y: 0.0,
                logical_width: 100.0,
                logical_height: 50.0,
                scale_factor: 2.0,
                image: left,
            },
            StitchTile {
                logical_x: 100.0,
                logical_y: 0.0,
                logical_width: 100.0,
                logical_height: 50.0,
                scale_factor: 1.0,
                image: right,
            },
        ])
        .expect("stitch failed");

        assert_eq!(stitched.width(), 400);
        assert_eq!(stitched.height(), 100);
        assert_eq!(*stitched.get_pixel(10, 10), Rgba([255, 0, 0, 255]));
        assert_eq!(*stitched.get_pixel(350, 50), Rgba([0, 255, 0, 255]));
    }

    #[test]
    fn stitch_monitors_physical_handles_mixed_dpi_and_negative_coords() {
        let left_neg = RgbaImage::from_pixel(1920, 1080, Rgba([255, 0, 0, 255]));
        let primary_4k = RgbaImage::from_pixel(3840, 2160, Rgba([0, 255, 0, 255]));

        let stitched = stitch_monitors_physical(&[
            PhysicalStitchTile {
                physical_x: -1920,
                physical_y: 0,
                image: left_neg,
            },
            PhysicalStitchTile {
                physical_x: 0,
                physical_y: 0,
                image: primary_4k,
            },
        ])
        .expect("physical stitch failed");

        assert_eq!(stitched.width(), 5760);
        assert_eq!(stitched.height(), 2160);
        assert_eq!(*stitched.get_pixel(10, 10), Rgba([255, 0, 0, 255]));
        assert_eq!(*stitched.get_pixel(1919, 1079), Rgba([255, 0, 0, 255]));
        assert_eq!(*stitched.get_pixel(1920, 10), Rgba([0, 255, 0, 255]));
        assert_eq!(*stitched.get_pixel(5759, 2159), Rgba([0, 255, 0, 255]));
    }

    #[test]
    fn ignores_windows_shell_and_ime_system_windows() {
        assert!(is_ignored_system_window("explorer.exe", "Program Manager", 1080));
        assert!(is_ignored_system_window("TextInputHost.exe", "Windows Input Experience", 400));
        assert!(is_ignored_system_window("ApplicationFrameHost.exe", "", 800));
        assert!(!is_ignored_system_window("ApplicationFrameHost.exe", "Settings", 800));
        assert!(!is_ignored_system_window("Code.exe", "GodseonSnap - Visual Studio Code", 1000));
    }

    #[test]
    fn map_windows_scales_logical_to_pixel_coordinates() {
        let monitor = RawMonitorBounds {
            id: 1,
            name: "Main".to_string(),
            raw_x: 0,
            raw_y: 0,
            raw_width: 1000,
            raw_height: 500,
            scale_factor: 2.0,
            is_primary: true,
        };
        let windows = vec![
            RawWindowInfo {
                id: 7,
                title: "Editor".to_string(),
                app_name: "Code".to_string(),
                x: 100,
                y: 50,
                width: 400,
                height: 200,
            },
            RawWindowInfo {
                id: 8,
                title: "Offscreen".to_string(),
                app_name: "Other".to_string(),
                x: 1200,
                y: 0,
                width: 300,
                height: 300,
            },
        ];

        let mapped = map_windows_to_monitor(&monitor, 2000, 1000, &windows);
        assert_eq!(mapped.len(), 1);
        assert_eq!(mapped[0].id, 7);
        assert_eq!(mapped[0].pixel_x, 200);
        assert_eq!(mapped[0].pixel_y, 100);
        assert_eq!(mapped[0].pixel_width, 800);
        assert_eq!(mapped[0].pixel_height, 400);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_nsimage_and_tiff_decode_on_worker_thread() {
        use objc2::rc::autoreleasepool;
        use objc2::AnyThread;
        use objc2_app_kit::{NSBitmapImageRep, NSImage};
        use objc2_foundation::NSData;

        let mut src = RgbaImage::from_pixel(32, 20, Rgba([40, 120, 220, 255]));
        src.put_pixel(3, 5, Rgba([255, 64, 32, 200]));
        let png = encode_png_fast(&src).expect("encode_png_fast failed");

        let (via_tiff, via_ns_image) = std::thread::spawn(move || {
            autoreleasepool(|_| {
                let ns_data = NSData::with_bytes(&png);
                let ns_image = NSImage::initWithData(NSImage::alloc(), &ns_data)
                    .expect("NSImage::initWithData failed");
                let tiff_data = ns_image
                    .TIFFRepresentation()
                    .expect("TIFFRepresentation failed");
                let rep = NSBitmapImageRep::imageRepWithData(&tiff_data)
                    .expect("NSBitmapImageRep::imageRepWithData failed");
                let from_tiff = decode_bitmap_rep_to_rgba(&rep).expect("tiff decode failed");
                let from_ns = decode_ns_image_to_rgba(&ns_image).expect("ns_image decode failed");
                (from_tiff, from_ns)
            })
        })
        .join()
        .expect("worker thread panicked");

        assert_eq!(via_tiff.dimensions(), (32, 20));
        assert_eq!(via_ns_image.dimensions(), (32, 20));
        assert_eq!(*via_tiff.get_pixel(0, 0), Rgba([40, 120, 220, 255]));
        assert_eq!(*via_ns_image.get_pixel(0, 0), Rgba([40, 120, 220, 255]));
        assert_eq!(via_tiff.get_pixel(3, 5)[3], 200);
        assert_eq!(via_ns_image.get_pixel(3, 5)[3], 200);
    }

    #[test]
    #[ignore]
    fn live_monitor_capture_smoke() {
        let monitors = Monitor::all().expect("Monitor::all failed");
        assert!(!monitors.is_empty(), "Expected at least one active monitor");
        let first = &monitors[0];
        let raw = read_monitor_bounds(first).expect("read_monitor_bounds failed");
        let img = first.capture_image().expect("capture_image failed");
        assert!(img.width() > 0 && img.height() > 0);
        eprintln!(
            "Captured monitor '{}' (id={}): raw={}x{} scale={} pixel={}x{} permission={}",
            raw.name,
            raw.id,
            raw.raw_width,
            raw.raw_height,
            raw.scale_factor,
            img.width(),
            img.height(),
            has_screen_capture_permission()
        );
    }
}
