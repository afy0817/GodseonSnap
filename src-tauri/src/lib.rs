mod audio;
mod capture;
mod deep_link;
mod export;
mod ffmpeg;
mod ocr;
mod pin;
mod qr;
mod recording;
mod settings;
mod shortcuts;

use audio::{list_mic_devices, AudioInputDevice, AudioMode};
use capture::{
    capture_frozen_session, capture_fullscreen_image, capture_window_by_id, crop_rgba_clamped,
    has_screen_capture_permission, read_image_from_clipboard, recapture_saved_region,
    CaptureMetadata, CaptureState, CountdownState, DelayedTarget, FullscreenScope,
    MonitorSnapshotMeta, OverlayBootstrap, OverlayMode,
};
use export::{
    copy_png_bytes_to_clipboard, decode_png_bytes, prepare_drag_png_with_icon,
    resolve_quick_save_path, save_png_bytes_to_path, save_rgba_image_to_path,
    write_text_to_clipboard, PreparedDragFiles,
};
use ffmpeg::{locate_ffmpeg, FfmpegStatus, RecordingFormat};
use ocr::{OcrEngineState, OcrOutputResult};
use pin::{PinMetadata, PinState};
use qr::{decode_qr_from_rgba, QrMatch};
use recording::{
    RecordingBorderRect, RecordingFinishedPayload, RecordingStartContext, RecordingStartRequest,
    RecordingState, RecordingStatusSnapshot, RecordingTarget,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use settings::{
    load_settings, normalize_delay_seconds, normalize_settings, save_settings, ImageFormatSetting,
    LanguagePreference, SavedRegion, Settings,
};
use deep_link::{has_deep_link_arg, parse_deep_link, DeepLinkAction};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_deep_link::DeepLinkExt;
use shortcuts::{should_trigger, ShortcutAction, ShortcutRegistry, ShortcutStatus};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tauri::image::Image;
use tauri::ipc::{CommandArg, CommandItem, InvokeBody, InvokeError, Request, Response};
#[cfg(target_os = "macos")]
use tauri::menu::{AboutMetadata, Menu, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID};
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[derive(Default)]
struct AppLifecycleState {
    allow_exit: AtomicBool,
    pending_open_settings: AtomicBool,
}

#[derive(Default)]
struct TrayBlinkState {
    generation: AtomicU64,
}

fn percent_decode_utf8(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return Err("Incomplete percent-encoding in IPC metadata".to_string());
            }
            let hex = std::str::from_utf8(&bytes[idx + 1..idx + 3])
                .map_err(|err| format!("Invalid percent-encoding in IPC metadata: {err}"))?;
            let value = u8::from_str_radix(hex, 16)
                .map_err(|err| format!("Invalid hex escape in IPC metadata: {err}"))?;
            out.push(value);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out).map_err(|err| format!("Invalid UTF-8 in IPC metadata: {err}"))
}

struct RawBinaryPayload {
    bytes: Vec<u8>,
    meta_json: Option<String>,
}

impl RawBinaryPayload {
    fn parse_meta<T: DeserializeOwned>(&self) -> Result<T, String> {
        let raw = self
            .meta_json
            .as_deref()
            .ok_or_else(|| "Missing x-meta header for binary IPC payload".to_string())?;
        serde_json::from_str(raw).map_err(|err| format!("Invalid x-meta JSON payload: {err}"))
    }
}

impl<'de, R: tauri::Runtime> CommandArg<'de, R> for RawBinaryPayload {
    fn from_command(command: CommandItem<'de, R>) -> Result<Self, InvokeError> {
        let request = Request::from_command(command)?;
        let bytes = match request.body() {
            InvokeBody::Raw(raw) => raw.clone(),
            InvokeBody::Json(_) => {
                return Err(InvokeError::from("Expected raw binary IPC payload"));
            }
        };
        let meta_json = match request.headers().get("x-meta") {
            Some(value) => {
                let encoded = value
                    .to_str()
                    .map_err(|err| InvokeError::from(format!("Invalid x-meta header: {err}")))?;
                Some(percent_decode_utf8(encoded).map_err(InvokeError::from)?)
            }
            None => None,
        };
        Ok(Self { bytes, meta_json })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavePngAsMeta {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceNameMeta {
    source_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatePinMeta {
    width: u32,
    height: u32,
    title: String,
}

pub struct AppSettingsState {
    config_dir: PathBuf,
    settings: Mutex<Settings>,
}

impl AppSettingsState {
    fn get(&self) -> Settings {
        self.settings
            .lock()
            .expect("settings lock poisoned")
            .clone()
    }

    fn update(&self, mut next: Settings) -> Result<Settings, String> {
        normalize_settings(&mut next);
        save_settings(&self.config_dir, &next)?;
        *self.settings.lock().expect("settings lock poisoned") = next.clone();
        Ok(next)
    }

    fn save_last_region(&self, region: SavedRegion) -> Result<(), String> {
        let mut guard = self.settings.lock().expect("settings lock poisoned");
        guard.last_region = Some(region);
        save_settings(&self.config_dir, &guard)
    }

    fn next_save_sequence(&self) -> Result<u64, String> {
        let mut guard = self.settings.lock().expect("settings lock poisoned");
        let seq = guard.save_sequence.max(1);
        guard.save_sequence = seq + 1;
        save_settings(&self.config_dir, &guard)?;
        Ok(seq)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub os: String,
    pub display_server: String,
    pub screen_capture_permission: bool,
    pub system_locale: String,
    pub managed_by_store: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsUpdateResult {
    pub settings: Settings,
    pub shortcut_status: ShortcutStatus,
}

fn resolve_linux_display_server(
    xdg_session_type: Option<&str>,
    wayland_display: Option<&str>,
    x11_display: Option<&str>,
) -> &'static str {
    if let Some(session_type) = xdg_session_type {
        match session_type.trim().to_ascii_lowercase().as_str() {
            "wayland" => return "wayland",
            "x11" => return "x11",
            _ => {}
        }
    }
    if wayland_display.is_some_and(|value| !value.trim().is_empty()) {
        return "wayland";
    }
    if x11_display.is_some_and(|value| !value.trim().is_empty()) {
        return "x11";
    }
    "unknown"
}

pub fn detect_display_server() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        let session_type = std::env::var("XDG_SESSION_TYPE").ok();
        let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
        let x11_display = std::env::var("DISPLAY").ok();
        resolve_linux_display_server(
            session_type.as_deref(),
            wayland_display.as_deref(),
            x11_display.as_deref(),
        )
    } else {
        "unknown"
    }
}

#[cfg(target_os = "windows")]
mod win_platform {
    use std::ffi::c_void;

    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const KEY_SET_VALUE: u32 = 0x0002;
    const RRF_RT_REG_SZ: u32 = 0x0000_0002;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_DONOTROUND: u32 = 1;
    const HWND_TOPMOST: *mut c_void = (-1_isize) as *mut c_void;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            hkey: isize,
            lp_sub_key: *const u16,
            lp_value: *const u16,
            dw_flags: u32,
            pdw_type: *mut u32,
            pv_data: *mut c_void,
            pcb_data: *mut u32,
        ) -> i32;
        fn RegOpenKeyExW(
            hkey: isize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut isize,
        ) -> i32;
        fn RegDeleteValueW(hkey: isize, lp_value_name: *const u16) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowPos(
            hwnd: *mut c_void,
            hwnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentPackageFullName(
            package_full_name_length: *mut u32,
            package_full_name: *mut u16,
        ) -> i32;
    }

    const MSIX_STARTUP_TASK_ID: &str = "GodseonSnapStartup";

    pub fn is_packaged_windows_app() -> bool {
        const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
        const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
        let mut len: u32 = 0;
        let rc = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
        rc != APPMODEL_ERROR_NO_PACKAGE && (rc == 0 || rc == ERROR_INSUFFICIENT_BUFFER)
    }

    pub fn was_launched_by_startup_task() -> bool {
        if !is_packaged_windows_app() {
            return false;
        }
        use windows::ApplicationModel::Activation::ActivationKind;
        use windows::ApplicationModel::AppInstance;
        AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
    }

    pub fn get_msix_autostart_enabled() -> Result<bool, String> {
        use windows::ApplicationModel::{StartupTask, StartupTaskState};
        use windows::core::HSTRING;
        let task = StartupTask::GetAsync(&HSTRING::from(MSIX_STARTUP_TASK_ID))
            .map_err(|err| format!("Failed to query MSIX StartupTask: {err}"))?
            .join()
            .map_err(|err| format!("Failed to resolve MSIX StartupTask: {err}"))?;
        let state = task
            .State()
            .map_err(|err| format!("Failed to read MSIX StartupTask state: {err}"))?;
        Ok(matches!(
            state,
            StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
        ))
    }

    pub fn set_msix_autostart_enabled(enabled: bool) -> Result<bool, String> {
        use windows::ApplicationModel::{StartupTask, StartupTaskState};
        use windows::core::HSTRING;
        let task = StartupTask::GetAsync(&HSTRING::from(MSIX_STARTUP_TASK_ID))
            .map_err(|err| format!("Failed to query MSIX StartupTask: {err}"))?
            .join()
            .map_err(|err| format!("Failed to resolve MSIX StartupTask: {err}"))?;
        if enabled {
            let state = task
                .RequestEnableAsync()
                .map_err(|err| format!("Failed to request MSIX StartupTask enable: {err}"))?
                .join()
                .map_err(|err| format!("Failed to enable MSIX StartupTask: {err}"))?;
            Ok(matches!(
                state,
                StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy
            ))
        } else {
            task.Disable()
                .map_err(|err| format!("Failed to disable MSIX StartupTask: {err}"))?;
            Ok(false)
        }
    }

    fn wide_null(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_system_light_theme() -> bool {
        let sub_key = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let value = wide_null("SystemUsesLightTheme");
        let mut data: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub_key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut data as *mut u32).cast::<c_void>(),
                &mut size,
            )
        };
        status == 0 && data != 0
    }

    pub fn read_autostart_run_value(value_name: &str) -> Option<String> {
        let sub_key = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let value = wide_null(value_name);
        let mut size: u32 = 0;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub_key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if status != 0 || size == 0 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub_key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast::<c_void>(),
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }
        let utf16_len = (size as usize / 2).min(buf.len());
        let slice = &buf[..utf16_len];
        let trimmed = match slice.iter().position(|&c| c == 0) {
            Some(pos) => &slice[..pos],
            None => slice,
        };
        String::from_utf16(trimmed).ok()
    }

    pub fn delete_autostart_run_value(value_name: &str) {
        let value = wide_null(value_name);
        for sub_key_str in [
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ] {
            let sub_key = wide_null(sub_key_str);
            let mut key: isize = 0;
            let status = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    sub_key.as_ptr(),
                    0,
                    KEY_SET_VALUE,
                    &mut key,
                )
            };
            if status == 0 {
                unsafe {
                    let _ = RegDeleteValueW(key, value.as_ptr());
                    let _ = RegCloseKey(key);
                }
            }
        }
    }

    pub fn disable_rounded_corners(hwnd: *mut c_void) {
        let corner_pref = DWMWCP_DONOTROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&corner_pref as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    pub fn promote_topmost(hwnd: *mut c_void, activate: bool) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | if activate { 0 } else { SWP_NOACTIVATE };
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
    }

    pub fn focus_window(hwnd: *mut c_void) {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub fn set_transitions_disabled(hwnd: *mut c_void, disable: bool) {
        let value: u32 = u32::from(disable);
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                (&value as *const u32).cast::<c_void>(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

fn pick_focused_monitor_id(
    metas: &[MonitorSnapshotMeta],
    cursor_physical: Option<(f64, f64)>,
) -> Option<u32> {
    if let Some((cx, cy)) = cursor_physical {
        for meta in metas {
            let min_x = f64::from(meta.physical_x);
            let min_y = f64::from(meta.physical_y);
            let max_x = min_x + f64::from(meta.pixel_width);
            let max_y = min_y + f64::from(meta.pixel_height);
            if cx >= min_x && cx < max_x && cy >= min_y && cy < max_y {
                return Some(meta.id);
            }
        }
    }
    metas
        .iter()
        .find(|meta| meta.is_primary)
        .or_else(|| metas.first())
        .map(|meta| meta.id)
}

#[cfg(not(target_os = "macos"))]
fn place_window_physical(
    window: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    let pos = tauri::PhysicalPosition::new(x, y);
    let size = tauri::PhysicalSize::new(width.max(1), height.max(1));
    let _ = window.set_position(pos);
    let _ = window.set_size(size);
    let _ = window.set_position(pos);
    let _ = window.set_size(size);
}

#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FloatingWindowRole {
    CaptureOverlay,
    FloatingHud,
    Pin,
}

#[cfg(target_os = "macos")]
fn macos_floating_window_config(
    role: FloatingWindowRole,
) -> (
    objc2_app_kit::NSWindowLevel,
    objc2_app_kit::NSWindowCollectionBehavior,
) {
    use objc2_app_kit::{
        NSFloatingWindowLevel, NSPopUpMenuWindowLevel, NSScreenSaverWindowLevel,
        NSWindowCollectionBehavior,
    };

    match role {
        FloatingWindowRole::CaptureOverlay => (
            NSScreenSaverWindowLevel,
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::Auxiliary,
        ),
        FloatingWindowRole::FloatingHud => (
            NSPopUpMenuWindowLevel,
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::Auxiliary,
        ),
        FloatingWindowRole::Pin => (
            NSFloatingWindowLevel,
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Auxiliary,
        ),
    }
}

#[cfg(target_os = "macos")]
fn run_on_macos_main_thread(
    app: &AppHandle,
    task: impl FnOnce(objc2::MainThreadMarker) + Send + 'static,
) {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        task(mtm);
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if app
        .run_on_main_thread(move || {
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                task(mtm);
            }
            let _ = tx.send(());
        })
        .is_ok()
    {
        let _ = rx.recv_timeout(Duration::from_millis(500));
    }
}

fn set_macos_activation_policy(app: &AppHandle, regular: bool) {
    #[cfg(target_os = "macos")]
    run_on_macos_main_thread(app, move |mtm| {
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

        let ns_app = NSApplication::sharedApplication(mtm);
        let target = if regular {
            NSApplicationActivationPolicy::Regular
        } else {
            NSApplicationActivationPolicy::Accessory
        };
        if ns_app.activationPolicy() != target {
            ns_app.setActivationPolicy(target);
        }
    });
    #[cfg(not(target_os = "macos"))]
    let _ = (app, regular);
}

#[cfg(target_os = "macos")]
fn present_macos_floating_window(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    role: FloatingWindowRole,
    focus: bool,
) {
    let win = window.clone();
    run_on_macos_main_thread(app, move |mtm| {
        use objc2_app_kit::{NSApplication, NSWindow};

        let Ok(ns_window_ptr) = win.ns_window() else {
            return;
        };
        let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
        let (level, behavior) = macos_floating_window_config(role);
        ns_window.setCollectionBehavior(behavior);
        ns_window.setLevel(level);
        ns_window.setHidesOnDeactivate(false);
        ns_window.setCanHide(false);

        if focus {
            let ns_app = NSApplication::sharedApplication(mtm);
            // macOS 14+ cooperative activate() does not take focus from another fullscreen app on a global shortcut.
            #[allow(deprecated)]
            ns_app.activateIgnoringOtherApps(true);
            ns_window.makeKeyAndOrderFront(None);
        }
        ns_window.orderFrontRegardless();
    });
}

fn deactivate_macos_app_if_background(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let app_clone = app.clone();
        run_on_macos_main_thread(app, move |mtm| {
            let main_visible = app_clone
                .get_webview_window("main")
                .and_then(|win| win.is_visible().ok())
                .unwrap_or(false);
            if !main_visible {
                objc2_app_kit::NSApplication::sharedApplication(mtm).deactivate();
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

fn focus_main_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let app_clone = app.clone();
        run_on_macos_main_thread(app, move |mtm| {
            use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWindow};

            let ns_app = NSApplication::sharedApplication(mtm);
            if ns_app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                ns_app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
            }
            if let Some(window) = app_clone.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
                if let Ok(ns_window_ptr) = window.ns_window() {
                    let ns_window = unsafe { &*(ns_window_ptr as *const NSWindow) };
                    ns_window.makeKeyAndOrderFront(None);
                }
            }
            // macOS 14+ cooperative activate() may not bring the editor forward after returning from Accessory policy.
            #[allow(deprecated)]
            ns_app.activateIgnoringOtherApps(true);
        });
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        #[cfg(target_os = "windows")]
        if let Ok(hwnd) = window.hwnd() {
            win_platform::focus_window(hwnd.0);
        }
    }
}

