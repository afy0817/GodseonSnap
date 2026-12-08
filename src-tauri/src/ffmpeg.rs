use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RecordingFormat {
    #[default]
    Mp4,
    Mp4H265,
    Gif,
    Webm,
}

impl RecordingFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 | Self::Mp4H265 => "mp4",
            Self::Gif => "gif",
            Self::Webm => "webm",
        }
    }
}

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegCapabilities {
    pub h264_encoder: Option<String>,
    pub h265_encoder: Option<String>,
    pub webm_encoder: Option<String>,
    pub has_aac: bool,
    pub has_opus: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegStatus {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub capabilities: FfmpegCapabilities,
    pub searched: Vec<String>,
    pub problem: Option<String>,
}

const H264_CANDIDATES: &[&str] = &[
    "libx264",
    "h264_videotoolbox",
    "h264_nvenc",
    "h264_qsv",
    "h264_amf",
    "h264_mf",
    "libopenh264",
];

const H265_CANDIDATES: &[&str] = &[
    "hevc_videotoolbox",
    "hevc_nvenc",
    "hevc_qsv",
    "hevc_amf",
    "hevc_mf",
    "libx265",
];

const WEBM_CANDIDATES: &[&str] = &["libvpx-vp9", "libvpx"];

type CapabilityCacheKey = (PathBuf, Option<SystemTime>);

static CAPABILITIES_CACHE: OnceLock<Mutex<HashMap<CapabilityCacheKey, FfmpegCapabilities>>> =
    OnceLock::new();

fn platform_h264_candidates() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["libx264", "h264_videotoolbox", "libopenh264"]
    } else if cfg!(windows) {
        &[
            "libx264",
            "h264_nvenc",
            "h264_qsv",
            "h264_amf",
            "h264_mf",
            "libopenh264",
        ]
    } else {
        &["libx264", "h264_nvenc", "h264_qsv", "h264_amf", "libopenh264"]
    }
}

fn platform_h265_candidates() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["hevc_videotoolbox", "libx265"]
    } else if cfg!(windows) {
        &["hevc_nvenc", "hevc_qsv", "hevc_amf", "hevc_mf", "libx265"]
    } else {
        &["hevc_nvenc", "hevc_qsv", "hevc_amf", "libx265"]
    }
}

fn encoder_pixel_format(encoder: &str) -> &'static str {
    if matches!(encoder, "hevc_qsv" | "hevc_mf" | "h264_qsv" | "h264_mf") {
        "nv12"
    } else {
        "yuv420p"
    }
}

pub fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

#[cfg(windows)]
fn collect_winget_ffmpeg_dirs(local_app_data: &Path) -> Vec<PathBuf> {
    let packages_dir = local_app_data.join("Microsoft").join("WinGet").join("Packages");
    let Ok(entries) = std::fs::read_dir(packages_dir) else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.contains("ffmpeg") {
            continue;
        }
        let pkg_dir = entry.path();
        let direct_bin = pkg_dir.join("bin");
        if direct_bin.is_dir() {
            dirs.push(direct_bin);
        }
        if let Ok(sub_entries) = std::fs::read_dir(&pkg_dir) {
            for sub in sub_entries.flatten() {
                let nested_bin = sub.path().join("bin");
                if nested_bin.is_dir() {
                    dirs.push(nested_bin);
                }
            }
        }
    }
    dirs.sort();
    dirs
}

pub fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    if cfg!(target_os = "macos") {
        dirs.push("/opt/homebrew/bin".into());
        dirs.push("/usr/local/bin".into());
        dirs.push("/opt/local/bin".into());
    } else if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let local_path = PathBuf::from(local);
            dirs.push(
                local_path
                    .join("Microsoft")
                    .join("WinGet")
                    .join("Links"),
            );
            #[cfg(windows)]
            dirs.extend(collect_winget_ffmpeg_dirs(&local_path));
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            dirs.push(PathBuf::from(home).join("scoop").join("shims"));
        }
        if let Some(data) = std::env::var_os("ProgramData") {
            dirs.push(PathBuf::from(data).join("chocolatey").join("bin"));
        }
        dirs.push(PathBuf::from(r"C:\ffmpeg\bin"));
        dirs.push(PathBuf::from(r"C:\Program Files\ffmpeg\bin"));
    } else {
        dirs.push("/usr/bin".into());
        dirs.push("/usr/local/bin".into());
        dirs.push("/snap/bin".into());
    }
    let mut seen = HashSet::new();
    dirs.retain(|dir| !dir.as_os_str().is_empty() && seen.insert(dir.clone()));
    dirs
}

