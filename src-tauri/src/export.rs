use crate::capture::{encode_png_default, encode_png_fast, with_clipboard_write_retry};
#[cfg(not(target_os = "macos"))]
use crate::capture::write_image_to_clipboard;
#[cfg(target_os = "macos")]
use crate::capture::write_png_bytes_to_clipboard;
use crate::settings::ImageFormatSetting;
use chrono::Local;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::{self, FilterType as ResizeFilter};
use image::{ColorType, ImageEncoder, ImageFormat, RgbImage, RgbaImage};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub fn decode_png_bytes(png_bytes: &[u8]) -> Result<RgbaImage, String> {
    let dynamic = image::load_from_memory_with_format(png_bytes, ImageFormat::Png)
        .map_err(|err| format!("Failed to decode PNG image: {err}"))?;
    Ok(dynamic.to_rgba8())
}

fn flatten_rgba_on_white(image: &RgbaImage) -> RgbImage {
    let mut rgb = RgbImage::new(image.width(), image.height());
    for (x, y, pixel) in image.enumerate_pixels() {
        let alpha = u16::from(pixel[3]);
        let inv = 255 - alpha;
        let r = ((u16::from(pixel[0]) * alpha + 255 * inv) / 255) as u8;
        let g = ((u16::from(pixel[1]) * alpha + 255 * inv) / 255) as u8;
        let b = ((u16::from(pixel[2]) * alpha + 255 * inv) / 255) as u8;
        rgb.put_pixel(x, y, image::Rgb([r, g, b]));
    }
    rgb
}

pub fn encode_image(
    image: &RgbaImage,
    format: ImageFormatSetting,
    jpeg_quality: u8,
) -> Result<Vec<u8>, String> {
    match format {
        ImageFormatSetting::Png => encode_png_default(image),
        ImageFormatSetting::Jpeg => {
            let rgb = flatten_rgba_on_white(image);
            let mut bytes = Vec::new();
            let encoder = JpegEncoder::new_with_quality(&mut bytes, jpeg_quality.clamp(1, 100));
            encoder
                .write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    ColorType::Rgb8.into(),
                )
                .map_err(|err| format!("Failed to encode JPEG: {err}"))?;
            Ok(bytes)
        }
        ImageFormatSetting::Webp => {
            let mut bytes = Vec::new();
            let encoder = WebPEncoder::new_lossless(&mut bytes);
            encoder
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    ColorType::Rgba8.into(),
                )
                .map_err(|err| format!("Failed to encode WebP: {err}"))?;
            Ok(bytes)
        }
    }
}

pub fn format_from_path(path: &Path, fallback: ImageFormatSetting) -> ImageFormatSetting {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return fallback;
    };
    match ext.to_ascii_lowercase().as_str() {
        "png" => ImageFormatSetting::Png,
        "jpg" | "jpeg" => ImageFormatSetting::Jpeg,
        "webp" => ImageFormatSetting::Webp,
        _ => fallback,
    }
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create folder {}: {err}", parent.display()))?;
    }
    Ok(())
}

pub fn save_png_bytes_to_path(
    png_bytes: &[u8],
    path: &Path,
    fallback_format: ImageFormatSetting,
    jpeg_quality: u8,
) -> Result<(), String> {
    ensure_parent_dir(path)?;
    let format = format_from_path(path, fallback_format);
    if format == ImageFormatSetting::Png {
        return fs::write(path, png_bytes)
            .map_err(|err| format!("Failed to save {}: {err}", path.display()));
    }
    let rgba = decode_png_bytes(png_bytes)?;
    let encoded = encode_image(&rgba, format, jpeg_quality)?;
    fs::write(path, encoded).map_err(|err| format!("Failed to save {}: {err}", path.display()))
}

pub fn save_rgba_image_to_path(
    image: &RgbaImage,
    path: &Path,
    fallback_format: ImageFormatSetting,
    jpeg_quality: u8,
) -> Result<(), String> {
    ensure_parent_dir(path)?;
    let format = format_from_path(path, fallback_format);
    let encoded = encode_image(image, format, jpeg_quality)?;
    fs::write(path, encoded).map_err(|err| format!("Failed to save {}: {err}", path.display()))
}