fn hide_to_background(app: &AppHandle) {
    close_all_overlay_windows(app);
    close_countdown_window(app);
    if let Some(window) = app.get_webview_window("main") {
        #[cfg(target_os = "macos")]
        if window.is_fullscreen().unwrap_or(false) {
            let _ = window.set_fullscreen(false);
        }
        let _ = window.hide();
    }
    set_macos_activation_policy(app, false);
}

fn quit_app(app: &AppHandle) {
    app.state::<AppLifecycleState>()
        .allow_exit
        .store(true, Ordering::SeqCst);
    app.exit(0);
}

#[cfg(target_os = "macos")]
fn has_visible_own_main_window() -> bool {
    let current_pid = std::process::id();
    let Ok(windows) = xcap::Window::all() else {
        return false;
    };
    windows.into_iter().any(|win| {
        win.pid().ok() == Some(current_pid)
            && !win.is_minimized().unwrap_or(false)
            && win.width().unwrap_or(0) >= 200
            && win.height().unwrap_or(0) >= 200
    })
}

fn hide_main_if_visible(app: &AppHandle) -> bool {
    let Some(main_win) = app.get_webview_window("main") else {
        return false;
    };
    let was_visible = main_win.is_visible().unwrap_or(false);
    if was_visible {
        #[cfg(target_os = "macos")]
        if main_win.is_fullscreen().unwrap_or(false) {
            let app_clone = app.clone();
            run_on_macos_main_thread(app, move |_| {
                if let Some(win) = app_clone.get_webview_window("main") {
                    let _ = win.set_fullscreen(false);
                }
            });
            let fs_deadline = std::time::Instant::now() + Duration::from_millis(1200);
            while std::time::Instant::now() < fs_deadline
                && main_win.is_fullscreen().unwrap_or(false)
            {
                thread::sleep(Duration::from_millis(30));
            }
            thread::sleep(Duration::from_millis(80));
        }

        #[cfg(target_os = "macos")]
        {
            let app_clone = app.clone();
            run_on_macos_main_thread(app, move |mtm| {
                if let Some(win) = app_clone.get_webview_window("main") {
                    let _ = win.hide();
                }
                let ns_app = objc2_app_kit::NSApplication::sharedApplication(mtm);
                if ns_app.activationPolicy() != objc2_app_kit::NSApplicationActivationPolicy::Accessory {
                    ns_app.setActivationPolicy(objc2_app_kit::NSApplicationActivationPolicy::Accessory);
                }
            });
            let deadline = std::time::Instant::now() + Duration::from_millis(240);
            while std::time::Instant::now() < deadline && has_visible_own_main_window() {
                thread::sleep(Duration::from_millis(15));
            }
            thread::sleep(Duration::from_millis(45));
        }

        #[cfg(not(target_os = "macos"))]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let app_clone = app.clone();
            if app
                .run_on_main_thread(move || {
                    if let Some(win) = app_clone.get_webview_window("main") {
                        #[cfg(target_os = "windows")]
                        let hwnd_opt = win.hwnd().ok().map(|h| h.0);
                        #[cfg(target_os = "windows")]
                        if let Some(hwnd) = hwnd_opt {
                            win_platform::set_transitions_disabled(hwnd, true);
                        }
                        let _ = win.hide();
                        #[cfg(target_os = "windows")]
                        if let Some(hwnd) = hwnd_opt {
                            win_platform::set_transitions_disabled(hwnd, false);
                        }
                    }
                    let _ = tx.send(());
                })
                .is_ok()
            {
                let _ = rx.recv_timeout(Duration::from_millis(200));
            } else {
                let _ = main_win.hide();
            }
            thread::sleep(Duration::from_millis(180));
        }
    }
    was_visible
}

fn close_all_overlay_windows(app: &AppHandle) -> bool {
    let mut closed = false;
    for (label, window) in app.webview_windows() {
        if label.starts_with("overlay-") {
            let _ = window.close();
            closed = true;
        }
    }
    closed
}

fn close_countdown_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("countdown") {
        let _ = window.close();
    }
}

fn close_recording_windows(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("record-border") {
        let _ = window.close();
    }
}

#[cfg(any(target_os = "macos", test))]
fn compute_bottom_right_position(
    area_x: f64,
    area_y: f64,
    area_w: f64,
    area_h: f64,
    win_w: f64,
    win_h: f64,
    margin: f64,
) -> (f64, f64) {
    let x = (area_x + area_w - win_w - margin).max(area_x);
    let y = (area_y + area_h - win_h - margin).max(area_y + margin);
    (x.round(), y.round())
}

#[cfg(any(not(target_os = "macos"), test))]
fn compute_bottom_right_physical_position(
    area_x: i32,
    area_y: i32,
    area_w: u32,
    area_h: u32,
    win_w_logical: f64,
    win_h_logical: f64,
    scale: f64,
    margin_logical: f64,
) -> (i32, i32, u32, u32) {
    let effective_scale = scale.max(1.0);
    let phys_w = (win_w_logical * effective_scale).round().max(1.0) as u32;
    let phys_h = (win_h_logical * effective_scale).round().max(1.0) as u32;
    let margin_px = (margin_logical * effective_scale).round() as i32;
    let x = (area_x + area_w as i32 - phys_w as i32 - margin_px).max(area_x);
    let y = (area_y + area_h as i32 - phys_h as i32 - margin_px).max(area_y + margin_px);
    (x, y, phys_w, phys_h)
}

#[cfg(target_os = "macos")]
fn resolve_bottom_right_position(
    app: &AppHandle,
    anchor_logical: Option<(f64, f64)>,
    win_w: f64,
    win_h: f64,
) -> (f64, f64) {
    const MARGIN: f64 = 20.0;
    let monitors = app.available_monitors().unwrap_or_default();

    let chosen = anchor_logical
        .and_then(|(ax, ay)| {
            monitors.iter().find(|monitor| {
                let scale = monitor.scale_factor().max(1.0);
                let pos = monitor.position();
                let size = monitor.size();
                let min_x = f64::from(pos.x) / scale;
                let min_y = f64::from(pos.y) / scale;
                let max_x = min_x + f64::from(size.width) / scale;
                let max_y = min_y + f64::from(size.height) / scale;
                ax >= min_x && ax < max_x && ay >= min_y && ay < max_y
            })
        })
        .or_else(|| {
            let cursor = app.cursor_position().ok()?;
            monitors.iter().find(|monitor| {
                let pos = monitor.position();
                let size = monitor.size();
                let min_x = f64::from(pos.x);
                let min_y = f64::from(pos.y);
                let max_x = min_x + f64::from(size.width);
                let max_y = min_y + f64::from(size.height);
                cursor.x >= min_x && cursor.x < max_x && cursor.y >= min_y && cursor.y < max_y
            })
        })
        .cloned()
        .or_else(|| app.primary_monitor().ok().flatten())
        .or_else(|| monitors.into_iter().next());

    if let Some(monitor) = chosen {
        let scale = monitor.scale_factor().max(1.0);
        let work = monitor.work_area();
        return compute_bottom_right_position(
            f64::from(work.position.x) / scale,
            f64::from(work.position.y) / scale,
            f64::from(work.size.width) / scale,
            f64::from(work.size.height) / scale,
            win_w,
            win_h,
            MARGIN,
        );
    }

    (24.0, 48.0)
}

#[cfg(not(target_os = "macos"))]
fn resolve_bottom_right_physical_position(
    app: &AppHandle,
    win_w_logical: f64,
    win_h_logical: f64,
) -> (i32, i32, u32, u32) {
    const MARGIN: f64 = 20.0;
    let monitors = app.available_monitors().unwrap_or_default();

    let chosen = app
        .cursor_position()
        .ok()
        .and_then(|cursor| {
            monitors.iter().find(|monitor| {
                let pos = monitor.position();
                let size = monitor.size();
                let min_x = f64::from(pos.x);
                let min_y = f64::from(pos.y);
                let max_x = min_x + f64::from(size.width);
                let max_y = min_y + f64::from(size.height);
                cursor.x >= min_x && cursor.x < max_x && cursor.y >= min_y && cursor.y < max_y
            })
        })
        .cloned()
        .or_else(|| app.primary_monitor().ok().flatten())
        .or_else(|| monitors.into_iter().next());

    if let Some(monitor) = chosen {
        let scale = monitor.scale_factor().max(1.0);
        let work = monitor.work_area();
        return compute_bottom_right_physical_position(
            work.position.x,
            work.position.y,
            work.size.width,
            work.size.height,
            win_w_logical,
            win_h_logical,
            scale,
            MARGIN,
        );
    }

    (24, 48, win_w_logical.round() as u32, win_h_logical.round() as u32)
}

fn open_recording_ui(app: &AppHandle, border: Option<RecordingBorderRect>) {
    close_recording_windows(app);

    if let Some(rect) = border {
        let pad = 2.0;
        let mut border_builder =
            WebviewWindowBuilder::new(app, "record-border", WebviewUrl::App("index.html".into()))
                .title("Godseon Snap Recording Border")
                .decorations(false)
                .resizable(false)
                .shadow(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .focused(false)
                .visible(false);
        #[cfg(target_os = "macos")]
        {
            border_builder = border_builder
                .position(rect.logical_x - pad, rect.logical_y - pad)
                .inner_size(rect.logical_width + pad * 2.0, rect.logical_height + pad * 2.0);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = pad;
            border_builder = border_builder.inner_size(
                rect.logical_width.max(1.0),
                rect.logical_height.max(1.0),
            );
        }
        if let Ok(win) = border_builder.build() {
            let _ = win.set_ignore_cursor_events(true);
            #[cfg(target_os = "macos")]
            present_macos_floating_window(app, &win, FloatingWindowRole::FloatingHud, false);
            #[cfg(not(target_os = "macos"))]
            {
                let pad_px: i32 = 2;
                place_window_physical(
                    &win,
                    rect.physical_x - pad_px,
                    rect.physical_y - pad_px,
                    rect.physical_width.saturating_add((pad_px as u32) * 2),
                    rect.physical_height.saturating_add((pad_px as u32) * 2),
                );
                let _ = win.show();
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::promote_topmost(hwnd.0, false);
                }
            }
        }
    }

    enter_recording_tray_mode(app);
}

