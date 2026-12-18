use crate::audio::{AudioMode, AudioRecorderHandle};
use crate::capture::crop_rgba_clamped;
use crate::export::render_filename_template;
use crate::ffmpeg::{
    convert_video_to_gif, locate_ffmpeg, mux_video_and_audio, spawn_video_pipe_encoder,
    RecordingFormat,
};
use chrono::Local;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use xcap::{Monitor, Window};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum RecordingTarget {
    Fullscreen {
        monitor_id: Option<u32>,
    },
    Region {
        monitor_id: u32,
        pixel_x: u32,
        pixel_y: u32,
        pixel_width: u32,
        pixel_height: u32,
    },
    Window {
        window_id: u32,
        title: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStartRequest {
    pub target: RecordingTarget,
    pub format: RecordingFormat,
    pub fps: u32,
    pub audio_mode: AudioMode,
    pub mic_device: Option<String>,
    pub show_cursor: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatusSnapshot {
    pub active: bool,
    pub paused: bool,
    pub muted: bool,
    pub elapsed_ms: u64,
    pub format: RecordingFormat,
    pub audio_mode: AudioMode,
    pub target_label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingFinishedPayload {
    pub path: String,
    pub format: RecordingFormat,
    pub duration_ms: u64,
    pub file_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingBorderRect {
    pub logical_x: f64,
    pub logical_y: f64,
    pub logical_width: f64,
    pub logical_height: f64,
    pub physical_x: i32,
    pub physical_y: i32,
    pub physical_width: u32,
    pub physical_height: u32,
}

pub fn normalize_fps_for_format(format: RecordingFormat, requested: u32) -> u32 {
    match format {
        RecordingFormat::Gif => match requested {
            10 | 15 => requested,
            _ => 15,
        },
        RecordingFormat::Mp4 | RecordingFormat::Mp4H265 | RecordingFormat::Webm => {
            match requested {
                30 | 60 => requested,
                _ => 30,
            }
        }
    }
}

pub fn fit_frame_to_size(frame: &RgbaImage, target_w: u32, target_h: u32) -> RgbaImage {
    if frame.width() == target_w && frame.height() == target_h {
        return frame.clone();
    }
    let mut canvas = RgbaImage::from_pixel(target_w, target_h, Rgba([0, 0, 0, 255]));
    let copy_w = frame.width().min(target_w);
    let copy_h = frame.height().min(target_h);
    for y in 0..copy_h {
        for x in 0..copy_w {
            canvas.put_pixel(x, y, *frame.get_pixel(x, y));
        }
    }
    canvas
}

pub fn draw_cursor_overlay(frame: &mut RgbaImage, rel_x: i32, rel_y: i32) {
    // Simple 12x16 arrow cursor with dark fill and white outline for cross-platform visibility.
    const SHAPE: [&str; 14] = [
        "W...........",
        "WW..........",
        "WBW.........",
        "WBBW........",
        "WBBBW.......",
        "WBBBBW......",
        "WBBBBBW.....",
        "WBBBBBBW....",
        "WBBBBBBBW...",
        "WBBBBWWWW...",
        "WBBWBBW.....",
        "WBW.WBBW....",
        "WW...WBBW...",
        "W.....WW....",
    ];
    for (dy, row) in SHAPE.iter().enumerate() {
        let py = rel_y + dy as i32;
        if py < 0 || py >= frame.height() as i32 {
            continue;
        }
        for (dx, ch) in row.chars().enumerate() {
            if ch == '.' {
                continue;
            }
            let px = rel_x + dx as i32;
            if px < 0 || px >= frame.width() as i32 {
                continue;
            }
            let color = if ch == 'W' {
                Rgba([255, 255, 255, 255])
            } else {
                Rgba([17, 19, 23, 255])
            };
            frame.put_pixel(px as u32, py as u32, color);
        }
    }
}

pub fn frames_to_emit_for_elapsed(
    active_elapsed: Duration,
    fps: u32,
    recorded_frames: u64,
) -> u64 {
    let target = ((active_elapsed.as_secs_f64() * f64::from(fps.max(1))).floor() as u64).max(1);
    target.saturating_sub(recorded_frames).clamp(1, 30)
}

pub fn resolve_recording_output_path(
    base_dir: &Path,
    template: &str,
    format: RecordingFormat,
    source_name: &str,
    seq: u64,
) -> PathBuf {
    let now = Local::now();
    let ms_str = format!("{:03}", now.timestamp_subsec_millis() % 1000);
    let stem = render_filename_template(
        template,
        source_name,
        seq,
        &now.format("%Y%m%d").to_string(),
        &now.format("%H%M%S").to_string(),
        &ms_str,
    );
    let ext = format.extension();
    let initial = base_dir.join(format!("{stem}.{ext}"));
    if !initial.exists() {
        return initial;
    }
    for suffix in 1..1000 {
        let candidate = base_dir.join(format!("{stem}-{suffix}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    base_dir.join(format!("{stem}-{}.{}", now.timestamp_millis(), ext))
}

struct ActiveRecording {
    paused: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    elapsed_ms: Arc<AtomicU64>,
    format: RecordingFormat,
    audio_mode: AudioMode,
    target_label: String,
    worker: Option<JoinHandle<Result<Option<RecordingFinishedPayload>, String>>>,
}

#[derive(Default)]
pub struct RecordingState {
    active: Mutex<Option<ActiveRecording>>,
    pub last_finished: Mutex<Option<RecordingFinishedPayload>>,
}

pub struct RecordingStartContext {
    pub ffmpeg_custom_path: Option<String>,
    pub output_dir: PathBuf,
    pub filename_template: String,
    pub save_seq: u64,
    pub cache_dir: PathBuf,
    pub cursor_physical: Option<(f64, f64)>,
}

impl RecordingState {
    pub fn is_active(&self) -> bool {
        self.active
            .lock()
            .expect("recording state lock poisoned")
            .is_some()
    }

    pub fn snapshot(&self) -> RecordingStatusSnapshot {
        let guard = self.active.lock().expect("recording state lock poisoned");
        match guard.as_ref() {
            Some(rec) => RecordingStatusSnapshot {
                active: true,
                paused: rec.paused.load(Ordering::Relaxed),
                muted: false,
                elapsed_ms: rec.elapsed_ms.load(Ordering::Relaxed),
                format: rec.format,
                audio_mode: rec.audio_mode,
                target_label: rec.target_label.clone(),
            },
            None => RecordingStatusSnapshot {
                active: false,
                paused: false,
                muted: false,
                elapsed_ms: 0,
                format: RecordingFormat::Mp4,
                audio_mode: AudioMode::None,
                target_label: String::new(),
            },
        }
    }

    pub fn toggle_pause(&self) -> Result<RecordingStatusSnapshot, String> {
        {
            let guard = self.active.lock().expect("recording state lock poisoned");
            let rec = guard
                .as_ref()
                .ok_or_else(|| "No active recording session".to_string())?;
            let prev = rec.paused.load(Ordering::Relaxed);
            rec.paused.store(!prev, Ordering::Relaxed);
        }
        Ok(self.snapshot())
    }

    pub fn finish(&self) -> Result<Option<RecordingFinishedPayload>, String> {
        let mut active = {
            let mut guard = self.active.lock().expect("recording state lock poisoned");
            guard
                .take()
                .ok_or_else(|| "No active recording session".to_string())?
        };
        active.stop_flag.store(true, Ordering::SeqCst);

        let result = match active.worker.take() {
            Some(handle) => handle
                .join()
                .map_err(|_| "Recording worker thread panicked".to_string())??,
            None => None,
        };
        if let Some(ref payload) = result {
            *self
                .last_finished
                .lock()
                .expect("last_finished lock poisoned") = Some(payload.clone());
        }
        Ok(result)
    }

    pub fn start<F, C>(
        &self,
        request: RecordingStartRequest,
        ctx: RecordingStartContext,
        get_cursor: C,
        on_tick: F,
    ) -> Result<(RecordingStatusSnapshot, Option<RecordingBorderRect>), String>
    where
        F: Fn(RecordingStatusSnapshot) + Send + 'static,
        C: Fn() -> Option<(f64, f64)> + Send + 'static,
    {
        if self.is_active() {
            return Err("A screen recording is already in progress".to_string());
        }

        let ff_status = locate_ffmpeg(ctx.ffmpeg_custom_path.as_deref());
        if !ff_status.found {
            return Err(ff_status
                .problem
                .unwrap_or_else(|| "FFmpeg not found".to_string()));
        }
        let ffmpeg_path = PathBuf::from(
            ff_status
                .path
                .ok_or_else(|| "FFmpeg path unavailable".to_string())?,
        );
        let capabilities = ff_status.capabilities;
        let fps = normalize_fps_for_format(request.format, request.fps);
        let effective_audio = if request.format == RecordingFormat::Gif {
            AudioMode::None
        } else {
            request.audio_mode
        };

        let initial = capture_initial_target_frame(&request.target, ctx.cursor_physical)?;
        let initial_frame = initial.frame;
        let source_name = initial.source_name;
        let border_rect = initial.border_rect;
        let capture_origin_px = initial.capture_origin_px;
        let resolved_target = initial.resolved_target;
        let width = initial_frame.width();
        let height = initial_frame.height();

        fs::create_dir_all(&ctx.output_dir).map_err(|err| {
            format!(
                "Failed to create recording folder {}: {err}",
                ctx.output_dir.display()
            )
        })?;
        let work_dir = ctx.cache_dir.join("recording");
        fs::create_dir_all(&work_dir).map_err(|err| {
            format!(
                "Failed to create recording temp dir {}: {err}",
                work_dir.display()
            )
        })?;

        let final_path = resolve_recording_output_path(
            &ctx.output_dir,
            &ctx.filename_template,
            request.format,
            &source_name,
            ctx.save_seq,
        );
        let stamp = Local::now().timestamp_millis();
        let temp_video_ext = if request.format == RecordingFormat::Webm {
            "webm"
        } else {
            "mp4"
        };
        let temp_video_path = work_dir.join(format!("rec-{stamp}.{temp_video_ext}"));
        let temp_wav_path = work_dir.join(format!("rec-{stamp}.wav"));

        let paused = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let elapsed_ms = Arc::new(AtomicU64::new(0));

        let audio_handle = if effective_audio != AudioMode::None {
            Some(AudioRecorderHandle::start(
                temp_wav_path.clone(),
                effective_audio,
                request.mic_device.as_deref(),
                Arc::clone(&paused),
                Arc::new(AtomicBool::new(false)),
            )?)
        } else {
            None
        };

        let mut ffmpeg_child = match spawn_video_pipe_encoder(
            &ffmpeg_path,
            &capabilities,
            width,
            height,
            fps,
            request.format,
            &temp_video_path,
        ) {
            Ok(child) => child,
            Err(err) => {
                drop(audio_handle);
                let _ = fs::remove_file(&temp_wav_path);
                return Err(err);
            }
        };

        let paused_w = Arc::clone(&paused);
        let stop_w = Arc::clone(&stop_flag);
        let elapsed_w = Arc::clone(&elapsed_ms);
        let target_clone = resolved_target;
        let format = request.format;
        let show_cursor = request.show_cursor;
        let target_label = source_name.clone();
        let target_label_w = source_name;

        let worker = thread::spawn(move || -> Result<Option<RecordingFinishedPayload>, String> {
            let frame_interval = Duration::from_secs_f64(1.0 / f64::from(fps));
            let mut last_tick_emit = Instant::now();
            let mut last_step = Instant::now();
            let mut active_elapsed = Duration::ZERO;
            let mut recorded_frames: u64 = 0;

            {
                let mut stdin = ffmpeg_child
                    .stdin
                    .take()
                    .ok_or_else(|| "FFmpeg stdin pipe unavailable".to_string())?;
                let mut current_frame = initial_frame;
                let mut cached_monitor = resolve_cached_monitor(&target_clone);

                while !stop_w.load(Ordering::Relaxed) {
                    let loop_start = Instant::now();
                    let is_paused = paused_w.load(Ordering::Relaxed);
                    let step_delta = loop_start.saturating_duration_since(last_step);
                    last_step = loop_start;

                    if !is_paused {
                        active_elapsed = active_elapsed.saturating_add(step_delta);
                        if let Ok(next) =
                            grab_target_frame(&target_clone, &mut cached_monitor, width, height)
                        {
                            current_frame = next;
                        }
                        let after_grab = Instant::now();
                        active_elapsed = active_elapsed
                            .saturating_add(after_grab.saturating_duration_since(loop_start));
                        last_step = after_grab;

                        let cursor_rel = if show_cursor {
                            get_cursor().zip(capture_origin_px).map(|((cx, cy), (ox, oy))| {
                                (cx.round() as i32 - ox, cy.round() as i32 - oy)
                            })
                        } else {
                            None
                        };

                        let cursor_frame = cursor_rel.map(|(rx, ry)| {
                            let mut cloned = current_frame.clone();
                            draw_cursor_overlay(&mut cloned, rx, ry);
                            cloned
                        });
                        let raw: &[u8] = match cursor_frame.as_ref() {
                            Some(frame) => frame.as_raw(),
                            None => current_frame.as_raw(),
                        };

                        let count = frames_to_emit_for_elapsed(active_elapsed, fps, recorded_frames);
                        let mut pipe_broken = false;
                        for _ in 0..count {
                            if stdin.write_all(raw).is_err() {
                                pipe_broken = true;
                                break;
                            }
                            recorded_frames += 1;
                        }
                        if pipe_broken {
                            break;
                        }
                        elapsed_w.store(active_elapsed.as_millis() as u64, Ordering::Relaxed);
                    }

                    if last_tick_emit.elapsed() >= Duration::from_millis(200) {
                        last_tick_emit = Instant::now();
                        on_tick(RecordingStatusSnapshot {
                            active: true,
                            paused: is_paused,
                            muted: false,
                            elapsed_ms: elapsed_w.load(Ordering::Relaxed),
                            format,
                            audio_mode: effective_audio,
                            target_label: target_label_w.clone(),
                        });
                    }

                    let spent = loop_start.elapsed();
                    if spent < frame_interval {
                        thread::sleep(frame_interval - spent);
                    }
                }
            }

            let ff_out = ffmpeg_child
                .wait_with_output()
                .map_err(|err| format!("Failed waiting for FFmpeg: {err}"))?;

            let audio_result = if let Some(handle) = audio_handle {
                Some(handle.stop()?)
            } else {
                None
            };

            if !ff_out.status.success() {
                let _ = fs::remove_file(&temp_video_path);
                let _ = fs::remove_file(&temp_wav_path);
                return Err(format!(
                    "FFmpeg encoding failed: {}",
                    String::from_utf8_lossy(&ff_out.stderr)
                ));
            }

            match format {
                RecordingFormat::Gif => {
                    convert_video_to_gif(&ffmpeg_path, &temp_video_path, &final_path, fps)?;
                    let _ = fs::remove_file(&temp_video_path);
                }
                RecordingFormat::Mp4 | RecordingFormat::Mp4H265 | RecordingFormat::Webm => {
                    let has_audio_data = audio_result
                        .as_ref()
                        .is_some_and(|(_, bytes)| *bytes > 0);
                    if has_audio_data {
                        mux_video_and_audio(
                            &ffmpeg_path,
                            &capabilities,
                            &temp_video_path,
                            &temp_wav_path,
                            &final_path,
                            format,
                        )?;
                        let _ = fs::remove_file(&temp_video_path);
                    } else if fs::rename(&temp_video_path, &final_path).is_err() {
                        fs::copy(&temp_video_path, &final_path).map_err(|err| {
                            format!("Failed to move recording to {}: {err}", final_path.display())
                        })?;
                        let _ = fs::remove_file(&temp_video_path);
                    }
                }
            }
            let _ = fs::remove_file(&temp_wav_path);

            let file_size_bytes = fs::metadata(&final_path).map(|m| m.len()).unwrap_or(0);
            Ok(Some(RecordingFinishedPayload {
                path: final_path.display().to_string(),
                format,
                duration_ms: elapsed_w.load(Ordering::Relaxed),
                file_size_bytes,
            }))
        });

        let snapshot = RecordingStatusSnapshot {
            active: true,
            paused: false,
            muted: false,
            elapsed_ms: 0,
            format,
            audio_mode: effective_audio,
            target_label: target_label.clone(),
        };

        *self.active.lock().expect("recording state lock poisoned") = Some(ActiveRecording {
            paused,
            stop_flag,
            elapsed_ms,
            format,
            audio_mode: effective_audio,
            target_label,
            worker: Some(worker),
        });

        Ok((snapshot, border_rect))
    }
}

fn find_monitor(monitor_id: Option<u32>, cursor_physical: Option<(f64, f64)>) -> Result<Monitor, String> {
    let monitors = Monitor::all().map_err(|err| format!("Failed to list monitors: {err}"))?;
    if monitors.is_empty() {
        return Err("No active monitors found".to_string());
    }
    if let Some(target_id) = monitor_id
        && let Some(found) = monitors.iter().find(|m| m.id().ok() == Some(target_id))
    {
        return Ok(found.clone());
    }
    if let Some((cx, cy)) = cursor_physical {
        for monitor in &monitors {
            let Ok(x) = monitor.x() else { continue };
            let Ok(y) = monitor.y() else { continue };
            let Ok(w) = monitor.width() else { continue };
            let Ok(h) = monitor.height() else { continue };
            let scale = if cfg!(target_os = "macos") {
                f64::from(monitor.scale_factor().unwrap_or(1.0).max(1.0))
            } else {
                1.0
            };
            let min_x = f64::from(x) * scale;
            let min_y = f64::from(y) * scale;
            if cx >= min_x
                && cx < min_x + f64::from(w) * scale
                && cy >= min_y
                && cy < min_y + f64::from(h) * scale
            {
                return Ok(monitor.clone());
            }
        }
    }
    if let Some(primary) = monitors.iter().find(|m| m.is_primary().unwrap_or(false)) {
        return Ok(primary.clone());
    }
    Ok(monitors[0].clone())
}

struct InitialTargetCapture {
    frame: RgbaImage,
    source_name: String,
    border_rect: Option<RecordingBorderRect>,
    capture_origin_px: Option<(i32, i32)>,
    resolved_target: RecordingTarget,
}

fn pin_fullscreen_target_monitor(
    target: &RecordingTarget,
    resolved_monitor_id: Option<u32>,
) -> RecordingTarget {
    match target {
        RecordingTarget::Fullscreen { monitor_id } => RecordingTarget::Fullscreen {
            monitor_id: resolved_monitor_id.or(*monitor_id),
        },
        other => other.clone(),
    }
}

fn capture_initial_target_frame(
    target: &RecordingTarget,
    cursor_physical: Option<(f64, f64)>,
) -> Result<InitialTargetCapture, String> {
    match target {
        RecordingTarget::Fullscreen { monitor_id } => {
            let monitor = find_monitor(*monitor_id, cursor_physical)?;
            let resolved_id = monitor.id().ok().or(*monitor_id);
            let name = monitor
                .friendly_name()
                .or_else(|_| monitor.name())
                .unwrap_or_else(|_| "Monitor".to_string());
            let frame = monitor
                .capture_image()
                .map_err(|err| format!("Failed to capture monitor: {err}"))?;
            let scale = if cfg!(target_os = "macos") {
                f64::from(monitor.scale_factor().unwrap_or(1.0).max(1.0))
            } else {
                1.0
            };
            let ox = (f64::from(monitor.x().unwrap_or(0)) * scale).round() as i32;
            let oy = (f64::from(monitor.y().unwrap_or(0)) * scale).round() as i32;
            Ok(InitialTargetCapture {
                frame,
                source_name: name,
                border_rect: None,
                capture_origin_px: Some((ox, oy)),
                resolved_target: pin_fullscreen_target_monitor(target, resolved_id),
            })
        }
        RecordingTarget::Region {
            monitor_id,
            pixel_x,
            pixel_y,
            pixel_width,
            pixel_height,
        } => {
            let monitor = find_monitor(Some(*monitor_id), cursor_physical)?;
            let name = monitor
                .friendly_name()
                .or_else(|_| monitor.name())
                .unwrap_or_else(|_| "Region".to_string());
            let full = monitor
                .capture_image()
                .map_err(|err| format!("Failed to capture monitor: {err}"))?;
            let cropped = crop_rgba_clamped(&full, *pixel_x, *pixel_y, *pixel_width, *pixel_height)?;

            let raw_w = monitor.width().unwrap_or(full.width()).max(1);
            let raw_h = monitor.height().unwrap_or(full.height()).max(1);
            let scale_x = f64::from(full.width()) / f64::from(raw_w);
            let scale_y = f64::from(full.height()) / f64::from(raw_h);
            let raw_x = f64::from(monitor.x().unwrap_or(0));
            let raw_y = f64::from(monitor.y().unwrap_or(0));

            let (logical_x, logical_y, logical_w, logical_h) = if cfg!(target_os = "macos") {
                (
                    raw_x + f64::from(*pixel_x) / scale_x,
                    raw_y + f64::from(*pixel_y) / scale_y,
                    f64::from(cropped.width()) / scale_x,
                    f64::from(cropped.height()) / scale_y,
                )
            } else {
                let sf = f64::from(monitor.scale_factor().unwrap_or(1.0).max(1.0));
                (
                    (raw_x + f64::from(*pixel_x)) / sf,
                    (raw_y + f64::from(*pixel_y)) / sf,
                    f64::from(cropped.width()) / sf,
                    f64::from(cropped.height()) / sf,
                )
            };

            let ox = (raw_x * if cfg!(target_os = "macos") { scale_x } else { 1.0 }).round() as i32
                + *pixel_x as i32;
            let oy = (raw_y * if cfg!(target_os = "macos") { scale_y } else { 1.0 }).round() as i32
                + *pixel_y as i32;

            let border = RecordingBorderRect {
                logical_x,
                logical_y,
                logical_width: logical_w,
                logical_height: logical_h,
                physical_x: ox,
                physical_y: oy,
                physical_width: cropped.width(),
                physical_height: cropped.height(),
            };
            Ok(InitialTargetCapture {
                frame: cropped,
                source_name: name,
                border_rect: Some(border),
                capture_origin_px: Some((ox, oy)),
                resolved_target: target.clone(),
            })
        }
        RecordingTarget::Window { window_id, title } => {
            let windows = Window::all().map_err(|err| format!("Failed to list windows: {err}"))?;
            let win = windows
                .into_iter()
                .find(|w| w.id().ok() == Some(*window_id))
                .ok_or_else(|| format!("Target window {window_id} was not found"))?;
            let frame = win
                .capture_image()
                .map_err(|err| format!("Failed to capture window: {err}"))?;
            let label = if title.trim().is_empty() {
                win.app_name().unwrap_or_else(|_| "Window".to_string())
            } else {
                title.clone()
            };
            Ok(InitialTargetCapture {
                frame,
                source_name: label,
                border_rect: None,
                capture_origin_px: None,
                resolved_target: target.clone(),
            })
        }
    }
}

fn resolve_cached_monitor(target: &RecordingTarget) -> Option<Monitor> {
    match target {
        RecordingTarget::Fullscreen { monitor_id } => find_monitor(*monitor_id, None).ok(),
        RecordingTarget::Region { monitor_id, .. } => find_monitor(Some(*monitor_id), None).ok(),
        RecordingTarget::Window { .. } => None,
    }
}

fn capture_with_cached_monitor(
    monitor_id: Option<u32>,
    cached: &mut Option<Monitor>,
) -> Result<RgbaImage, String> {
    if let Some(monitor) = cached.as_ref()
        && let Ok(img) = monitor.capture_image()
    {
        return Ok(img);
    }
    let fresh = find_monitor(monitor_id, None)?;
    let img = fresh.capture_image().map_err(|err| err.to_string())?;
    *cached = Some(fresh);
    Ok(img)
}

fn grab_target_frame(
    target: &RecordingTarget,
    cached_monitor: &mut Option<Monitor>,
    expected_w: u32,
    expected_h: u32,
) -> Result<RgbaImage, String> {
    match target {
        RecordingTarget::Fullscreen { monitor_id } => {
            let img = capture_with_cached_monitor(*monitor_id, cached_monitor)?;
            Ok(fit_frame_to_size(&img, expected_w, expected_h))
        }
        RecordingTarget::Region {
            monitor_id,
            pixel_x,
            pixel_y,
            pixel_width,
            pixel_height,
        } => {
            let full = capture_with_cached_monitor(Some(*monitor_id), cached_monitor)?;
            let cropped = crop_rgba_clamped(&full, *pixel_x, *pixel_y, *pixel_width, *pixel_height)?;
            Ok(fit_frame_to_size(&cropped, expected_w, expected_h))
        }
        RecordingTarget::Window { window_id, .. } => {
            let windows = Window::all().map_err(|err| err.to_string())?;
            let win = windows
                .into_iter()
                .find(|w| w.id().ok() == Some(*window_id))
                .ok_or_else(|| "Target window closed".to_string())?;
            let img = win.capture_image().map_err(|err| err.to_string())?;
            Ok(fit_frame_to_size(&img, expected_w, expected_h))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_fps_clamps_to_format_presets() {
        assert_eq!(normalize_fps_for_format(RecordingFormat::Mp4, 60), 60);
        assert_eq!(normalize_fps_for_format(RecordingFormat::Mp4, 15), 30);
        assert_eq!(normalize_fps_for_format(RecordingFormat::Mp4H265, 60), 60);
        assert_eq!(normalize_fps_for_format(RecordingFormat::Mp4H265, 15), 30);
        assert_eq!(normalize_fps_for_format(RecordingFormat::Webm, 30), 30);
        assert_eq!(normalize_fps_for_format(RecordingFormat::Gif, 10), 10);
        assert_eq!(normalize_fps_for_format(RecordingFormat::Gif, 60), 15);
    }

    #[test]
    fn draw_cursor_overlay_paints_cursor_pixels_within_bounds() {
        let mut frame = RgbaImage::from_pixel(32, 32, Rgba([50, 50, 50, 255]));
        draw_cursor_overlay(&mut frame, 4, 4);
        assert_eq!(*frame.get_pixel(4, 4), Rgba([255, 255, 255, 255]));
        assert_eq!(*frame.get_pixel(5, 6), Rgba([17, 19, 23, 255]));
    }

    #[test]
    fn fit_frame_pads_or_crops_without_panicking() {
        let small = RgbaImage::from_pixel(20, 10, Rgba([10, 20, 30, 255]));
        let padded = fit_frame_to_size(&small, 40, 30);
        assert_eq!(padded.dimensions(), (40, 30));
        assert_eq!(*padded.get_pixel(0, 0), Rgba([10, 20, 30, 255]));
        assert_eq!(*padded.get_pixel(39, 29), Rgba([0, 0, 0, 255]));
    }

    #[test]
    fn frames_to_emit_keeps_wallclock_cfr_sync() {
        assert_eq!(frames_to_emit_for_elapsed(Duration::from_millis(0), 30, 0), 1);
        assert_eq!(frames_to_emit_for_elapsed(Duration::from_millis(200), 30, 1), 5);
        assert_eq!(frames_to_emit_for_elapsed(Duration::from_secs(5), 30, 0), 30);
    }

    #[test]
    fn deserializes_camel_case_recording_targets() {
        let region: RecordingTarget = serde_json::from_str(
            r#"{"kind":"region","monitorId":1,"pixelX":10,"pixelY":20,"pixelWidth":300,"pixelHeight":200}"#,
        )
        .expect("region target");
        assert!(matches!(
            region,
            RecordingTarget::Region {
                monitor_id: 1,
                pixel_x: 10,
                pixel_y: 20,
                pixel_width: 300,
                pixel_height: 200
            }
        ));

        let win: RecordingTarget =
            serde_json::from_str(r#"{"kind":"window","windowId":42,"title":"App"}"#)
                .expect("window target");
        assert!(matches!(
            win,
            RecordingTarget::Window { window_id: 42, .. }
        ));
    }

    #[test]
    fn pins_fullscreen_target_to_initial_monitor_id() {
        let pinned = pin_fullscreen_target_monitor(
            &RecordingTarget::Fullscreen { monitor_id: None },
            Some(99),
        );
        assert!(matches!(
            pinned,
            RecordingTarget::Fullscreen {
                monitor_id: Some(99)
            }
        ));

        let fallback = pin_fullscreen_target_monitor(
            &RecordingTarget::Fullscreen {
                monitor_id: Some(7),
            },
            None,
        );
        assert!(matches!(
            fallback,
            RecordingTarget::Fullscreen {
                monitor_id: Some(7)
            }
        ));
    }
}