fn resolve_custom(custom: &str) -> PathBuf {
    let p = PathBuf::from(custom.trim());
    if p.is_dir() {
        p.join(exe_name("ffmpeg"))
    } else {
        p
    }
}

#[cfg(windows)]
fn apply_no_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn apply_no_window(_cmd: &mut Command) {}

pub fn parse_version_line(stdout: &str) -> Option<String> {
    let first = stdout.lines().next()?;
    let token = first.split_whitespace().nth(2)?;
    Some(token.to_string())
}

fn parse_encoder_names(stdout: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(flags) = parts.next() else { continue };
        if flags.len() != 6 {
            continue;
        }
        let first_char = flags.chars().next().unwrap_or(' ');
        if first_char != 'V' && first_char != 'A' {
            continue;
        }
        if let Some(name) = parts.next() {
            names.insert(name.to_string());
        }
    }
    names
}

pub fn parse_encoders_output(stdout: &str) -> FfmpegCapabilities {
    let names = parse_encoder_names(stdout);

    let h264_encoder = H264_CANDIDATES
        .iter()
        .find(|&&name| names.contains(name))
        .map(|s| (*s).to_string());
    let h265_encoder = H265_CANDIDATES
        .iter()
        .find(|&&name| names.contains(name))
        .map(|s| (*s).to_string());
    let webm_encoder = WEBM_CANDIDATES
        .iter()
        .find(|&&name| names.contains(name))
        .map(|s| (*s).to_string());

    FfmpegCapabilities {
        h264_encoder,
        h265_encoder,
        webm_encoder,
        has_aac: names.contains("aac"),
        has_opus: names.contains("libopus"),
    }
}

fn append_h264_encoder_args(args: &mut Vec<String>, encoder: &str, is_gif_intermediate: bool) {
    args.extend(["-c:v".to_string(), encoder.to_string()]);
    match encoder {
        "libx264" => {
            args.extend([
                "-preset".to_string(),
                "veryfast".to_string(),
                "-crf".to_string(),
                if is_gif_intermediate {
                    "18".to_string()
                } else {
                    "23".to_string()
                },
            ]);
        }
        "h264_nvenc" => {
            args.extend([
                "-preset".to_string(),
                "p4".to_string(),
                "-rc".to_string(),
                "vbr".to_string(),
                "-cq".to_string(),
                if is_gif_intermediate {
                    "18".to_string()
                } else {
                    "23".to_string()
                },
                "-b:v".to_string(),
                "0".to_string(),
            ]);
        }
        "h264_qsv" => {
            args.extend([
                "-preset".to_string(),
                "veryfast".to_string(),
                "-global_quality".to_string(),
                if is_gif_intermediate {
                    "18".to_string()
                } else {
                    "23".to_string()
                },
            ]);
        }
        "h264_amf" => {
            let qp = if is_gif_intermediate { "18" } else { "23" };
            args.extend([
                "-quality".to_string(),
                "speed".to_string(),
                "-rc".to_string(),
                "cqp".to_string(),
                "-qp_i".to_string(),
                qp.to_string(),
                "-qp_p".to_string(),
                qp.to_string(),
            ]);
        }
        "h264_mf" => {
            args.extend([
                "-rate_control".to_string(),
                "quality".to_string(),
                "-quality".to_string(),
                "75".to_string(),
            ]);
        }
        _ => {}
    }
}