fn open_recording_toast(app: &AppHandle, payload: &RecordingFinishedPayload) {
    if let Some(existing) = app.get_webview_window("record-toast") {
        let _ = existing.close();
    }
    let toast_w = 440.0;
    let toast_h = 132.0;
    let builder =
        WebviewWindowBuilder::new(app, "record-toast", WebviewUrl::App("index.html".into()))
            .title("Godseon Snap Recording Saved")
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .inner_size(toast_w, toast_h)
            .visible(false);
    #[cfg(target_os = "macos")]
    let builder = {
        let (toast_x, toast_y) = resolve_bottom_right_position(app, None, toast_w, toast_h);
        builder.position(toast_x, toast_y)
    };
    if let Ok(win) = builder.build() {
        #[cfg(target_os = "macos")]
        present_macos_floating_window(app, &win, FloatingWindowRole::FloatingHud, false);
        #[cfg(not(target_os = "macos"))]
        {
            let (tx, ty, tw, th) = resolve_bottom_right_physical_position(app, toast_w, toast_h);
            place_window_physical(&win, tx, ty, tw, th);
            let _ = win.show();
            #[cfg(target_os = "windows")]
            if let Ok(hwnd) = win.hwnd() {
                win_platform::promote_topmost(hwnd.0, false);
            }
        }
    }
    let _ = app.emit("recording-finished", payload.clone());
}

fn resolve_save_base_dir(app: &AppHandle, configured: Option<&str>) -> Result<PathBuf, String> {
    match configured.filter(|dir| !dir.trim().is_empty()) {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => app
            .path()
            .picture_dir()
            .or_else(|_| app.path().desktop_dir())
            .map_err(|err| format!("Failed to resolve default save folder: {err}"))
            .map(|dir| dir.join("GodseonSnap")),
    }
}

fn ensure_macos_screen_capture_permission(app: &AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if !has_screen_capture_permission() {
            let _ = capture::request_screen_capture_permission(true);
            let _ = app.emit("screen-capture-permission-missing", ());
            focus_main_window(app);
            if current_language_is_korean(app) {
                return Err(
                    "macOS 화면 기록 권한이 없거나 앱 업데이트 후 권한이 풀렸어요. 시스템 설정 → 화면 및 시스템 오디오 녹음에서 Godseon Snap을 허용한 뒤(이미 켜져 있다면 '-'로 제거 후 다시 추가), '앱 재시작'을 눌러 주세요."
                        .to_string(),
                );
            }
            return Err(
                "macOS Screen Recording permission is missing or was reset after an app update. Allow Godseon Snap in System Settings → Screen & System Audio Recording (if already enabled, remove it with '-' and add it again), then click Restart App."
                    .to_string(),
            );
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok(())
}

fn start_recording_impl(
    app: &AppHandle,
    target: RecordingTarget,
    override_request: Option<RecordingStartRequest>,
) -> Result<RecordingStatusSnapshot, String> {
    ensure_macos_screen_capture_permission(app)?;
    let closed_overlay = close_all_overlay_windows(app);
    close_countdown_window(app);
    let was_visible = hide_main_if_visible(app);
    if closed_overlay && !was_visible {
        thread::sleep(Duration::from_millis(120));
    }
    set_macos_activation_policy(app, false);

    let settings_state = app.state::<AppSettingsState>();
    let current = settings_state.get();
    let request = override_request.unwrap_or_else(|| {
        let fps = if current.recording_format == RecordingFormat::Gif {
            current.recording_gif_fps
        } else {
            current.recording_fps
        };
        RecordingStartRequest {
            target,
            format: current.recording_format,
            fps,
            audio_mode: current.recording_audio_mode,
            mic_device: current.recording_mic_device.clone(),
            show_cursor: current.recording_show_cursor,
        }
    });

    let output_dir = resolve_save_base_dir(app, current.default_save_dir.as_deref())?;
    let save_seq = if current.filename_template.contains("{seq}") {
        settings_state.next_save_sequence()?
    } else {
        current.save_sequence.max(1)
    };
    let cache_dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("godseon-snap"));
    let cursor_physical = app.cursor_position().ok().map(|pos| (pos.x, pos.y));

    let ctx = RecordingStartContext {
        ffmpeg_custom_path: current.ffmpeg_path.clone(),
        output_dir,
        filename_template: current.filename_template.clone(),
        save_seq,
        cache_dir,
        cursor_physical,
    };

    let app_for_cursor = app.clone();
    let app_for_tick = app.clone();
    let rec_state = app.state::<RecordingState>();
    let (snapshot, border) = rec_state.start(
        request,
        ctx,
        move || app_for_cursor.cursor_position().ok().map(|pos| (pos.x, pos.y)),
        move |tick_snapshot| {
            let _ = app_for_tick.emit("recording-tick", tick_snapshot);
        },
    )?;

    open_recording_ui(app, border);
    let _ = app.emit("recording-tick", snapshot.clone());
    Ok(snapshot)
}

fn finish_recording_impl(app: &AppHandle) -> Result<Option<RecordingFinishedPayload>, String> {
    close_recording_windows(app);
    exit_recording_tray_mode(app);
    let rec_state = app.state::<RecordingState>();
    let finished = rec_state.finish()?;
    let _ = app.emit("recording-tick", rec_state.snapshot());
    if let Some(ref payload) = finished {
        open_recording_toast(app, payload);
    }
    Ok(finished)
}

fn emit_capture_error(app: &AppHandle, message: &str) {
    focus_main_window(app);
    let _ = app.emit("capture-error", message.to_string());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PostCaptureActions {
    copy_to_clipboard: bool,
    save_to_file: bool,
    open_editor: bool,
}

fn resolve_post_capture_actions(
    apply_post_capture_actions: bool,
    settings: &Settings,
) -> PostCaptureActions {
    if apply_post_capture_actions {
        PostCaptureActions {
            copy_to_clipboard: settings.copy_after_capture,
            save_to_file: settings.save_after_capture,
            open_editor: settings.open_editor_after_capture,
        }
    } else {
        PostCaptureActions {
            copy_to_clipboard: false,
            save_to_file: false,
            open_editor: true,
        }
    }
}

fn save_capture_to_dir(
    capture_state: &CaptureState,
    base_dir: &std::path::Path,
    settings: &Settings,
    source_name: &str,
    seq: u64,
) -> Result<String, String> {
    let target = resolve_quick_save_path(
        base_dir,
        &settings.filename_template,
        settings.default_save_format,
        source_name,
        seq,
    );
    match settings.default_save_format {
        ImageFormatSetting::Png => {
            let png_bytes = capture_state.latest_png_bytes()?;
            save_png_bytes_to_path(
                &png_bytes,
                &target,
                settings.default_save_format,
                settings.jpeg_quality,
            )?;
        }
        ImageFormatSetting::Jpeg | ImageFormatSetting::Webp => {
            let image = capture_state.latest_rgba_image()?;
            save_rgba_image_to_path(
                &image,
                &target,
                settings.default_save_format,
                settings.jpeg_quality,
            )?;
        }
    }
    let saved_path = target.display().to_string();
    capture_state.set_latest_saved_path(saved_path.clone());
    Ok(saved_path)
}

fn save_latest_capture_to_default_dir(
    app: &AppHandle,
    source_name: &str,
) -> Result<String, String> {
    let settings_state = app.state::<AppSettingsState>();
    let current = settings_state.get();
    let base_dir = resolve_save_base_dir(app, current.default_save_dir.as_deref())?;
    let seq = if current.filename_template.contains("{seq}") {
        settings_state.next_save_sequence()?
    } else {
        current.save_sequence.max(1)
    };
    save_capture_to_dir(
        app.state::<CaptureState>().inner(),
        &base_dir,
        &current,
        source_name,
        seq,
    )
}

fn finish_capture(
    app: &AppHandle,
    mut meta: CaptureMetadata,
    apply_post_capture_actions: bool,
) -> CaptureMetadata {
    let current = app.state::<AppSettingsState>().get();
    let actions = resolve_post_capture_actions(apply_post_capture_actions, &current);

    close_all_overlay_windows(app);

    let mut errors: Vec<String> = Vec::new();

    if actions.copy_to_clipboard
        && let Err(err) = app.state::<CaptureState>().copy_latest_to_clipboard()
    {
        errors.push(err);
    }

    if actions.save_to_file {
        match save_latest_capture_to_default_dir(app, &meta.source_name) {
            Ok(saved_path) => {
                meta.saved_path = Some(saved_path);
            }
            Err(err) => {
                errors.push(err);
            }
        }
    }

    if actions.open_editor || !errors.is_empty() {
        focus_main_window(app);
    } else {
        deactivate_macos_app_if_background(app);
    }

    let _ = app.emit("capture-ready", meta.clone());
    if !errors.is_empty() {
        emit_capture_error(app, &errors.join("\n"));
    }
    meta
}

fn begin_overlay_capture_impl(app: &AppHandle, mode: OverlayMode) -> Result<(), String> {
    ensure_macos_screen_capture_permission(app)?;
    close_all_overlay_windows(app);
    close_countdown_window(app);

    let capture_state = app.state::<CaptureState>();
    let was_visible = hide_main_if_visible(app);
    set_macos_activation_policy(app, false);
    if was_visible {
        let _ = app.emit("capture-cleared", ());
    }
    *capture_state
        .restore_main_after_overlay
        .lock()
        .expect("restore_main lock poisoned") = false;

    let session_id = capture_state.next_id();
    let (session, metas) = match capture_frozen_session(session_id, mode) {
        Ok(result) => result,
        Err(err) => {
            if was_visible {
                focus_main_window(app);
            }
            return Err(err);
        }
    };

    *capture_state
        .session
        .lock()
        .expect("capture session lock poisoned") = Some(session);

    let cursor_physical = app.cursor_position().ok().map(|pos| (pos.x, pos.y));
    let focused_monitor_id = pick_focused_monitor_id(&metas, cursor_physical);
    let mut created_overlays = Vec::with_capacity(metas.len());

    for meta in &metas {
        let label = format!("overlay-{}", meta.id);
        let is_focused = focused_monitor_id.map_or(meta.is_primary, |id| id == meta.id);
        let mut builder =
            WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
                .title("Godseon Snap Capture")
                .decorations(false)
                .resizable(false)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .visible(false)
                .focused(is_focused);
        #[cfg(target_os = "macos")]
        {
            builder = builder
                .position(meta.logical_x, meta.logical_y)
                .inner_size(meta.logical_width, meta.logical_height);
        }
        #[cfg(not(target_os = "macos"))]
        {
            builder = builder.inner_size(meta.logical_width.max(1.0), meta.logical_height.max(1.0));
        }

        match builder.build() {
            Ok(win) => {
                #[cfg(not(target_os = "macos"))]
                place_window_physical(
                    &win,
                    meta.physical_x,
                    meta.physical_y,
                    meta.pixel_width,
                    meta.pixel_height,
                );
                created_overlays.push((win, is_focused));
            }
            Err(err) => {
                close_all_overlay_windows(app);
                *capture_state
                    .session
                    .lock()
                    .expect("capture session lock poisoned") = None;
                if was_visible {
                    focus_main_window(app);
                }
                return Err(format!("Failed to open capture overlay window: {err}"));
            }
        }
    }

    for (win, is_focused) in &created_overlays {
        if !*is_focused {
            #[cfg(target_os = "macos")]
            present_macos_floating_window(app, win, FloatingWindowRole::CaptureOverlay, false);
            #[cfg(not(target_os = "macos"))]
            {
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::disable_rounded_corners(hwnd.0);
                }
                let _ = win.show();
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::promote_topmost(hwnd.0, false);
                }
            }
        }
    }
    for (win, is_focused) in &created_overlays {
        if *is_focused {
            #[cfg(target_os = "macos")]
            present_macos_floating_window(app, win, FloatingWindowRole::CaptureOverlay, true);
            #[cfg(not(target_os = "macos"))]
            {
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::disable_rounded_corners(hwnd.0);
                }
                let _ = win.show();
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::promote_topmost(hwnd.0, true);
                }
                let _ = win.set_focus();
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::focus_window(hwnd.0);
                }
            }
        }
    }

    Ok(())
}

fn capture_fullscreen_impl(
    app: &AppHandle,
    scope: FullscreenScope,
) -> Result<CaptureMetadata, String> {
    ensure_macos_screen_capture_permission(app)?;
    let closed_overlay = close_all_overlay_windows(app);
    let was_visible = hide_main_if_visible(app);
    if closed_overlay && !was_visible {
        thread::sleep(Duration::from_millis(120));
    }
    let cursor = app.cursor_position().ok().map(|pos| (pos.x, pos.y));
    let result = capture_fullscreen_image(scope, cursor);
    let (image, source_name) = match result {
        Ok(pair) => pair,
        Err(err) => {
            if was_visible {
                focus_main_window(app);
            }
            return Err(err);
        }
    };

    let mode_label = match scope {
        FullscreenScope::CurrentMonitor => "fullscreen_monitor",
        FullscreenScope::AllMonitors => "fullscreen_all",
    };
    let state = app.state::<CaptureState>();
    let meta = state.store_capture(image, mode_label, &source_name)?;
    let meta = finish_capture(app, meta, true);
    Ok(meta)
}

fn recapture_last_region_impl(app: &AppHandle) -> Result<CaptureMetadata, String> {
    ensure_macos_screen_capture_permission(app)?;
    let region = app
        .state::<AppSettingsState>()
        .get()
        .last_region
        .ok_or_else(|| "No previous capture region saved yet".to_string())?;

    let was_visible = hide_main_if_visible(app);
    let (image, source_name) = match recapture_saved_region(&region) {
        Ok(pair) => pair,
        Err(err) => {
            if was_visible {
                focus_main_window(app);
            }
            return Err(err);
        }
    };

    let state = app.state::<CaptureState>();
    let meta = state.store_capture(image, "last_region", &source_name)?;
    let meta = finish_capture(app, meta, true);
    Ok(meta)
}