fn is_windows_reserved_filename(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or(stem);
    matches!(
        base.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn escape_windows_reserved_filename(stem: &str) -> String {
    match stem.split_once('.') {
        Some((base, rest)) if is_windows_reserved_filename(base) => format!("{base}_.{rest}"),
        None if is_windows_reserved_filename(stem) => format!("{stem}_"),
        _ => stem.to_string(),
    }
}

pub fn sanitize_filename_segment(raw: &str) -> String {
    let mut out = String::new();
    let mut last_was_sep = false;
    for ch in raw.trim().chars() {
        let is_bad = ch.is_control()
            || ch.is_whitespace()
            || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        if is_bad {
            if !last_was_sep && !out.is_empty() {
                out.push('_');
                last_was_sep = true;
            }
        } else {
            out.push(ch);
            last_was_sep = ch == '_';
        }
    }
    let collapsed = out.trim_matches(['.', '_']);
    if collapsed.is_empty() {
        "capture".to_string()
    } else {
        let truncated: String = collapsed.chars().take(48).collect();
        escape_windows_reserved_filename(&truncated)
    }
}

pub fn render_filename_template(
    template: &str,
    app_name: &str,
    seq: u64,
    date_str: &str,
    time_str: &str,
    ms_str: &str,
) -> String {
    let safe_app = sanitize_filename_segment(app_name);
    let seq_str = format!("{seq:04}");
    let rendered = template
        .replace("{date}", date_str)
        .replace("{time}", time_str)
        .replace("{ms}", ms_str)
        .replace("{app}", &safe_app)
        .replace("{seq}", &seq_str);
    sanitize_filename_segment(&rendered)
}

pub fn resolve_quick_save_path(
    base_dir: &Path,
    template: &str,
    format: ImageFormatSetting,
    app_name: &str,
    seq: u64,
) -> PathBuf {
    let now = Local::now();
    let date_str = now.format("%Y%m%d").to_string();
    let time_str = now.format("%H%M%S").to_string();
    let ms_str = format!("{:03}", now.timestamp_subsec_millis() % 1000);
    let stem = render_filename_template(template, app_name, seq, &date_str, &time_str, &ms_str);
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

pub fn copy_png_bytes_to_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        write_png_bytes_to_clipboard(png_bytes)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let image = decode_png_bytes(png_bytes)?;
        write_image_to_clipboard(&image)
    }
}

pub fn write_text_to_clipboard(text: &str) -> Result<(), String> {
    with_clipboard_write_retry(|clipboard| {
        clipboard
            .set_text(text.to_string())
            .map_err(|err| format!("Failed to copy text to clipboard: {err}"))
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedDragFiles {
    pub file_path: String,
    pub icon_path: String,
}

fn build_drag_thumbnail_png(png_bytes: &[u8]) -> Option<Vec<u8>> {
    const MAX_ICON_SIDE: u32 = 128;
    let rgba = decode_png_bytes(png_bytes).ok()?;
    let max_dim = rgba.width().max(rgba.height());
    if max_dim <= MAX_ICON_SIDE {
        return None;
    }
    let scale = f64::from(MAX_ICON_SIDE) / f64::from(max_dim);
    let thumb_w = (f64::from(rgba.width()) * scale).round().max(1.0) as u32;
    let thumb_h = (f64::from(rgba.height()) * scale).round().max(1.0) as u32;
    let resized = imageops::resize(&rgba, thumb_w, thumb_h, ResizeFilter::Triangle);
    encode_png_fast(&resized).ok()
}

pub fn prepare_drag_png_with_icon(
    cache_dir: &Path,
    png_bytes: &[u8],
    source_name: &str,
) -> Result<PreparedDragFiles, String> {
    let drag_dir = cache_dir.join("drag");
    fs::create_dir_all(&drag_dir)
        .map_err(|err| format!("Failed to create drag cache dir {}: {err}", drag_dir.display()))?;

    // Keep drag cache tidy by keeping only the most recent few files.
    if let Ok(entries) = fs::read_dir(&drag_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        if files.len() > 16 {
            for old in &files[..files.len() - 16] {
                let _ = fs::remove_file(old);
            }
        }
    }

    let now = Local::now();
    let ms_str = format!("{:03}", now.timestamp_subsec_millis() % 1000);
    let stem = render_filename_template(
        "GodseonSnap_{date}_{time}_{ms}",
        source_name,
        1,
        &now.format("%Y%m%d").to_string(),
        &now.format("%H%M%S").to_string(),
        &ms_str,
    );
    let file_path = drag_dir.join(format!("{stem}.png"));
    fs::write(&file_path, png_bytes)
        .map_err(|err| format!("Failed to write drag file {}: {err}", file_path.display()))?;

    let icon_path = if let Some(thumb_bytes) = build_drag_thumbnail_png(png_bytes) {
        let thumb_path = drag_dir.join(format!("{stem}-thumb.png"));
        if fs::write(&thumb_path, thumb_bytes).is_ok() {
            thumb_path
        } else {
            file_path.clone()
        }
    } else {
        file_path.clone()
    };

    Ok(PreparedDragFiles {
        file_path: file_path.display().to_string(),
        icon_path: icon_path.display().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn template_renders_all_tokens_and_sanitizes() {
        let stem = render_filename_template(
            "Snap_{date}_{time}_{ms}_{app}_{seq}",
            "Chrome: /Docs*?",
            7,
            "20261201",
            "113000",
            "042",
        );
        assert_eq!(stem, "Snap_20261201_113000_042_Chrome_Docs_0007");

        let default_stem = render_filename_template(
            crate::settings::DEFAULT_FILENAME_TEMPLATE,
            "Display 1",
            1,
            "20261218",
            "123524",
            "123",
        );
        assert_eq!(default_stem, "GodseonSnap_20261218_123524_123");
    }

    #[test]
    fn encode_png_jpeg_and_webp_succeed() {
        let mut img = RgbaImage::from_pixel(16, 12, Rgba([60, 120, 240, 128]));
        img.put_pixel(0, 0, Rgba([255, 0, 0, 255]));

        let png = encode_image(&img, ImageFormatSetting::Png, 90).expect("png encode failed");
        let jpg = encode_image(&img, ImageFormatSetting::Jpeg, 88).expect("jpeg encode failed");
        let webp = encode_image(&img, ImageFormatSetting::Webp, 90).expect("webp encode failed");

        assert!(png.starts_with(b"\x89PNG"));
        assert!(jpg.starts_with(&[0xFF, 0xD8, 0xFF]));
        assert!(webp.starts_with(b"RIFF"));
    }

    #[test]
    fn format_from_path_infers_extension() {
        assert_eq!(
            format_from_path(Path::new("a.JPG"), ImageFormatSetting::Png),
            ImageFormatSetting::Jpeg
        );
        assert_eq!(
            format_from_path(Path::new("a.webp"), ImageFormatSetting::Png),
            ImageFormatSetting::Webp
        );
        assert_eq!(
            format_from_path(Path::new("a.unknown"), ImageFormatSetting::Jpeg),
            ImageFormatSetting::Jpeg
        );
    }

    #[test]
    fn sanitize_avoids_windows_reserved_device_names() {
        assert_eq!(sanitize_filename_segment("CON"), "CON_");
        assert_eq!(sanitize_filename_segment("nul"), "nul_");
        assert_eq!(sanitize_filename_segment("COM1"), "COM1_");
        assert_eq!(sanitize_filename_segment("lpt9.txt"), "lpt9_.txt");
        assert_eq!(sanitize_filename_segment("Console"), "Console");
    }

    #[test]
    fn prepare_drag_png_with_icon_generates_scaled_thumbnail() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let cache_dir = std::env::temp_dir().join(format!("godseon-snap-drag-{nanos}"));
        let large = RgbaImage::from_pixel(512, 256, Rgba([40, 120, 220, 255]));
        let png = encode_png_fast(&large).expect("encode");

        let prepared =
            prepare_drag_png_with_icon(&cache_dir, &png, "Test").expect("prepare drag failed");
        assert_ne!(prepared.file_path, prepared.icon_path);
        let thumb_bytes = fs::read(&prepared.icon_path).expect("read thumb");
        let thumb_img = decode_png_bytes(&thumb_bytes).expect("decode thumb");
        assert_eq!(thumb_img.dimensions(), (128, 64));

        let _ = fs::remove_dir_all(&cache_dir);
    }

    #[test]
    fn save_rgba_image_to_path_creates_dir_and_writes_requested_format() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let base_dir = std::env::temp_dir().join(format!("godseon-snap-save-rgba-{nanos}"));
        let img = RgbaImage::from_pixel(12, 8, Rgba([20, 140, 220, 255]));

        let jpg_path = base_dir.join("nested").join("shot.jpg");
        save_rgba_image_to_path(&img, &jpg_path, ImageFormatSetting::Jpeg, 90)
            .expect("save jpeg failed");
        let jpg_bytes = fs::read(&jpg_path).expect("read jpeg");
        assert!(jpg_bytes.starts_with(&[0xFF, 0xD8, 0xFF]));

        let webp_path = base_dir.join("nested").join("shot.webp");
        save_rgba_image_to_path(&img, &webp_path, ImageFormatSetting::Webp, 90)
            .expect("save webp failed");
        let webp_bytes = fs::read(&webp_path).expect("read webp");
        assert!(webp_bytes.starts_with(b"RIFF"));

        let _ = fs::remove_dir_all(&base_dir);
    }
}