fn append_h265_encoder_args(args: &mut Vec<String>, encoder: &str) {
    args.extend(["-c:v".to_string(), encoder.to_string()]);
    match encoder {
        "hevc_videotoolbox" => {
            args.extend([
                "-q:v".to_string(),
                "65".to_string(),
                "-realtime".to_string(),
                "1".to_string(),
            ]);
        }
        "hevc_nvenc" => {
            args.extend([
                "-preset".to_string(),
                "p4".to_string(),
                "-rc".to_string(),
                "vbr".to_string(),
                "-cq".to_string(),
                "26".to_string(),
                "-b:v".to_string(),
                "0".to_string(),
            ]);
        }
        "hevc_qsv" => {
            args.extend([
                "-preset".to_string(),
                "veryfast".to_string(),
                "-global_quality".to_string(),
                "26".to_string(),
            ]);
        }
        "hevc_amf" => {
            args.extend([
                "-quality".to_string(),
                "speed".to_string(),
                "-rc".to_string(),
                "cqp".to_string(),
                "-qp_i".to_string(),
                "26".to_string(),
                "-qp_p".to_string(),
                "26".to_string(),
            ]);
        }
        "hevc_mf" => {
            args.extend([
                "-rate_control".to_string(),
                "quality".to_string(),
                "-quality".to_string(),
                "75".to_string(),
            ]);
        }
        "libx265" => {
            args.extend([
                "-preset".to_string(),
                "ultrafast".to_string(),
                "-crf".to_string(),
                "26".to_string(),
            ]);
        }
        _ => {}
    }
}

fn probe_encoder_usable(ffmpeg_path: &Path, encoder: &str, is_h265: bool) -> bool {
    const PROBE_SIZE: u32 = 256;
    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-f".to_string(),
        "rawvideo".to_string(),
        "-pixel_format".to_string(),
        "rgba".to_string(),
        "-video_size".to_string(),
        format!("{PROBE_SIZE}x{PROBE_SIZE}"),
        "-framerate".to_string(),
        "30".to_string(),
        "-i".to_string(),
        "pipe:0".to_string(),
        "-frames:v".to_string(),
        "1".to_string(),
    ];
    if is_h265 {
        append_h265_encoder_args(&mut args, encoder);
    } else {
        append_h264_encoder_args(&mut args, encoder, false);
    }
    args.extend([
        "-pix_fmt".to_string(),
        encoder_pixel_format(encoder).to_string(),
        "-f".to_string(),
        "null".to_string(),
        "-".to_string(),
    ]);

    let mut cmd = Command::new(ffmpeg_path);
    cmd.args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    apply_no_window(&mut cmd);

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let frame = vec![0u8; (PROBE_SIZE * PROBE_SIZE * 4) as usize];
        let _ = stdin.write_all(&frame);
    }
    child.wait().map(|status| status.success()).unwrap_or(false)
}

fn detect_capabilities(ffmpeg_path: &Path) -> FfmpegCapabilities {
    let mtime = std::fs::metadata(ffmpeg_path)
        .ok()
        .and_then(|meta| meta.modified().ok());
    let cache_key = (ffmpeg_path.to_path_buf(), mtime);
    let cache = CAPABILITIES_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(cached) = cache
        .lock()
        .expect("ffmpeg capabilities cache poisoned")
        .get(&cache_key)
        .cloned()
    {
        return cached;
    }

    let mut enc_cmd = Command::new(ffmpeg_path);
    enc_cmd.args(["-hide_banner", "-encoders"]);
    apply_no_window(&mut enc_cmd);
    let capabilities = enc_cmd
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let names = parse_encoder_names(&stdout);
            let mut caps = parse_encoders_output(&stdout);
            caps.h264_encoder = platform_h264_candidates()
                .iter()
                .copied()
                .find(|&encoder| {
                    names.contains(encoder)
                        && (matches!(encoder, "libx264" | "libopenh264")
                            || probe_encoder_usable(ffmpeg_path, encoder, false))
                })
                .map(str::to_string);
            caps.h265_encoder = platform_h265_candidates()
                .iter()
                .copied()
                .find(|&encoder| {
                    names.contains(encoder)
                        && (encoder == "libx265" || probe_encoder_usable(ffmpeg_path, encoder, true))
                })
                .map(str::to_string);
            caps
        })
        .unwrap_or_default();

    cache
        .lock()
        .expect("ffmpeg capabilities cache poisoned")
        .insert(cache_key, capabilities.clone());
    capabilities
}