fn load_clipboard_image_impl(app: &AppHandle) -> Result<CaptureMetadata, String> {
    let image = read_image_from_clipboard().map_err(|err| {
        if err == "Clipboard does not contain an image" && current_language_is_korean(app) {
            "클립보드에 이미지가 없어요. 스크린샷이나 이미지를 먼저 복사해 주세요.".to_string()
        } else {
            err
        }
    })?;
    let state = app.state::<CaptureState>();
    let meta = state.store_capture(image, "clipboard", "Clipboard")?;
    let meta = finish_capture(app, meta, false);
    Ok(meta)
}

fn start_delayed_capture_impl(
    app: &AppHandle,
    seconds: u32,
    target: DelayedTarget,
) -> Result<(), String> {
    ensure_macos_screen_capture_permission(app)?;
    let total = normalize_delay_seconds(seconds);
    close_all_overlay_windows(app);
    close_countdown_window(app);

    let capture_state = app.state::<CaptureState>();
    let generation = capture_state
        .countdown_generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;

    let initial_countdown = CountdownState {
        remaining: total,
        total,
        target,
    };
    *capture_state
        .countdown
        .lock()
        .expect("countdown lock poisoned") = Some(initial_countdown.clone());

    let _ = hide_main_if_visible(app);
    set_macos_activation_policy(app, false);

    let hud_w = 252.0;
    let hud_h = 92.0;
    let hud_builder =
        WebviewWindowBuilder::new(app, "countdown", WebviewUrl::App("index.html".into()))
            .title("Godseon Snap Countdown")
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .inner_size(hud_w, hud_h)
            .visible(false);
    #[cfg(target_os = "macos")]
    let hud_builder = {
        let (hud_x, hud_y) = resolve_bottom_right_position(app, None, hud_w, hud_h);
        hud_builder.position(hud_x, hud_y)
    };
    match hud_builder.build() {
        Ok(win) => {
            #[cfg(target_os = "macos")]
            present_macos_floating_window(app, &win, FloatingWindowRole::FloatingHud, false);
            #[cfg(not(target_os = "macos"))]
            {
                let (hx, hy, hw, hh) = resolve_bottom_right_physical_position(app, hud_w, hud_h);
                place_window_physical(&win, hx, hy, hw, hh);
                let _ = win.show();
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::promote_topmost(hwnd.0, false);
                }
            }
        }
        Err(err) => {
            *capture_state
                .countdown
                .lock()
                .expect("countdown lock poisoned") = None;
            focus_main_window(app);
            return Err(format!("Failed to open countdown HUD window: {err}"));
        }
    }

    let app_handle = app.clone();
    thread::spawn(move || {
        for remaining in (1..=total).rev() {
            let current = app_handle
                .state::<CaptureState>()
                .countdown_generation
                .load(Ordering::SeqCst);
            if current != generation {
                return;
            }
            let next_state = CountdownState {
                remaining,
                total,
                target,
            };
            *app_handle
                .state::<CaptureState>()
                .countdown
                .lock()
                .expect("countdown lock poisoned") = Some(next_state.clone());
            let _ = app_handle.emit("capture-countdown", next_state);
            thread::sleep(Duration::from_secs(1));
        }

        let current = app_handle
            .state::<CaptureState>()
            .countdown_generation
            .load(Ordering::SeqCst);
        if current != generation {
            return;
        }

        *app_handle
            .state::<CaptureState>()
            .countdown
            .lock()
            .expect("countdown lock poisoned") = None;
        close_countdown_window(&app_handle);
        thread::sleep(Duration::from_millis(160));

        let result = match target {
            DelayedTarget::Region => begin_overlay_capture_impl(&app_handle, OverlayMode::Region),
            DelayedTarget::Window => begin_overlay_capture_impl(&app_handle, OverlayMode::Window),
            DelayedTarget::CurrentMonitor => {
                capture_fullscreen_impl(&app_handle, FullscreenScope::CurrentMonitor).map(|_| ())
            }
            DelayedTarget::AllMonitors => {
                capture_fullscreen_impl(&app_handle, FullscreenScope::AllMonitors).map(|_| ())
            }
        };
        if let Err(err) = result {
            emit_capture_error(&app_handle, &err);
        }
    });

    Ok(())
}

fn dispatch_shortcut_action(app: &AppHandle, action: ShortcutAction) {
    let app_handle = app.clone();
    thread::spawn(move || {
        let result = match action {
            ShortcutAction::Region => begin_overlay_capture_impl(&app_handle, OverlayMode::Region),
            ShortcutAction::Window => begin_overlay_capture_impl(&app_handle, OverlayMode::Window),
            ShortcutAction::Fullscreen => {
                capture_fullscreen_impl(&app_handle, FullscreenScope::CurrentMonitor).map(|_| ())
            }
            ShortcutAction::Delayed => {
                let seconds = app_handle.state::<AppSettingsState>().get().delay_seconds;
                start_delayed_capture_impl(&app_handle, seconds, DelayedTarget::Region)
            }
            ShortcutAction::LastRegion => recapture_last_region_impl(&app_handle).map(|_| ()),
            ShortcutAction::RecordRegion => {
                let rec_state = app_handle.state::<RecordingState>();
                if rec_state.is_active() {
                    toggle_recording_pause_impl(&app_handle)
                } else {
                    begin_overlay_capture_impl(&app_handle, OverlayMode::RecordRegion)
                }
            }
            ShortcutAction::RecordFullscreen => {
                let rec_state = app_handle.state::<RecordingState>();
                if rec_state.is_active() {
                    toggle_recording_pause_impl(&app_handle)
                } else {
                    start_recording_impl(
                        &app_handle,
                        RecordingTarget::Fullscreen { monitor_id: None },
                        None,
                    )
                    .map(|_| ())
                }
            }
            ShortcutAction::RecordWindow => {
                let rec_state = app_handle.state::<RecordingState>();
                if rec_state.is_active() {
                    toggle_recording_pause_impl(&app_handle)
                } else {
                    begin_overlay_capture_impl(&app_handle, OverlayMode::RecordWindow)
                }
            }
            ShortcutAction::RecordStop => finish_recording_impl(&app_handle).map(|_| ()),
        };
        if let Err(err) = result {
            emit_capture_error(&app_handle, &err);
        }
    });
}

fn initial_pin_size(width: u32, height: u32) -> (f64, f64) {
    let w = f64::from(width.max(1));
    let h = f64::from(height.max(1));
    let scale = (720.0 / w).min(540.0 / h).min(1.0);
    let target_w = (w * scale).max(160.0);
    let target_h = (h * scale).max(100.0);
    (target_w.round(), target_h.round())
}

fn is_korean_effective(pref: LanguagePreference, locale: &str) -> bool {
    match pref {
        LanguagePreference::Ko => true,
        LanguagePreference::En => false,
        LanguagePreference::Auto => locale.to_ascii_lowercase().starts_with("ko"),
    }
}

fn dispatch_deep_link_url(app: &AppHandle, raw_url: &str) {
    let default_delay = app.state::<AppSettingsState>().get().delay_seconds;
    let action = match parse_deep_link(raw_url, default_delay) {
        Ok(action) => action,
        Err(err) => {
            emit_capture_error(app, &err);
            return;
        }
    };

    match action {
        DeepLinkAction::Open => {
            focus_main_window(app);
            return;
        }
        DeepLinkAction::OpenSettings => {
            app.state::<AppLifecycleState>()
                .pending_open_settings
                .store(true, Ordering::SeqCst);
            focus_main_window(app);
            let _ = app.emit("open-settings", ());
            return;
        }
        _ => {}
    }

    let app_handle = app.clone();
    thread::spawn(move || {
        let result = match action {
            DeepLinkAction::CaptureRegion => {
                begin_overlay_capture_impl(&app_handle, OverlayMode::Region)
            }
            DeepLinkAction::CaptureWindow => {
                begin_overlay_capture_impl(&app_handle, OverlayMode::Window)
            }
            DeepLinkAction::CaptureFullscreen(scope) => {
                capture_fullscreen_impl(&app_handle, scope).map(|_| ())
            }
            DeepLinkAction::RecaptureLastRegion => {
                recapture_last_region_impl(&app_handle).map(|_| ())
            }
            DeepLinkAction::DelayedCapture { seconds, target } => {
                start_delayed_capture_impl(&app_handle, seconds, target)
            }
            DeepLinkAction::LoadClipboard => load_clipboard_image_impl(&app_handle).map(|_| ()),
            DeepLinkAction::RecordRegion => {
                begin_overlay_capture_impl(&app_handle, OverlayMode::RecordRegion)
            }
            DeepLinkAction::RecordFullscreen => start_recording_impl(
                &app_handle,
                RecordingTarget::Fullscreen { monitor_id: None },
                None,
            )
            .map(|_| ()),
            DeepLinkAction::RecordWindow => {
                begin_overlay_capture_impl(&app_handle, OverlayMode::RecordWindow)
            }
            DeepLinkAction::RecordTogglePause => toggle_recording_pause_impl(&app_handle),
            DeepLinkAction::RecordStop => finish_recording_impl(&app_handle).map(|_| ()),
            DeepLinkAction::Open | DeepLinkAction::OpenSettings => Ok(()),
        };
        if let Err(err) = result {
            emit_capture_error(&app_handle, &err);
        }
    });
}

#[cfg(target_os = "windows")]
fn is_packaged_windows_app() -> bool {
    win_platform::is_packaged_windows_app()
}

#[cfg(not(target_os = "windows"))]
fn is_packaged_windows_app() -> bool {
    false
}

#[cfg(target_os = "windows")]
fn was_launched_by_startup_task() -> bool {
    win_platform::was_launched_by_startup_task()
}

#[cfg(not(target_os = "windows"))]
fn was_launched_by_startup_task() -> bool {
    false
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let package = app.package_info();
    AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        os: std::env::consts::OS.to_string(),
        display_server: detect_display_server().to_string(),
        screen_capture_permission: has_screen_capture_permission(),
        system_locale: sys_locale::get_locale().unwrap_or_else(|| "en".to_string()),
        managed_by_store: is_packaged_windows_app(),
    }
}

#[tauri::command]
fn check_screen_capture_permission() -> bool {
    has_screen_capture_permission()
}

#[tauri::command]
fn request_screen_capture_permission(open_settings: Option<bool>) -> bool {
    capture::request_screen_capture_permission(open_settings.unwrap_or(true))
}

#[tauri::command]
fn take_pending_open_settings(state: tauri::State<'_, AppLifecycleState>) -> bool {
    state.pending_open_settings.swap(false, Ordering::SeqCst)
}

#[tauri::command]
fn relaunch_app(app: AppHandle) {
    app.state::<AppLifecycleState>()
        .allow_exit
        .store(true, Ordering::SeqCst);
    app.restart();
}

#[tauri::command]
fn get_settings(state: tauri::State<'_, AppSettingsState>) -> Settings {
    state.get()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    settings_state: tauri::State<'_, AppSettingsState>,
    shortcut_registry: tauri::State<'_, ShortcutRegistry>,
    settings: Settings,
) -> Result<SettingsUpdateResult, String> {
    let saved = settings_state.update(settings)?;
    let shortcut_status = shortcut_registry.apply(&app, &saved.shortcuts, detect_display_server());
    let locale = sys_locale::get_locale().unwrap_or_else(|| "en".to_string());
    let ko = is_korean_effective(saved.language, &locale);
    let _ = refresh_tray_menu(&app, ko);
    #[cfg(target_os = "macos")]
    let _ = refresh_macos_app_menu(&app, ko);
    let _ = app.emit("language-changed", saved.language);
    Ok(SettingsUpdateResult {
        settings: saved,
        shortcut_status,
    })
}

#[tauri::command]
fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    if win_platform::is_packaged_windows_app() {
        return win_platform::get_msix_autostart_enabled();
    }
    app.autolaunch()
        .is_enabled()
        .map_err(|err| format!("Failed to read autostart state: {err}"))
}

#[tauri::command]
fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    if win_platform::is_packaged_windows_app() {
        return win_platform::set_msix_autostart_enabled(enabled);
    }
    let manager = app.autolaunch();
    if enabled {
        manager
            .enable()
            .map_err(|err| format!("Failed to enable autostart: {err}"))?;
    } else {
        manager
            .disable()
            .map_err(|err| format!("Failed to disable autostart: {err}"))?;
    }
    manager
        .is_enabled()
        .map_err(|err| format!("Failed to verify autostart state: {err}"))
}

#[tauri::command]
fn get_shortcut_status(shortcut_registry: tauri::State<'_, ShortcutRegistry>) -> ShortcutStatus {
    shortcut_registry.status()
}

#[tauri::command]
async fn start_overlay_capture(app: AppHandle, mode: OverlayMode) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || begin_overlay_capture_impl(&app, mode))
        .await
        .map_err(|err| format!("Overlay capture task failed: {err}"))?
}

#[tauri::command]
fn get_overlay_bootstrap(
    capture_state: tauri::State<'_, CaptureState>,
    settings_state: tauri::State<'_, AppSettingsState>,
    monitor_id: u32,
) -> Result<OverlayBootstrap, String> {
    let guard = capture_state
        .session
        .lock()
        .expect("capture session lock poisoned");
    let session = guard
        .as_ref()
        .ok_or_else(|| "No active capture overlay session".to_string())?;
    let monitor = session
        .monitors
        .get(&monitor_id)
        .ok_or_else(|| format!("Monitor {monitor_id} not found in capture session"))?;
    let include_window_shadow = settings_state.get().include_window_shadow;

    Ok(OverlayBootstrap {
        session_id: session.id,
        mode: session.mode,
        monitor: monitor.meta.clone(),
        windows: monitor.windows.clone(),
        include_window_shadow,
    })
}

#[tauri::command]
fn get_overlay_image(
    capture_state: tauri::State<'_, CaptureState>,
    monitor_id: u32,
) -> Result<Response, String> {
    let guard = capture_state
        .session
        .lock()
        .expect("capture session lock poisoned");
    let session = guard
        .as_ref()
        .ok_or_else(|| "No active capture overlay session".to_string())?;
    let monitor = session
        .monitors
        .get(&monitor_id)
        .ok_or_else(|| format!("Monitor {monitor_id} not found in capture session"))?;
    Ok(Response::new(monitor.png_bytes.clone()))
}

#[tauri::command]
async fn commit_region_capture(app: AppHandle, region: SavedRegion) -> Result<CaptureMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let capture_state = app.state::<CaptureState>();
        let (cropped, monitor_name) = {
            let mut guard = capture_state
                .session
                .lock()
                .expect("capture session lock poisoned");
            let session = guard
                .take()
                .ok_or_else(|| "No active capture overlay session".to_string())?;
            let monitor = session
                .monitors
                .get(&region.monitor_id)
                .ok_or_else(|| format!("Monitor {} not found in capture session", region.monitor_id))?;
            let img = crop_rgba_clamped(
                &monitor.image,
                region.pixel_x,
                region.pixel_y,
                region.pixel_width,
                region.pixel_height,
            )?;
            (img, monitor.meta.name.clone())
        };

        let saved_region = SavedRegion {
            monitor_id: region.monitor_id,
            pixel_x: region.pixel_x,
            pixel_y: region.pixel_y,
            pixel_width: cropped.width(),
            pixel_height: cropped.height(),
        };
        let _ = app.state::<AppSettingsState>().save_last_region(saved_region);

        let meta = capture_state.store_capture(cropped, "region", &monitor_name)?;
        let meta = finish_capture(&app, meta, true);
        Ok(meta)
    })
    .await
    .map_err(|err| format!("Region capture commit task failed: {err}"))?
}

#[tauri::command]
async fn commit_window_capture(
    app: AppHandle,
    monitor_id: u32,
    window_id: u32,
    include_shadow: bool,
) -> Result<CaptureMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let capture_state = app.state::<CaptureState>();
        let (image, source_name) = {
            let mut guard = capture_state
                .session
                .lock()
                .expect("capture session lock poisoned");
            let session = guard
                .take()
                .ok_or_else(|| "No active capture overlay session".to_string())?;
            let monitor = session
                .monitors
                .get(&monitor_id)
                .ok_or_else(|| format!("Monitor {monitor_id} not found in capture session"))?;
            capture_window_by_id(monitor, window_id, include_shadow)?
        };

        let meta = capture_state.store_capture(image, "window", &source_name)?;
        let meta = finish_capture(&app, meta, true);
        Ok(meta)
    })
    .await
    .map_err(|err| format!("Window capture commit task failed: {err}"))?
}

#[tauri::command]
fn cancel_overlay_capture(app: AppHandle, capture_state: tauri::State<'_, CaptureState>) {
    *capture_state
        .session
        .lock()
        .expect("capture session lock poisoned") = None;
    close_all_overlay_windows(&app);
    let should_restore = {
        let mut flag = capture_state
            .restore_main_after_overlay
            .lock()
            .expect("restore_main lock poisoned");
        let prev = *flag;
        *flag = false;
        prev
    };
    if should_restore {
        focus_main_window(&app);
    } else {
        deactivate_macos_app_if_background(&app);
    }
}

#[tauri::command]
async fn capture_fullscreen(
    app: AppHandle,
    scope: FullscreenScope,
) -> Result<CaptureMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || capture_fullscreen_impl(&app, scope))
        .await
        .map_err(|err| format!("Fullscreen capture task failed: {err}"))?
}

#[tauri::command]
async fn start_delayed_capture(
    app: AppHandle,
    seconds: u32,
    target: DelayedTarget,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || start_delayed_capture_impl(&app, seconds, target))
        .await
        .map_err(|err| format!("Delayed capture task failed: {err}"))?
}

#[tauri::command]
fn get_countdown_state(capture_state: tauri::State<'_, CaptureState>) -> Option<CountdownState> {
    capture_state
        .countdown
        .lock()
        .expect("countdown lock poisoned")
        .clone()
}

#[tauri::command]
fn cancel_delayed_capture(app: AppHandle, capture_state: tauri::State<'_, CaptureState>) {
    capture_state
        .countdown_generation
        .fetch_add(1, Ordering::SeqCst);
    *capture_state
        .countdown
        .lock()
        .expect("countdown lock poisoned") = None;
    close_countdown_window(&app);
    focus_main_window(&app);
}

#[tauri::command]
async fn recapture_last_region(app: AppHandle) -> Result<CaptureMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || recapture_last_region_impl(&app))
        .await
        .map_err(|err| format!("Last region recapture task failed: {err}"))?
}

#[tauri::command]
async fn load_clipboard_image(app: AppHandle) -> Result<CaptureMetadata, String> {
    tauri::async_runtime::spawn_blocking(move || load_clipboard_image_impl(&app))
        .await
        .map_err(|err| format!("Clipboard load task failed: {err}"))?
}

#[tauri::command]
fn get_latest_capture_meta(
    capture_state: tauri::State<'_, CaptureState>,
) -> Option<CaptureMetadata> {
    capture_state
        .latest
        .lock()
        .expect("latest capture lock poisoned")
        .as_ref()
        .map(|artifact| artifact.meta.clone())
}

#[tauri::command]
fn get_latest_capture_image(
    capture_state: tauri::State<'_, CaptureState>,
) -> Result<Response, String> {
    let guard = capture_state
        .latest
        .lock()
        .expect("latest capture lock poisoned");
    let artifact = guard
        .as_ref()
        .ok_or_else(|| "No captured image available".to_string())?;
    Ok(Response::new(artifact.png_bytes.clone()))
}

#[tauri::command]
async fn copy_png_to_clipboard(payload: RawBinaryPayload) -> Result<(), String> {
    let png_bytes = payload.bytes;
    tauri::async_runtime::spawn_blocking(move || copy_png_bytes_to_clipboard(&png_bytes))
        .await
        .map_err(|err| format!("Clipboard copy task failed: {err}"))?
}

#[tauri::command]
fn copy_text_to_clipboard(text: String) -> Result<(), String> {
    write_text_to_clipboard(&text)
}

#[tauri::command]
async fn save_png_as(app: AppHandle, payload: RawBinaryPayload) -> Result<String, String> {
    let meta: SavePngAsMeta = payload.parse_meta()?;
    let png_bytes = payload.bytes;
    tauri::async_runtime::spawn_blocking(move || {
        let current = app.state::<AppSettingsState>().get();
        let target = PathBuf::from(&meta.path);
        save_png_bytes_to_path(
            &png_bytes,
            &target,
            current.default_save_format,
            current.jpeg_quality,
        )?;
        Ok(meta.path)
    })
    .await
    .map_err(|err| format!("Save file task failed: {err}"))?
}

#[tauri::command]
async fn quick_save_png(app: AppHandle, payload: RawBinaryPayload) -> Result<String, String> {
    let meta: SourceNameMeta = payload.parse_meta()?;
    let png_bytes = payload.bytes;
    tauri::async_runtime::spawn_blocking(move || {
        let settings_state = app.state::<AppSettingsState>();
        let current = settings_state.get();
        let base_dir = resolve_save_base_dir(&app, current.default_save_dir.as_deref())?;
        let seq = if current.filename_template.contains("{seq}") {
            settings_state.next_save_sequence()?
        } else {
            current.save_sequence.max(1)
        };
        let target = resolve_quick_save_path(
            &base_dir,
            &current.filename_template,
            current.default_save_format,
            &meta.source_name,
            seq,
        );
        save_png_bytes_to_path(
            &png_bytes,
            &target,
            current.default_save_format,
            current.jpeg_quality,
        )?;
        Ok(target.display().to_string())
    })
    .await
    .map_err(|err| format!("Quick save task failed: {err}"))?
}

#[tauri::command]
async fn prepare_drag_file(
    app: AppHandle,
    payload: RawBinaryPayload,
) -> Result<PreparedDragFiles, String> {
    let meta: SourceNameMeta = payload.parse_meta()?;
    let png_bytes = payload.bytes;
    tauri::async_runtime::spawn_blocking(move || {
        let cache_dir = app
            .path()
            .app_cache_dir()
            .unwrap_or_else(|_| std::env::temp_dir().join("godseon-snap"));
        prepare_drag_png_with_icon(&cache_dir, &png_bytes, &meta.source_name)
    })
    .await
    .map_err(|err| format!("Drag export task failed: {err}"))?
}

#[tauri::command]
async fn create_pin_window(app: AppHandle, payload: RawBinaryPayload) -> Result<PinMetadata, String> {
    let meta_req: CreatePinMeta = payload.parse_meta()?;
    let pin_state = app.state::<PinState>();
    let meta = pin_state.insert(meta_req.title, meta_req.width, meta_req.height, payload.bytes);
    let label = format!("pin-{}", meta.id);
    let (win_w, win_h) = initial_pin_size(meta_req.width, meta_req.height);
    let offset = 64.0 + ((meta.id % 6) as f64) * 24.0;

    let builder = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(&meta.title)
        .decorations(false)
        .resizable(true)
        .shadow(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .inner_size(win_w, win_h)
        .position(offset, offset)
        .visible(false);

    match builder.build() {
        Ok(win) => {
            #[cfg(target_os = "macos")]
            present_macos_floating_window(&app, &win, FloatingWindowRole::Pin, false);
            #[cfg(not(target_os = "macos"))]
            {
                let _ = win.show();
                #[cfg(target_os = "windows")]
                if let Ok(hwnd) = win.hwnd() {
                    win_platform::promote_topmost(hwnd.0, false);
                }
            }
        }
        Err(err) => {
            pin_state.remove(meta.id);
            return Err(format!("Failed to open pin window: {err}"));
        }
    }
    Ok(meta)
}

#[tauri::command]
fn get_pin_meta(pin_state: tauri::State<'_, PinState>, pin_id: u64) -> Result<PinMetadata, String> {
    pin_state
        .get_meta(pin_id)
        .ok_or_else(|| format!("Pin {pin_id} not found"))
}

#[tauri::command]
fn get_pin_image(pin_state: tauri::State<'_, PinState>, pin_id: u64) -> Result<Response, String> {
    let bytes = pin_state
        .get_png(pin_id)
        .ok_or_else(|| format!("Pin {pin_id} image not found"))?;
    Ok(Response::new(bytes))
}

#[tauri::command]
fn close_pin_window(app: AppHandle, pin_state: tauri::State<'_, PinState>, pin_id: u64) {
    pin_state.remove(pin_id);
    let label = format!("pin-{pin_id}");
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.close();
    }
}

#[tauri::command]
async fn recognize_png_ocr(
    app: AppHandle,
    payload: RawBinaryPayload,
) -> Result<OcrOutputResult, String> {
    let png_bytes = payload.bytes;
    tauri::async_runtime::spawn_blocking(move || {
        let rgba = decode_png_bytes(&png_bytes)?;
        let resource_dir = app.path().resource_dir().ok();
        let ocr_state = app.state::<OcrEngineState>();
        ocr_state.recognize_rgba(&rgba, resource_dir.as_deref())
    })
    .await
    .map_err(|err| format!("OCR task failed: {err}"))?
}

#[tauri::command]
async fn detect_png_qr(payload: RawBinaryPayload) -> Result<Vec<QrMatch>, String> {
    let png_bytes = payload.bytes;
    tauri::async_runtime::spawn_blocking(move || {
        let rgba = decode_png_bytes(&png_bytes)?;
        Ok(decode_qr_from_rgba(&rgba))
    })
    .await
    .map_err(|err| format!("QR scan task failed: {err}"))?
}

#[tauri::command]
async fn detect_latest_capture_qr(app: AppHandle, capture_id: u64) -> Result<Vec<QrMatch>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let image = {
            let capture_state = app.state::<CaptureState>();
            let guard = capture_state
                .latest
                .lock()
                .expect("latest capture lock poisoned");
            match guard.as_ref() {
                Some(artifact) if artifact.meta.id == capture_id => artifact.image.clone(),
                _ => return Ok(Vec::new()),
            }
        };
        Ok(decode_qr_from_rgba(&image))
    })
    .await
    .map_err(|err| format!("Latest capture QR scan task failed: {err}"))?
}

#[tauri::command]
async fn get_ffmpeg_status(app: AppHandle) -> Result<FfmpegStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let custom = app.state::<AppSettingsState>().get().ffmpeg_path;
        locate_ffmpeg(custom.as_deref())
    })
    .await
    .map_err(|err| format!("FFmpeg probe task failed: {err}"))
}

#[tauri::command]
async fn list_audio_inputs() -> Result<Vec<AudioInputDevice>, String> {
    tauri::async_runtime::spawn_blocking(list_mic_devices)
        .await
        .map_err(|err| format!("Audio device list task failed: {err}"))
}

#[tauri::command]
async fn start_recording(
    app: AppHandle,
    target: RecordingTarget,
    format: Option<RecordingFormat>,
    fps: Option<u32>,
    audio_mode: Option<AudioMode>,
    mic_device: Option<String>,
    show_cursor: Option<bool>,
) -> Result<RecordingStatusSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = app.state::<AppSettingsState>().get();
        let chosen_format = format.unwrap_or(current.recording_format);
        let default_fps = if chosen_format == RecordingFormat::Gif {
            current.recording_gif_fps
        } else {
            current.recording_fps
        };
        let request = RecordingStartRequest {
            target: target.clone(),
            format: chosen_format,
            fps: fps.unwrap_or(default_fps),
            audio_mode: audio_mode.unwrap_or(current.recording_audio_mode),
            mic_device: mic_device.or(current.recording_mic_device),
            show_cursor: show_cursor.unwrap_or(current.recording_show_cursor),
        };
        start_recording_impl(&app, target, Some(request))
    })
    .await
    .map_err(|err| format!("Recording start task failed: {err}"))?
}