pub fn locate_ffmpeg(custom_path: Option<&str>) -> FfmpegStatus {
    let mut searched = Vec::new();
    let mut candidates = Vec::new();

    if let Some(custom) = custom_path.filter(|value| !value.trim().is_empty()) {
        let path = resolve_custom(custom);
        searched.push(path.display().to_string());
        candidates.push(path);
    }
    for dir in candidate_dirs() {
        searched.push(dir.display().to_string());
        candidates.push(dir.join(exe_name("ffmpeg")));
    }

    let Some(ffmpeg_path) = candidates.into_iter().find(|path| path.is_file()) else {
        return FfmpegStatus {
            found: false,
            path: None,
            version: None,
            capabilities: FfmpegCapabilities::default(),
            searched,
            problem: Some(
                "FFmpeg was not found. Install FFmpeg or set its path in Settings to enable screen recording."
                    .to_string(),
            ),
        };
    };

    let mut version_cmd = Command::new(&ffmpeg_path);
    version_cmd.arg("-version");
    apply_no_window(&mut version_cmd);
    let version_out = match version_cmd.output() {
        Ok(out) if out.status.success() => out,
        Ok(out) => {
            return FfmpegStatus {
                found: false,
                path: Some(ffmpeg_path.display().to_string()),
                version: None,
                capabilities: FfmpegCapabilities::default(),
                searched,
                problem: Some(format!("FFmpeg exited with status {}", out.status)),
            };
        }
        Err(err) => {
            return FfmpegStatus {
                found: false,
                path: Some(ffmpeg_path.display().to_string()),
                version: None,
                capabilities: FfmpegCapabilities::default(),
                searched,
                problem: Some(format!("Failed to execute FFmpeg: {err}")),
            };
        }
    };

    let version = parse_version_line(&String::from_utf8_lossy(&version_out.stdout));
    let capabilities = detect_capabilities(&ffmpeg_path);

    FfmpegStatus {
        found: true,
        path: Some(ffmpeg_path.display().to_string()),
        version,
        capabilities,
        searched,
        problem: None,
    }
}

fn build_video_pipe_args_without_output(
    capabilities: &FfmpegCapabilities,
    width: u32,
    height: u32,
    fps: u32,
    format: RecordingFormat,
) -> Result<Vec<String>, String> {
    let mut args = vec![
        "-y".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-f".to_string(),
        "rawvideo".to_string(),
        "-pixel_format".to_string(),
        "rgba".to_string(),
        "-video_size".to_string(),
        format!("{width}x{height}"),
        "-framerate".to_string(),
        fps.to_string(),
        "-i".to_string(),
        "pipe:0".to_string(),
        "-vf".to_string(),
        "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_string(),
    ];

    match format {
        RecordingFormat::Mp4 | RecordingFormat::Gif => {
            let encoder = capabilities
                .h264_encoder
                .as_deref()
                .ok_or_else(|| "Installed FFmpeg does not have an H.264 encoder".to_string())?;
            append_h264_encoder_args(&mut args, encoder, format == RecordingFormat::Gif);
            args.extend([
                "-pix_fmt".to_string(),
                encoder_pixel_format(encoder).to_string(),
                "-movflags".to_string(),
                "+faststart".to_string(),
            ]);
        }
        RecordingFormat::Mp4H265 => {
            let encoder = capabilities
                .h265_encoder
                .as_deref()
                .ok_or_else(|| "Installed FFmpeg does not have a usable H.265 encoder".to_string())?;
            append_h265_encoder_args(&mut args, encoder);
            args.extend([
                "-tag:v".to_string(),
                "hvc1".to_string(),
                "-pix_fmt".to_string(),
                encoder_pixel_format(encoder).to_string(),
                "-movflags".to_string(),
                "+faststart".to_string(),
            ]);
        }
        RecordingFormat::Webm => {
            let encoder = capabilities
                .webm_encoder
                .as_deref()
                .ok_or_else(|| "Installed FFmpeg does not have a VP9/VP8 WebM encoder".to_string())?;
            args.extend(["-c:v".to_string(), encoder.to_string()]);
            if encoder == "libvpx-vp9" {
                args.extend([
                    "-deadline".to_string(),
                    "realtime".to_string(),
                    "-cpu-used".to_string(),
                    "6".to_string(),
                    "-crf".to_string(),
                    "32".to_string(),
                    "-b:v".to_string(),
                    "0".to_string(),
                ]);
            } else {
                args.extend(["-b:v".to_string(), "2M".to_string()]);
            }
            args.extend(["-pix_fmt".to_string(), "yuv420p".to_string()]);
        }
    }

    Ok(args)
}