#[tauri::command]
fn get_recording_status(rec_state: tauri::State<'_, RecordingState>) -> RecordingStatusSnapshot {
    rec_state.snapshot()
}

#[tauri::command]
fn toggle_recording_pause(
    app: AppHandle,
    rec_state: tauri::State<'_, RecordingState>,
) -> Result<RecordingStatusSnapshot, String> {
    let snapshot = rec_state.toggle_pause()?;
    let _ = app.emit("recording-tick", snapshot.clone());
    Ok(snapshot)
}

#[tauri::command]
async fn stop_recording(app: AppHandle) -> Result<Option<RecordingFinishedPayload>, String> {
    tauri::async_runtime::spawn_blocking(move || finish_recording_impl(&app))
        .await
        .map_err(|err| format!("Recording stop task failed: {err}"))?
}

#[tauri::command]
fn get_last_recording_result(
    rec_state: tauri::State<'_, RecordingState>,
) -> Option<RecordingFinishedPayload> {
    rec_state
        .last_finished
        .lock()
        .expect("last_finished lock poisoned")
        .clone()
}

#[tauri::command]
fn close_recording_toast(app: AppHandle) {
    if let Some(window) = app.get_webview_window("record-toast") {
        let _ = window.close();
    }
}

fn build_tray_menu<R: tauri::Runtime, M: tauri::Manager<R>>(
    manager: &M,
    ko: bool,
) -> tauri::Result<tauri::menu::Menu<R>> {
    let label = |k: &'static str, e: &'static str| -> &'static str { if ko { k } else { e } };
    let region_item =
        MenuItemBuilder::with_id("capture_region", label("영역 캡처", "Region Capture"))
            .build(manager)?;
    let window_item =
        MenuItemBuilder::with_id("capture_window", label("특정 창 캡처", "Window Capture"))
            .build(manager)?;
    let monitor_item = MenuItemBuilder::with_id(
        "capture_current_monitor",
        label("현재 모니터 전체", "Current Monitor"),
    )
    .build(manager)?;
    let all_monitors_item = MenuItemBuilder::with_id(
        "capture_all_monitors",
        label("모든 모니터 통합", "All Monitors"),
    )
    .build(manager)?;
    let delay3_item =
        MenuItemBuilder::with_id("capture_delay_3", label("지연 캡처 (3초)", "Delayed Capture (3s)"))
            .build(manager)?;
    let delay5_item =
        MenuItemBuilder::with_id("capture_delay_5", label("지연 캡처 (5초)", "Delayed Capture (5s)"))
            .build(manager)?;
    let delay10_item = MenuItemBuilder::with_id(
        "capture_delay_10",
        label("지연 캡처 (10초)", "Delayed Capture (10s)"),
    )
    .build(manager)?;
    let last_region_item = MenuItemBuilder::with_id(
        "capture_last_region",
        label("직전 영역 다시 캡처", "Recapture Last Region"),
    )
    .build(manager)?;
    let sep_rec = PredefinedMenuItem::separator(manager)?;
    let rec_region_item =
        MenuItemBuilder::with_id("record_region", label("영역 화면 녹화", "Record Region"))
            .build(manager)?;
    let rec_full_item =
        MenuItemBuilder::with_id("record_fullscreen", label("전체 화면 녹화", "Record Fullscreen"))
            .build(manager)?;
    let rec_win_item =
        MenuItemBuilder::with_id("record_window", label("특정 창 녹화", "Record Window"))
            .build(manager)?;
    let rec_stop_item =
        MenuItemBuilder::with_id("record_stop", label("녹화 정지", "Stop Recording"))
            .build(manager)?;
    let clipboard_item = MenuItemBuilder::with_id(
        "load_clipboard",
        label("클립보드 이미지 열기", "Open Clipboard Image"),
    )
    .build(manager)?;
    let sep1 = PredefinedMenuItem::separator(manager)?;
    let open_item =
        MenuItemBuilder::with_id("open", label("Godseon Snap 열기", "Open Godseon Snap"))
            .build(manager)?;
    let quit_item = MenuItemBuilder::with_id("quit", label("종료", "Quit")).build(manager)?;

    MenuBuilder::new(manager)
        .items(&[
            &region_item,
            &window_item,
            &monitor_item,
            &all_monitors_item,
            &delay3_item,
            &delay5_item,
            &delay10_item,
            &last_region_item,
            &sep_rec,
            &rec_region_item,
            &rec_full_item,
            &rec_win_item,
            &rec_stop_item,
            &clipboard_item,
            &sep1,
            &open_item,
            &quit_item,
        ])
        .build()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrayVisual {
    Idle,
    RecordingOn,
    RecordingOff,
    Paused,
}

fn distance_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let denom = abx * abx + aby * aby;
    let t = if denom > 0.0 {
        (((px - ax) * abx + (py - ay) * aby) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = ax + abx * t;
    let cy = ay + aby * t;
    (px - cx).hypot(py - cy)
}

fn tray_symbol_sdf(dx: f32, dy: f32) -> f32 {
    let ax = dx.abs();
    let ay = dy.abs();

    const HALF_BOX: f32 = 14.5;
    const ARM: f32 = 7.4;
    const CORNER_R: f32 = 4.2;
    const STROKE_HALF_W: f32 = 1.85;
    const RING_R: f32 = 7.1;
    const RING_HALF_W: f32 = 1.65;
    const DOT_R: f32 = 3.2;

    let arc_cx = HALF_BOX - CORNER_R;
    let arc_cy = HALF_BOX - CORNER_R;
    let h_seg = distance_to_segment(ax, ay, HALF_BOX - ARM, HALF_BOX, arc_cx, HALF_BOX);
    let v_seg = distance_to_segment(ax, ay, HALF_BOX, HALF_BOX - ARM, HALF_BOX, arc_cy);
    let arc_dist = if ax >= arc_cx && ay >= arc_cy {
        ((ax - arc_cx).hypot(ay - arc_cy) - CORNER_R).abs()
    } else {
        let to_h_end = (ax - arc_cx).hypot(ay - HALF_BOX);
        let to_v_end = (ax - HALF_BOX).hypot(ay - arc_cy);
        to_h_end.min(to_v_end)
    };
    let corner_sdf = h_seg.min(v_seg).min(arc_dist) - STROKE_HALF_W;

    let dist = dx.hypot(dy);
    let ring_sdf = (dist - RING_R).abs() - RING_HALF_W;
    let dot_sdf = dist - DOT_R;

    corner_sdf.min(ring_sdf).min(dot_sdf)
}

fn render_tray_icon(visual: TrayVisual) -> Image<'static> {
    const SIZE: u32 = 44;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = (SIZE as f32 - 1.0) * 0.5;
    let (r, g, b, opacity): (u8, u8, u8, f32) = match visual {
        TrayVisual::Idle => {
            #[cfg(target_os = "windows")]
            if win_platform::is_system_light_theme() {
                (24, 28, 36, 1.0)
            } else {
                (245, 247, 250, 1.0)
            }
            #[cfg(not(target_os = "windows"))]
            {
                (245, 247, 250, 1.0)
            }
        }
        TrayVisual::RecordingOn => (255, 59, 48, 1.0),
        TrayVisual::RecordingOff => (255, 59, 48, 0.24),
        TrayVisual::Paused => (255, 159, 10, 1.0),
    };

    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let sdf = tray_symbol_sdf(dx, dy);
            let coverage = (0.75 - sdf).clamp(0.0, 1.0);
            if coverage > 0.0 {
                let offset = ((y * SIZE + x) * 4) as usize;
                rgba[offset] = r;
                rgba[offset + 1] = g;
                rgba[offset + 2] = b;
                rgba[offset + 3] = (coverage * opacity * 255.0).round() as u8;
            }
        }
    }

    Image::new_owned(rgba, SIZE, SIZE)
}

fn apply_tray_visual(tray: &tauri::tray::TrayIcon, visual: TrayVisual) {
    let icon = render_tray_icon(visual);
    #[cfg(target_os = "macos")]
    {
        let is_template = visual == TrayVisual::Idle;
        let _ = tray.set_icon_with_as_template(Some(icon), is_template);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = tray.set_icon(Some(icon));
    }
}

fn current_language_is_korean(app: &AppHandle) -> bool {
    let lang = app.state::<AppSettingsState>().get().language;
    let locale = sys_locale::get_locale().unwrap_or_else(|| "en".to_string());
    is_korean_effective(lang, &locale)
}

fn toggle_recording_pause_impl(app: &AppHandle) -> Result<(), String> {
    let rec_state = app.state::<RecordingState>();
    let snap = rec_state.toggle_pause()?;
    if let Some(tray) = app.tray_by_id("main-tray") {
        let visual = if snap.paused {
            TrayVisual::Paused
        } else {
            TrayVisual::RecordingOn
        };
        apply_tray_visual(&tray, visual);
        let tooltip = if current_language_is_korean(app) {
            if snap.paused {
                "Godseon Snap · 녹화 일시정지 (클릭하여 중단)"
            } else {
                "Godseon Snap · 녹화 중 (클릭하여 중단)"
            }
        } else if snap.paused {
            "Godseon Snap · Recording Paused (Click to Stop)"
        } else {
            "Godseon Snap · Recording (Click to Stop)"
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
    let _ = app.emit("recording-tick", snap);
    Ok(())
}

fn enter_recording_tray_mode(app: &AppHandle) {
    let blink_state = app.state::<TrayBlinkState>();
    let generation = blink_state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let ko = current_language_is_korean(app);

    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_menu(None::<tauri::menu::Menu<tauri::Wry>>);
        apply_tray_visual(&tray, TrayVisual::RecordingOn);
        let _ = tray.set_tooltip(Some(if ko {
            "Godseon Snap · 녹화 중 (클릭하여 중단)"
        } else {
            "Godseon Snap · Recording (Click to Stop)"
        }));
    }

    let app_handle = app.clone();
    thread::spawn(move || {
        let mut lit = true;
        let mut last_visual = TrayVisual::RecordingOn;

        loop {
            thread::sleep(Duration::from_millis(500));
            let current_gen = app_handle
                .state::<TrayBlinkState>()
                .generation
                .load(Ordering::SeqCst);
            if current_gen != generation {
                break;
            }

            let snap = app_handle.state::<RecordingState>().snapshot();
            if !snap.active {
                break;
            }

            let next_visual = if snap.paused {
                TrayVisual::Paused
            } else {
                lit = !lit;
                if lit {
                    TrayVisual::RecordingOn
                } else {
                    TrayVisual::RecordingOff
                }
            };

            if next_visual != last_visual
                && app_handle
                    .state::<TrayBlinkState>()
                    .generation
                    .load(Ordering::SeqCst)
                    == generation
                && let Some(tray) = app_handle.tray_by_id("main-tray")
            {
                apply_tray_visual(&tray, next_visual);
                last_visual = next_visual;
            }
        }
    });
}

fn exit_recording_tray_mode(app: &AppHandle) {
    app.state::<TrayBlinkState>()
        .generation
        .fetch_add(1, Ordering::SeqCst);
    let ko = current_language_is_korean(app);
    if let Some(tray) = app.tray_by_id("main-tray") {
        apply_tray_visual(&tray, TrayVisual::Idle);
        if let Ok(menu) = build_tray_menu(app, ko) {
            let _ = tray.set_menu(Some(menu));
        }
        let _ = tray.set_tooltip(Some("Godseon Snap"));
    }
}

fn refresh_tray_menu(app: &AppHandle, ko: bool) -> tauri::Result<()> {
    if app.state::<RecordingState>().is_active() {
        return Ok(());
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        let menu = build_tray_menu(app, ko)?;
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn build_macos_app_menu<R: tauri::Runtime>(
    app_handle: &AppHandle<R>,
    ko: bool,
) -> tauri::Result<Menu<R>> {
    let pkg_info = app_handle.package_info();
    let config = app_handle.config();
    let about_metadata = AboutMetadata {
        name: Some(pkg_info.name.clone()),
        version: Some(pkg_info.version.to_string()),
        copyright: config.bundle.copyright.clone(),
        authors: config.bundle.publisher.clone().map(|p| vec![p]),
        ..Default::default()
    };

    let hide_bg_label = if ko {
        "백그라운드로 숨기기"
    } else {
        "Hide to Background"
    };
    let hide_bg_item = MenuItemBuilder::with_id("hide_to_tray", hide_bg_label)
        .accelerator("CmdOrCtrl+Q")
        .build(app_handle)?;
    let quit_label = if ko {
        "Godseon Snap 완전 종료"
    } else {
        "Quit Godseon Snap"
    };
    let quit_item = MenuItemBuilder::with_id("quit_app_menu", quit_label)
        .accelerator("CmdOrCtrl+Option+Q")
        .build(app_handle)?;

    let window_menu = Submenu::with_id_and_items(
        app_handle,
        WINDOW_SUBMENU_ID,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app_handle, None)?,
            &PredefinedMenuItem::maximize(app_handle, None)?,
            &PredefinedMenuItem::separator(app_handle)?,
            &PredefinedMenuItem::close_window(app_handle, None)?,
        ],
    )?;

    let help_menu = Submenu::with_id_and_items(app_handle, HELP_SUBMENU_ID, "Help", true, &[])?;

    Menu::with_items(
        app_handle,
        &[
            &Submenu::with_items(
                app_handle,
                pkg_info.name.clone(),
                true,
                &[
                    &PredefinedMenuItem::about(app_handle, None, Some(about_metadata))?,
                    &PredefinedMenuItem::separator(app_handle)?,
                    &PredefinedMenuItem::services(app_handle, None)?,
                    &PredefinedMenuItem::separator(app_handle)?,
                    &PredefinedMenuItem::hide(app_handle, None)?,
                    &PredefinedMenuItem::hide_others(app_handle, None)?,
                    &PredefinedMenuItem::separator(app_handle)?,
                    &hide_bg_item,
                    &quit_item,
                ],
            )?,
            &Submenu::with_items(
                app_handle,
                "File",
                true,
                &[&PredefinedMenuItem::close_window(app_handle, None)?],
            )?,
            &Submenu::with_items(
                app_handle,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::undo(app_handle, None)?,
                    &PredefinedMenuItem::redo(app_handle, None)?,
                    &PredefinedMenuItem::separator(app_handle)?,
                    &PredefinedMenuItem::cut(app_handle, None)?,
                    &PredefinedMenuItem::copy(app_handle, None)?,
                    &PredefinedMenuItem::paste(app_handle, None)?,
                    &PredefinedMenuItem::select_all(app_handle, None)?,
                ],
            )?,
            &Submenu::with_items(
                app_handle,
                "View",
                true,
                &[&PredefinedMenuItem::fullscreen(app_handle, None)?],
            )?,
            &window_menu,
            &help_menu,
        ],
    )
}

#[cfg(target_os = "macos")]
fn refresh_macos_app_menu(app: &AppHandle, ko: bool) -> tauri::Result<()> {
    let menu = build_macos_app_menu(app, ko)?;
    let _ = app.set_menu(menu)?;
    Ok(())
}

fn setup_tray(app: &tauri::App, ko: bool) -> tauri::Result<()> {
    let menu = build_tray_menu(app, ko)?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("Godseon Snap")
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left | MouseButton::Right,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app_handle = tray.app_handle().clone();
                if app_handle.state::<RecordingState>().is_active() {
                    thread::spawn(move || {
                        if let Err(err) = finish_recording_impl(&app_handle)
                            && !err.contains("No active recording session")
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
            }
        })
        .on_menu_event(|app, event| {
            let app_handle = app.clone();
            match event.id().as_ref() {
                "capture_region" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            begin_overlay_capture_impl(&app_handle, OverlayMode::Region)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_window" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            begin_overlay_capture_impl(&app_handle, OverlayMode::Window)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_current_monitor" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            capture_fullscreen_impl(&app_handle, FullscreenScope::CurrentMonitor)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_all_monitors" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            capture_fullscreen_impl(&app_handle, FullscreenScope::AllMonitors)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_delay_3" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            start_delayed_capture_impl(&app_handle, 3, DelayedTarget::Region)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_delay_5" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            start_delayed_capture_impl(&app_handle, 5, DelayedTarget::Region)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_delay_10" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            start_delayed_capture_impl(&app_handle, 10, DelayedTarget::Region)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "capture_last_region" => {
                    thread::spawn(move || {
                        if let Err(err) = recapture_last_region_impl(&app_handle) {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "record_region" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            begin_overlay_capture_impl(&app_handle, OverlayMode::RecordRegion)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "record_fullscreen" => {
                    thread::spawn(move || {
                        if let Err(err) = start_recording_impl(
                            &app_handle,
                            RecordingTarget::Fullscreen { monitor_id: None },
                            None,
                        ) {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "record_window" => {
                    thread::spawn(move || {
                        if let Err(err) =
                            begin_overlay_capture_impl(&app_handle, OverlayMode::RecordWindow)
                        {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "record_stop" => {
                    thread::spawn(move || {
                        if let Err(err) = finish_recording_impl(&app_handle) {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "load_clipboard" => {
                    thread::spawn(move || {
                        if let Err(err) = load_clipboard_image_impl(&app_handle) {
                            emit_capture_error(&app_handle, &err);
                        }
                    });
                }
                "open" => focus_main_window(&app_handle),
                "quit" => quit_app(&app_handle),
                _ => {}
            }
        });

    builder = builder.icon(render_tray_icon(TrayVisual::Idle));
    #[cfg(target_os = "macos")]
    {
        builder = builder.icon_as_template(true);
    }

    builder.build(app)?;
    Ok(())
}

const BACKGROUND_LAUNCH_ARG: &str = "--background";
const LEGACY_AUTOSTART_APP_NAME: &str = "GodseonSnap";

fn has_background_launch_arg(args: &[String]) -> bool {
    args.iter().any(|arg| arg == BACKGROUND_LAUNCH_ARG)
}

fn should_show_main_window_on_start(args: &[String], has_startup_deep_links: bool) -> bool {
    !has_background_launch_arg(args) && !has_startup_deep_links
}

fn autostart_entry_needs_background_arg(content: &str) -> bool {
    !content.contains(BACKGROUND_LAUNCH_ARG)
}

fn migrate_legacy_autostart_entry(app: &AppHandle) {
    if is_packaged_windows_app() || app.package_info().name == LEGACY_AUTOSTART_APP_NAME {
        return;
    }

    #[cfg(target_os = "macos")]
    {
        let Ok(home_dir) = app.path().home_dir() else {
            return;
        };
        let legacy_plist = home_dir
            .join("Library")
            .join("LaunchAgents")
            .join(format!("{LEGACY_AUTOSTART_APP_NAME}.plist"));
        if !legacy_plist.exists() {
            return;
        }
        if !app.autolaunch().is_enabled().unwrap_or(false)
            && let Err(err) = app.autolaunch().enable()
        {
            eprintln!("Failed to migrate macOS autostart entry: {err}");
            return;
        }
        if let Err(err) = std::fs::remove_file(&legacy_plist) {
            eprintln!("Failed to remove legacy macOS autostart entry: {err}");
        }
    }

    #[cfg(target_os = "linux")]
    {
        let mut legacy_paths = Vec::new();
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|val| !val.is_empty()) {
            legacy_paths.push(
                PathBuf::from(xdg)
                    .join("autostart")
                    .join(format!("{LEGACY_AUTOSTART_APP_NAME}.desktop")),
            );
        }
        if let Ok(home_dir) = app.path().home_dir() {
            let home_desktop = home_dir
                .join(".config")
                .join("autostart")
                .join(format!("{LEGACY_AUTOSTART_APP_NAME}.desktop"));
            if !legacy_paths.contains(&home_desktop) {
                legacy_paths.push(home_desktop);
            }
        }
        let existing: Vec<PathBuf> = legacy_paths
            .into_iter()
            .filter(|path| path.exists())
            .collect();
        if existing.is_empty() {
            return;
        }
        if !app.autolaunch().is_enabled().unwrap_or(false)
            && let Err(err) = app.autolaunch().enable()
        {
            eprintln!("Failed to migrate Linux autostart entry: {err}");
            return;
        }
        for legacy_path in existing {
            if let Err(err) = std::fs::remove_file(&legacy_path) {
                eprintln!("Failed to remove legacy Linux autostart entry: {err}");
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if win_platform::read_autostart_run_value(LEGACY_AUTOSTART_APP_NAME).is_none() {
            return;
        }
        if !app.autolaunch().is_enabled().unwrap_or(false)
            && let Err(err) = app.autolaunch().enable()
        {
            eprintln!("Failed to migrate Windows autostart entry: {err}");
            return;
        }
        win_platform::delete_autostart_run_value(LEGACY_AUTOSTART_APP_NAME);
    }
}

fn sync_autostart_background_arg(app: &AppHandle) {
    if is_packaged_windows_app() || !app.autolaunch().is_enabled().unwrap_or(false) {
        return;
    }

    #[cfg(target_os = "macos")]
    {
        let Ok(home_dir) = app.path().home_dir() else {
            return;
        };
        let plist_path = home_dir
            .join("Library")
            .join("LaunchAgents")
            .join(format!("{}.plist", app.package_info().name));
        let needs_sync = std::fs::read_to_string(&plist_path)
            .map(|content| autostart_entry_needs_background_arg(&content))
            .unwrap_or(false);
        if needs_sync && let Err(err) = app.autolaunch().enable() {
            eprintln!("Failed to sync macOS autostart background arg: {err}");
        }
    }

    #[cfg(target_os = "linux")]
    {
        let config_dir = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|val| !val.is_empty())
            .map(PathBuf::from)
            .or_else(|| app.path().home_dir().ok().map(|home| home.join(".config")));
        let Some(config_dir) = config_dir else {
            return;
        };
        let desktop_path = config_dir
            .join("autostart")
            .join(format!("{}.desktop", app.package_info().name));
        let needs_sync = std::fs::read_to_string(&desktop_path)
            .map(|content| autostart_entry_needs_background_arg(&content))
            .unwrap_or(false);
        if needs_sync && let Err(err) = app.autolaunch().enable() {
            eprintln!("Failed to sync Linux autostart background arg: {err}");
        }
    }

    #[cfg(target_os = "windows")]
    {
        let needs_sync = win_platform::read_autostart_run_value(&app.package_info().name)
            .map(|content| autostart_entry_needs_background_arg(&content))
            .unwrap_or(true);
        if needs_sync && let Err(err) = app.autolaunch().enable() {
            eprintln!("Failed to sync Windows autostart background arg: {err}");
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(AppLifecycleState::default())
        .manage(TrayBlinkState::default())
        .manage(CaptureState::default())
        .manage(ShortcutRegistry::default())
        .manage(PinState::default())
        .manage(OcrEngineState::default())
        .manage(RecordingState::default())
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !has_deep_link_arg(&args) && !has_background_launch_arg(&args) {
                focus_main_window(app);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_drag::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![BACKGROUND_LAUNCH_ARG]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if !should_trigger(event.state()) {
                        return;
                    }
                    let registry = app.state::<ShortcutRegistry>();
                    if let Some(action) = registry.lookup(shortcut.id()) {
                        dispatch_shortcut_action(app, action);
                    }
                })
                .build(),
        )
        .on_menu_event(|app, event| match event.id().as_ref() {
            "hide_to_tray" => hide_to_background(app),
            "quit_app_menu" => quit_app(app),
            _ => {}
        })
        .on_window_event(|window, event| {
            let label = window.label();
            if label == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    #[cfg(target_os = "macos")]
                    if window.is_fullscreen().unwrap_or(false) {
                        let _ = window.set_fullscreen(false);
                    }
                    let _ = window.hide();
                    set_macos_activation_policy(window.app_handle(), false);
                }
            } else if let Some(pin_suffix) = label.strip_prefix("pin-")
                && let WindowEvent::Destroyed = event
                && let Ok(pin_id) = pin_suffix.parse::<u64>()
            {
                window.app_handle().state::<PinState>().remove(pin_id);
            }
        })
        .setup(|app| {
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("godseon-snap"));
            let initial_settings = load_settings(&config_dir).unwrap_or_default();
            let shortcuts_config = initial_settings.shortcuts.clone();
            let locale = sys_locale::get_locale().unwrap_or_else(|| "en".to_string());
            let initial_ko = is_korean_effective(initial_settings.language, &locale);

            app.manage(AppSettingsState {
                config_dir,
                settings: Mutex::new(initial_settings),
            });

            #[cfg(target_os = "macos")]
            refresh_macos_app_menu(app.handle(), initial_ko)?;

            setup_tray(app, initial_ko)?;

            let shortcut_registry = app.state::<ShortcutRegistry>();
            shortcut_registry.apply(app.handle(), &shortcuts_config, detect_display_server());

            #[cfg(target_os = "macos")]
            if !has_screen_capture_permission() {
                let _ = capture::request_screen_capture_permission(false);
            }

            migrate_legacy_autostart_entry(app.handle());
            sync_autostart_background_arg(app.handle());

            let deep_link_app = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    dispatch_deep_link_url(&deep_link_app, url.as_str());
                }
            });
            let startup_urls = app.deep_link().get_current().ok().flatten().unwrap_or_default();
            let startup_args: Vec<String> = std::env::args().collect();
            let launched_in_background =
                has_background_launch_arg(&startup_args) || was_launched_by_startup_task();
            if !launched_in_background && should_show_main_window_on_start(&startup_args, !startup_urls.is_empty()) {
                focus_main_window(app.handle());
            } else if launched_in_background {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }
            for url in startup_urls {
                dispatch_deep_link_url(app.handle(), url.as_str());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            check_screen_capture_permission,
            request_screen_capture_permission,
            take_pending_open_settings,
            relaunch_app,
            get_settings,
            update_settings,
            get_autostart_enabled,
            set_autostart_enabled,
            get_shortcut_status,
            start_overlay_capture,
            get_overlay_bootstrap,
            get_overlay_image,
            commit_region_capture,
            commit_window_capture,
            cancel_overlay_capture,
            capture_fullscreen,
            start_delayed_capture,
            get_countdown_state,
            cancel_delayed_capture,
            recapture_last_region,
            load_clipboard_image,
            get_latest_capture_meta,
            get_latest_capture_image,
            copy_png_to_clipboard,
            copy_text_to_clipboard,
            save_png_as,
            quick_save_png,
            prepare_drag_file,
            create_pin_window,
            get_pin_meta,
            get_pin_image,
            close_pin_window,
            recognize_png_ocr,
            detect_png_qr,
            detect_latest_capture_qr,
            get_ffmpeg_status,
            list_audio_inputs,
            start_recording,
            get_recording_status,
            toggle_recording_pause,
            stop_recording,
            get_last_recording_result,
            close_recording_toast
        ])
        .build(tauri::generate_context!())
        .expect("error while building Godseon Snap");

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { code, api, .. } => {
            if code.is_none()
                && !app_handle
                    .state::<AppLifecycleState>()
                    .allow_exit
                    .load(Ordering::SeqCst)
            {
                api.prevent_exit();
                hide_to_background(app_handle);
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows,
            ..
        } => {
            if !has_visible_windows {
                focus_main_window(app_handle);
            }
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::{
        autostart_entry_needs_background_arg, compute_bottom_right_physical_position,
        compute_bottom_right_position, has_background_launch_arg, initial_pin_size,
        pick_focused_monitor_id, resolve_linux_display_server, resolve_post_capture_actions,
        save_capture_to_dir, should_show_main_window_on_start, CaptureState, ImageFormatSetting,
        MonitorSnapshotMeta, PostCaptureActions, Settings,
    };

    #[test]
    fn startup_window_visibility_respects_background_arg_and_deep_links() {
        let normal = vec!["GodseonSnap".to_string()];
        let autostart = vec!["GodseonSnap".to_string(), "--background".to_string()];

        assert!(!has_background_launch_arg(&normal));
        assert!(has_background_launch_arg(&autostart));
        assert!(should_show_main_window_on_start(&normal, false));
        assert!(!should_show_main_window_on_start(&normal, true));
        assert!(!should_show_main_window_on_start(&autostart, false));
        assert!(!should_show_main_window_on_start(&autostart, true));
    }

    #[test]
    fn autostart_entry_detects_missing_background_arg() {
        let legacy_plist = "<array><string>/Applications/GodseonSnap.app/Contents/MacOS/godseon-snap</string></array>";
        let updated_plist = "<array><string>/Applications/GodseonSnap.app/Contents/MacOS/godseon-snap</string><string>--background</string></array>";
        let legacy_desktop = "Exec=/usr/bin/godseon-snap\n";
        let updated_desktop = "Exec=/usr/bin/godseon-snap --background\n";

        assert!(autostart_entry_needs_background_arg(legacy_plist));
        assert!(!autostart_entry_needs_background_arg(updated_plist));
        assert!(autostart_entry_needs_background_arg(legacy_desktop));
        assert!(!autostart_entry_needs_background_arg(updated_desktop));
    }

    #[test]
    fn pick_focused_monitor_id_prefers_cursor_then_primary_then_first() {
        let primary = MonitorSnapshotMeta {
            id: 1,
            name: "Built-in".to_string(),
            logical_x: 0.0,
            logical_y: 0.0,
            logical_width: 1440.0,
            logical_height: 900.0,
            physical_x: 0,
            physical_y: 0,
            pixel_width: 2880,
            pixel_height: 1800,
            scale_factor: 2.0,
            is_primary: true,
        };
        let secondary = MonitorSnapshotMeta {
            id: 2,
            name: "External".to_string(),
            logical_x: 1440.0,
            logical_y: 0.0,
            logical_width: 1920.0,
            logical_height: 1080.0,
            physical_x: 1440,
            physical_y: 0,
            pixel_width: 1920,
            pixel_height: 1080,
            scale_factor: 1.0,
            is_primary: false,
        };

        let monitors = vec![secondary.clone(), primary.clone()];
        assert_eq!(pick_focused_monitor_id(&monitors, Some((1500.0, 200.0))), Some(2));
        assert_eq!(pick_focused_monitor_id(&monitors, Some((500.0, 500.0))), Some(1));
        assert_eq!(pick_focused_monitor_id(&monitors, Some((9999.0, 9999.0))), Some(1));
        assert_eq!(pick_focused_monitor_id(&monitors, None), Some(1));

        let win_primary = MonitorSnapshotMeta {
            id: 10,
            name: "FHD".to_string(),
            logical_x: 0.0,
            logical_y: 0.0,
            logical_width: 1920.0,
            logical_height: 1080.0,
            physical_x: 0,
            physical_y: 0,
            pixel_width: 1920,
            pixel_height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        };
        let win_4k_scaled = MonitorSnapshotMeta {
            id: 20,
            name: "4K 150%".to_string(),
            logical_x: 1280.0,
            logical_y: 0.0,
            logical_width: 2560.0,
            logical_height: 1440.0,
            physical_x: 1920,
            physical_y: 0,
            pixel_width: 3840,
            pixel_height: 2160,
            scale_factor: 1.5,
            is_primary: false,
        };
        let win_monitors = vec![win_primary, win_4k_scaled];
        assert_eq!(pick_focused_monitor_id(&win_monitors, Some((1500.0, 500.0))), Some(10));
        assert_eq!(pick_focused_monitor_id(&win_monitors, Some((2500.0, 500.0))), Some(20));

        let no_primary = vec![secondary];
        assert_eq!(pick_focused_monitor_id(&no_primary, None), Some(2));
        assert_eq!(pick_focused_monitor_id(&[], None), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_floating_window_config_enables_fullscreen_space_overlay() {
        use super::{macos_floating_window_config, FloatingWindowRole};
        use objc2_app_kit::{
            NSFloatingWindowLevel, NSPopUpMenuWindowLevel, NSScreenSaverWindowLevel,
            NSWindowCollectionBehavior,
        };

        let (overlay_level, overlay_behavior) =
            macos_floating_window_config(FloatingWindowRole::CaptureOverlay);
        assert_eq!(overlay_level, NSScreenSaverWindowLevel);
        assert!(overlay_behavior.contains(NSWindowCollectionBehavior::CanJoinAllSpaces));
        assert!(overlay_behavior.contains(NSWindowCollectionBehavior::FullScreenAuxiliary));
        assert!(overlay_behavior.contains(NSWindowCollectionBehavior::Stationary));
        assert!(overlay_behavior.contains(NSWindowCollectionBehavior::IgnoresCycle));
        assert!(overlay_behavior.contains(NSWindowCollectionBehavior::Auxiliary));

        let (hud_level, hud_behavior) =
            macos_floating_window_config(FloatingWindowRole::FloatingHud);
        assert_eq!(hud_level, NSPopUpMenuWindowLevel);
        assert!(hud_behavior.contains(NSWindowCollectionBehavior::CanJoinAllSpaces));
        assert!(hud_behavior.contains(NSWindowCollectionBehavior::FullScreenAuxiliary));

        let (pin_level, pin_behavior) = macos_floating_window_config(FloatingWindowRole::Pin);
        assert_eq!(pin_level, NSFloatingWindowLevel);
        assert!(pin_behavior.contains(NSWindowCollectionBehavior::CanJoinAllSpaces));
        assert!(pin_behavior.contains(NSWindowCollectionBehavior::FullScreenAuxiliary));
        assert!(!pin_behavior.contains(NSWindowCollectionBehavior::Stationary));
    }

    #[test]
    fn post_capture_actions_respect_settings_and_clipboard_open() {
        for copy in [false, true] {
            for save in [false, true] {
                for open_editor in [false, true] {
                    let settings = Settings {
                        copy_after_capture: copy,
                        save_after_capture: save,
                        open_editor_after_capture: open_editor,
                        ..Settings::default()
                    };
                    assert_eq!(
                        resolve_post_capture_actions(true, &settings),
                        PostCaptureActions {
                            copy_to_clipboard: copy,
                            save_to_file: save,
                            open_editor,
                        }
                    );
                    assert_eq!(
                        resolve_post_capture_actions(false, &settings),
                        PostCaptureActions {
                            copy_to_clipboard: false,
                            save_to_file: false,
                            open_editor: true,
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn save_capture_to_dir_writes_selected_format_and_updates_latest_meta() {
        use image::{Rgba, RgbaImage};
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("godseon-snap-auto-save-{nanos}"));
        let state = CaptureState::default();
        let img = RgbaImage::from_pixel(16, 10, Rgba([30, 120, 210, 255]));
        let meta = state
            .store_capture(img, "region", "Display 1")
            .expect("store capture");
        assert!(meta.saved_path.is_none());

        for (seq, format, ext, magic) in [
            (1, ImageFormatSetting::Png, "png", b"\x89PNG".as_slice()),
            (2, ImageFormatSetting::Jpeg, "jpg", &[0xFF, 0xD8, 0xFF]),
            (3, ImageFormatSetting::Webp, "webp", b"RIFF".as_slice()),
        ] {
            let settings = Settings {
                filename_template: "Shot_{app}_{seq}".to_string(),
                default_save_format: format,
                jpeg_quality: 88,
                ..Settings::default()
            };
            let saved = save_capture_to_dir(&state, &dir, &settings, &meta.source_name, seq)
                .expect("auto save failed");
            assert!(saved.ends_with(&format!("Shot_Display_1_{seq:04}.{ext}")));
            let bytes = fs::read(&saved).expect("read saved file");
            assert!(bytes.starts_with(magic));

            let stored_path = state
                .latest
                .lock()
                .expect("lock")
                .as_ref()
                .expect("latest")
                .meta
                .saved_path
                .clone();
            assert_eq!(stored_path, Some(saved));
        }

        let default_saved = save_capture_to_dir(
            &state,
            &dir,
            &Settings::default(),
            &meta.source_name,
            1,
        )
        .expect("default template auto save failed");
        let default_name = std::path::Path::new(&default_saved)
            .file_name()
            .and_then(|name| name.to_str())
            .expect("saved filename");
        assert!(default_name.starts_with("GodseonSnap_"));
        assert!(default_name.ends_with(".png"));
        let expected_default_len = "GodseonSnap_20261218_123524_123.png".len();
        assert_eq!(default_name.len(), expected_default_len);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bottom_right_position_places_window_inside_work_area() {
        assert_eq!(
            compute_bottom_right_position(0.0, 25.0, 1440.0, 875.0, 436.0, 62.0, 20.0),
            (984.0, 818.0)
        );
        assert_eq!(
            compute_bottom_right_position(1440.0, 0.0, 1920.0, 1040.0, 252.0, 92.0, 20.0),
            (3088.0, 928.0)
        );
        assert_eq!(
            compute_bottom_right_position(0.0, 0.0, 300.0, 80.0, 400.0, 100.0, 20.0),
            (0.0, 20.0)
        );
    }

    #[test]
    fn bottom_right_physical_position_handles_mixed_dpi_and_negative_coords() {
        assert_eq!(
            compute_bottom_right_physical_position(1920, 0, 3840, 2100, 440.0, 132.0, 1.5, 20.0),
            (5070, 1872, 660, 198)
        );
        assert_eq!(
            compute_bottom_right_physical_position(-1920, 0, 1920, 1040, 252.0, 92.0, 1.0, 20.0),
            (-272, 928, 252, 92)
        );
    }

    #[test]
    fn linux_display_server_prefers_xdg_session_type() {
        assert_eq!(
            resolve_linux_display_server(Some("wayland"), None, Some(":0")),
            "wayland"
        );
        assert_eq!(
            resolve_linux_display_server(Some("x11"), Some("wayland-0"), Some(":0")),
            "x11"
        );
    }

    #[test]
    fn linux_display_server_falls_back_to_env_vars() {
        assert_eq!(
            resolve_linux_display_server(None, Some("wayland-0"), None),
            "wayland"
        );
        assert_eq!(
            resolve_linux_display_server(None, None, Some(":0")),
            "x11"
        );
        assert_eq!(resolve_linux_display_server(None, None, None), "unknown");
    }

    #[test]
    fn initial_pin_size_fits_within_viewport_bounds() {
        assert_eq!(initial_pin_size(1920, 1080), (720.0, 405.0));
        assert_eq!(initial_pin_size(300, 200), (300.0, 200.0));
    }

    #[test]
    fn release_build_unwinds() {
        let cargo_toml = include_str!("../Cargo.toml");
        let has_panic_abort = cargo_toml.lines().any(|line| {
            let code = line.split('#').next().unwrap_or("");
            let normalized: String = code.chars().filter(|ch| !ch.is_whitespace()).collect();
            normalized.contains("panic=\"abort\"")
        });
        assert!(
            !has_panic_abort,
            "panic = \"abort\" breaks WebKit Objective-C exception unwinding on macOS"
        );
    }

    #[test]
    fn percent_decode_utf8_handles_korean_paths_and_symbols() {
        let encoded = "%7B%22path%22%3A%22%2FUsers%2Fpedro%2F%EC%8A%A4%ED%81%AC%EB%A6%B0%EC%83%B7%201.png%22%7D";
        let decoded = super::percent_decode_utf8(encoded).expect("percent decode failed");
        assert_eq!(decoded, r#"{"path":"/Users/pedro/스크린샷 1.png"}"#);
    }

    #[test]
    fn tray_icons_share_symbol_silhouette_and_distinguish_recording_states() {
        use super::{render_tray_icon, TrayVisual};
        let idle = render_tray_icon(TrayVisual::Idle);
        let on = render_tray_icon(TrayVisual::RecordingOn);
        let off = render_tray_icon(TrayVisual::RecordingOff);
        let paused = render_tray_icon(TrayVisual::Paused);

        assert_eq!((idle.width(), idle.height()), (44, 44));
        assert_eq!((on.width(), on.height()), (44, 44));
        assert_eq!((off.width(), off.height()), (44, 44));
        assert_eq!((paused.width(), paused.height()), (44, 44));
        assert_ne!(idle.rgba(), on.rgba());
        assert_ne!(on.rgba(), off.rgba());
        assert_ne!(on.rgba(), paused.rgba());

        let idle_mask: Vec<bool> = idle.rgba().chunks_exact(4).map(|px| px[3] > 0).collect();
        let on_mask: Vec<bool> = on.rgba().chunks_exact(4).map(|px| px[3] > 0).collect();
        assert_eq!(idle_mask, on_mask);
        assert!(idle_mask.iter().any(|&filled| filled));
    }
}