#[cfg(test)]
pub fn build_video_pipe_args(
    capabilities: &FfmpegCapabilities,
    width: u32,
    height: u32,
    fps: u32,
    format: RecordingFormat,
    output_path: &Path,
) -> Result<Vec<String>, String> {
    let mut args = build_video_pipe_args_without_output(capabilities, width, height, fps, format)?;
    args.push(output_path.display().to_string());
    Ok(args)
}

pub fn spawn_video_pipe_encoder(
    ffmpeg_path: &Path,
    capabilities: &FfmpegCapabilities,
    width: u32,
    height: u32,
    fps: u32,
    format: RecordingFormat,
    output_path: &Path,
) -> Result<Child, String> {
    let args = build_video_pipe_args_without_output(capabilities, width, height, fps, format)?;
    let mut cmd = Command::new(ffmpeg_path);
    cmd.args(&args)
        .arg(output_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    apply_no_window(&mut cmd);
    cmd.spawn()
        .map_err(|err| format!("Failed to start FFmpeg encoder: {err}"))
}

pub fn convert_video_to_gif(
    ffmpeg_path: &Path,
    input_video: &Path,
    output_gif: &Path,
    fps: u32,
) -> Result<(), String> {
    let palette_path = input_video.with_extension("palette.png");
    let vf_palette = format!("fps={fps},palettegen=stats_mode=diff");
    let mut pass1 = Command::new(ffmpeg_path);
    pass1
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(input_video)
        .args(["-vf", &vf_palette])
        .arg(&palette_path);
    apply_no_window(&mut pass1);
    let out1 = pass1
        .output()
        .map_err(|err| format!("Failed to run GIF palette pass: {err}"))?;
    if !out1.status.success() {
        return Err(format!(
            "GIF palette generation failed: {}",
            String::from_utf8_lossy(&out1.stderr)
        ));
    }

    let filter = format!("fps={fps}[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=5");
    let mut pass2 = Command::new(ffmpeg_path);
    pass2
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(input_video)
        .arg("-i")
        .arg(&palette_path)
        .args(["-lavfi", &filter])
        .arg(output_gif);
    apply_no_window(&mut pass2);
    let out2 = pass2
        .output()
        .map_err(|err| format!("Failed to run GIF render pass: {err}"))?;
    let _ = std::fs::remove_file(&palette_path);

    if !out2.status.success() {
        return Err(format!(
            "GIF conversion failed: {}",
            String::from_utf8_lossy(&out2.stderr)
        ));
    }
    Ok(())
}

pub fn mux_video_and_audio(
    ffmpeg_path: &Path,
    capabilities: &FfmpegCapabilities,
    video_path: &Path,
    audio_wav_path: &Path,
    output_path: &Path,
    format: RecordingFormat,
) -> Result<(), String> {
    let audio_codec = match format {
        RecordingFormat::Mp4 | RecordingFormat::Mp4H265 => {
            if capabilities.has_aac {
                "aac"
            } else {
                return Err("Installed FFmpeg does not have an AAC audio encoder".to_string());
            }
        }
        RecordingFormat::Webm => {
            if capabilities.has_opus {
                "libopus"
            } else {
                "libvorbis"
            }
        }
        RecordingFormat::Gif => return Ok(()),
    };

    let mut cmd = Command::new(ffmpeg_path);
    cmd.args(["-y", "-loglevel", "error", "-i"])
        .arg(video_path)
        .arg("-i")
        .arg(audio_wav_path)
        .args([
            "-c:v",
            "copy",
            "-c:a",
            audio_codec,
            "-b:a",
            "128k",
            "-shortest",
        ]);
    if format == RecordingFormat::Mp4H265 {
        cmd.args(["-tag:v", "hvc1"]);
    }
    if matches!(format, RecordingFormat::Mp4 | RecordingFormat::Mp4H265) {
        cmd.args(["-movflags", "+faststart"]);
    }
    cmd.arg(output_path);
    apply_no_window(&mut cmd);

    let out = cmd
        .output()
        .map_err(|err| format!("Failed to mux audio and video: {err}"))?;
    if !out.status.success() {
        return Err(format!(
            "FFmpeg audio mux failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    #[test]
    fn parse_encoders_selects_preferred_codecs() {
        let sample = "\
 V..... libx264              H.264
 V..... h264_videotoolbox    Apple
 V..... libx265              H.265
 V..... hevc_videotoolbox    Apple HEVC
 V..... libvpx-vp9           VP9
 A..... aac                  AAC
 A..... libopus              Opus
";
        let caps = parse_encoders_output(sample);
        assert_eq!(caps.h264_encoder.as_deref(), Some("libx264"));
        assert_eq!(caps.h265_encoder.as_deref(), Some("hevc_videotoolbox"));
        assert_eq!(caps.webm_encoder.as_deref(), Some("libvpx-vp9"));
        assert!(caps.has_aac);
        assert!(caps.has_opus);

        let sw_only = " V..... libx265              H.265\n";
        let sw_caps = parse_encoders_output(sw_only);
        assert_eq!(sw_caps.h265_encoder.as_deref(), Some("libx265"));
    }

    #[test]
    fn mp4_h265_args_and_serialization_match_spec() {
        assert_eq!(RecordingFormat::Mp4H265.extension(), "mp4");
        assert_eq!(
            serde_json::to_string(&RecordingFormat::Mp4H265).expect("serialize"),
            "\"mp4_h265\""
        );
        assert_eq!(
            serde_json::from_str::<RecordingFormat>("\"mp4_h265\"").expect("deserialize"),
            RecordingFormat::Mp4H265
        );

        let vt_caps = FfmpegCapabilities {
            h265_encoder: Some("hevc_videotoolbox".to_string()),
            ..FfmpegCapabilities::default()
        };
        let vt_args = build_video_pipe_args(
            &vt_caps,
            1920,
            1080,
            60,
            RecordingFormat::Mp4H265,
            Path::new("out.mp4"),
        )
        .expect("vt args");
        assert!(vt_args.windows(2).any(|pair| pair == ["-c:v", "hevc_videotoolbox"]));
        assert!(vt_args.windows(2).any(|pair| pair == ["-tag:v", "hvc1"]));
        assert!(vt_args.windows(2).any(|pair| pair == ["-realtime", "1"]));

        let sw_caps = FfmpegCapabilities {
            h265_encoder: Some("libx265".to_string()),
            ..FfmpegCapabilities::default()
        };
        let sw_args = build_video_pipe_args(
            &sw_caps,
            1920,
            1080,
            30,
            RecordingFormat::Mp4H265,
            Path::new("out.mp4"),
        )
        .expect("sw args");
        assert!(sw_args.windows(2).any(|pair| pair == ["-c:v", "libx265"]));
        assert!(sw_args.windows(2).any(|pair| pair == ["-preset", "ultrafast"]));
        assert!(sw_args.windows(2).any(|pair| pair == ["-tag:v", "hvc1"]));

        let qsv_caps = FfmpegCapabilities {
            h265_encoder: Some("hevc_qsv".to_string()),
            ..FfmpegCapabilities::default()
        };
        let qsv_args = build_video_pipe_args(
            &qsv_caps,
            1920,
            1080,
            30,
            RecordingFormat::Mp4H265,
            Path::new("out.mp4"),
        )
        .expect("qsv args");
        assert!(qsv_args.windows(2).any(|pair| pair == ["-pix_fmt", "nv12"]));

        let nvenc_h264 = FfmpegCapabilities {
            h264_encoder: Some("h264_nvenc".to_string()),
            ..FfmpegCapabilities::default()
        };
        let nvenc_args = build_video_pipe_args(
            &nvenc_h264,
            1920,
            1080,
            30,
            RecordingFormat::Mp4,
            Path::new("out.mp4"),
        )
        .expect("nvenc h264 args");
        assert!(nvenc_args.windows(2).any(|pair| pair == ["-c:v", "h264_nvenc"]));
        assert!(nvenc_args.windows(2).any(|pair| pair == ["-cq", "23"]));
        assert!(nvenc_args.windows(2).any(|pair| pair == ["-pix_fmt", "yuv420p"]));
    }

    #[test]
    fn parse_version_extracts_release_token() {
        assert_eq!(
            parse_version_line("ffmpeg version 9.1 Copyright (c) 2000-2026").as_deref(),
            Some("9.1")
        );
    }

    #[test]
    fn encodes_real_mp4_gif_and_webm_when_ffmpeg_installed() {
        let status = locate_ffmpeg(None);
        if !status.found {
            return;
        }
        let ffmpeg_path = PathBuf::from(status.path.expect("ffmpeg path missing"));
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let tmp_dir = std::env::temp_dir().join(format!("godseon-snap-fftest-{nanos}"));
        std::fs::create_dir_all(&tmp_dir).expect("mkdir");

        let width = 128u32;
        let height = 96u32;
        let frame_count = 10u32;

        let write_frames = |format: RecordingFormat, out_path: &Path| {
            let mut child = spawn_video_pipe_encoder(
                &ffmpeg_path,
                &status.capabilities,
                width,
                height,
                10,
                format,
                out_path,
            )
            .expect("spawn ffmpeg");
            {
                let mut stdin = child.stdin.take().expect("stdin");
                for i in 0..frame_count {
                    let r = ((i * 25) % 255) as u8;
                    let b = 255 - r;
                    let mut frame = Vec::with_capacity((width * height * 4) as usize);
                    for _ in 0..(width * height) {
                        frame.extend_from_slice(&[r, 80, b, 255]);
                    }
                    stdin.write_all(&frame).expect("write frame");
                }
            }
            let out = child.wait_with_output().expect("wait ffmpeg");
            assert!(
                out.status.success(),
                "ffmpeg failed for {format:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };

        let mp4_path = tmp_dir.join("out.mp4");
        write_frames(RecordingFormat::Mp4, &mp4_path);
        let mp4_bytes = std::fs::read(&mp4_path).expect("read mp4");
        assert!(mp4_bytes.len() > 256);
        assert_eq!(&mp4_bytes[4..8], b"ftyp");

        if status.capabilities.h265_encoder.is_some() {
            let h265_path = tmp_dir.join("out-h265.mp4");
            write_frames(RecordingFormat::Mp4H265, &h265_path);
            let h265_bytes = std::fs::read(&h265_path).expect("read h265 mp4");
            assert!(h265_bytes.len() > 256);
            assert_eq!(&h265_bytes[4..8], b"ftyp");
            assert!(
                h265_bytes.windows(4).any(|chunk| chunk == b"hvc1"),
                "expected hvc1 sample entry tag in H.265 MP4"
            );

            if status.capabilities.has_aac {
                let wav_path = tmp_dir.join("silence.wav");
                let pcm_bytes = vec![0u8; 48_000 * 4];
                {
                    let mut wav = std::fs::File::create(&wav_path).expect("create wav");
                    crate::audio::write_wav_header(&mut wav, pcm_bytes.len() as u32)
                        .expect("wav header");
                    wav.write_all(&pcm_bytes).expect("wav pcm");
                }
                let muxed_path = tmp_dir.join("out-h265-muxed.mp4");
                mux_video_and_audio(
                    &ffmpeg_path,
                    &status.capabilities,
                    &h265_path,
                    &wav_path,
                    &muxed_path,
                    RecordingFormat::Mp4H265,
                )
                .expect("mux h265 + aac");
                let muxed_bytes = std::fs::read(&muxed_path).expect("read muxed h265");
                assert_eq!(&muxed_bytes[4..8], b"ftyp");
                assert!(
                    muxed_bytes.windows(4).any(|chunk| chunk == b"hvc1"),
                    "expected hvc1 tag preserved after audio mux"
                );
            }
        }

        let gif_path = tmp_dir.join("out.gif");
        convert_video_to_gif(&ffmpeg_path, &mp4_path, &gif_path, 10).expect("gif convert");
        let gif_bytes = std::fs::read(&gif_path).expect("read gif");
        assert!(gif_bytes.starts_with(b"GIF89a"));

        let webm_path = tmp_dir.join("out.webm");
        write_frames(RecordingFormat::Webm, &webm_path);
        let webm_bytes = std::fs::read(&webm_path).expect("read webm");
        assert!(webm_bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
