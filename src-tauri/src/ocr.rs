use image::{Rgb, RgbImage, RgbaImage};
use rapidocr_core::config::{DetConfig, LimitType, PipelineConfig, RapidOcrConfig, RecConfig};
use rapidocr_core::RapidOcr;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OcrLineResult {
    pub text: String,
    pub score: f32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OcrOutputResult {
    pub text: String,
    pub lines: Vec<OcrLineResult>,
}

pub struct OcrModelPaths {
    pub det_model: PathBuf,
    pub rec_model: PathBuf,
    pub rec_dict: PathBuf,
}

impl OcrModelPaths {
    pub fn from_dir(dir: &Path) -> Self {
        Self {
            det_model: dir.join("det.onnx"),
            rec_model: dir.join("rec_korean.onnx"),
            rec_dict: dir.join("dict_korean.txt"),
        }
    }

    pub fn exists_all(&self) -> bool {
        self.det_model.is_file() && self.rec_model.is_file() && self.rec_dict.is_file()
    }
}

pub fn resolve_ocr_model_paths(resource_dir: Option<&Path>) -> Result<OcrModelPaths, String> {
    let mut candidates = Vec::new();
    if let Some(res) = resource_dir {
        candidates.push(res.join("resources").join("ocr"));
        candidates.push(res.join("ocr"));
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join("ocr"));

    for dir in &candidates {
        let paths = OcrModelPaths::from_dir(dir);
        if paths.exists_all() {
            return Ok(paths);
        }
    }

    let searched: Vec<String> = candidates.iter().map(|p| p.display().to_string()).collect();
    Err(format!(
        "Bundled OCR models not found (expected det.onnx, rec_korean.onnx, dict_korean.txt). Searched: {}",
        searched.join(", ")
    ))
}

fn build_ocr_config(paths: &OcrModelPaths) -> RapidOcrConfig {
    let det = DetConfig::new(
        &paths.det_model,
        960,
        LimitType::Max,
        [0.485, 0.456, 0.406],
        [0.229, 0.224, 0.225],
        0.3,
        0.5,
        1000,
        1.6,
        3,
    );
    let rec = RecConfig::new(&paths.rec_model, &paths.rec_dict, [3, 48, 320], 6);

    let mut config = RapidOcrConfig::new(Some(det), None, Some(rec));
    config.pipeline = PipelineConfig::without_cls();
    config.text_score = 0.5;
    config
}

fn rgba_to_rgb_white_bg(rgba: &RgbaImage) -> RgbImage {
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = u16::from(pixel[3]);
        let inv = 255 - alpha;
        let r = ((u16::from(pixel[0]) * alpha + 255 * inv) / 255) as u8;
        let g = ((u16::from(pixel[1]) * alpha + 255 * inv) / 255) as u8;
        let b = ((u16::from(pixel[2]) * alpha + 255 * inv) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([r, g, b]));
    }
    rgb
}

fn quad_bounds(points: &[[f32; 2]; 4]) -> (u32, u32, u32, u32) {
    let min_x = points.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min).max(0.0);
    let min_y = points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).max(0.0);
    let max_x = points.iter().map(|p| p[0]).fold(0.0_f32, f32::max);
    let max_y = points.iter().map(|p| p[1]).fold(0.0_f32, f32::max);
    let x = min_x.floor() as u32;
    let y = min_y.floor() as u32;
    let width = (max_x - min_x).ceil().max(1.0) as u32;
    let height = (max_y - min_y).ceil().max(1.0) as u32;
    (x, y, width, height)
}

pub fn format_ocr_lines(mut lines: Vec<OcrLineResult>) -> OcrOutputResult {
    lines.sort_by(|a, b| {
        let same_row = a.y.abs_diff(b.y) <= (a.height.min(b.height) / 2).max(6);
        if same_row {
            a.x.cmp(&b.x)
        } else {
            a.y.cmp(&b.y)
        }
    });

    let mut paragraphs = Vec::new();
    let mut current_row: Vec<&OcrLineResult> = Vec::new();

    for line in &lines {
        if let Some(prev) = current_row.last() {
            let threshold = (prev.height.min(line.height) / 2).max(6);
            if prev.y.abs_diff(line.y) <= threshold {
                current_row.push(line);
                continue;
            }
            paragraphs.push(
                current_row
                    .iter()
                    .map(|item| item.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            current_row.clear();
        }
        current_row.push(line);
    }
    if !current_row.is_empty() {
        paragraphs.push(
            current_row
                .iter()
                .map(|item| item.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
    }

    OcrOutputResult {
        text: paragraphs.join("\n"),
        lines,
    }
}

pub struct OcrEngineState {
    engine: Mutex<Option<RapidOcr>>,
}

impl Default for OcrEngineState {
    fn default() -> Self {
        Self {
            engine: Mutex::new(None),
        }
    }
}

impl OcrEngineState {
    pub fn recognize_rgba(
        &self,
        rgba: &RgbaImage,
        resource_dir: Option<&Path>,
    ) -> Result<OcrOutputResult, String> {
        if rgba.width() == 0 || rgba.height() == 0 {
            return Err("Cannot run OCR on an empty image".to_string());
        }

        let mut guard = self.engine.lock().expect("OCR engine lock poisoned");
        if guard.is_none() {
            let paths = resolve_ocr_model_paths(resource_dir)?;
            let config = build_ocr_config(&paths);
            let runner = RapidOcr::new(config)
                .map_err(|err| format!("Failed to initialize local ONNX OCR engine: {err}"))?;
            *guard = Some(runner);
        }

        let runner = guard.as_mut().expect("OCR engine initialized");
        let rgb = rgba_to_rgb_white_bg(rgba);
        let output = runner
            .run_image(&rgb)
            .map_err(|err| format!("OCR inference failed: {err}"))?;

        let lines: Vec<OcrLineResult> = output
            .lines
            .into_iter()
            .filter_map(|line| {
                let text = line.text.trim().to_string();
                if text.is_empty() {
                    return None;
                }
                let (x, y, width, height) = quad_bounds(&line.bbox.points);
                Some(OcrLineResult {
                    text,
                    score: line.score,
                    x,
                    y,
                    width,
                    height,
                })
            })
            .collect();

        Ok(format_ocr_lines(lines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_ocr_lines_groups_same_row_and_orders_top_to_bottom() {
        let lines = vec![
            OcrLineResult {
                text: "Second line".to_string(),
                score: 0.95,
                x: 20,
                y: 80,
                width: 120,
                height: 24,
            },
            OcrLineResult {
                text: "World".to_string(),
                score: 0.97,
                x: 110,
                y: 22,
                width: 60,
                height: 24,
            },
            OcrLineResult {
                text: "Hello".to_string(),
                score: 0.98,
                x: 20,
                y: 20,
                width: 60,
                height: 24,
            },
        ];
        let result = format_ocr_lines(lines);
        assert_eq!(result.text, "Hello World\nSecond line");
    }

    #[test]
    fn bundled_models_resolve_and_load_engine() {
        let paths =
            resolve_ocr_model_paths(None).expect("bundled models should exist in resources/ocr");
        assert!(paths.exists_all());
    }

    #[test]
    fn recognizes_korean_and_english_text_from_fixture_png() {
        let fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("ocr_ko_en.png");
        let rgba = image::open(&fixture_path)
            .expect("failed to load ocr_ko_en.png fixture")
            .to_rgba8();
        let state = OcrEngineState::default();
        let result = state
            .recognize_rgba(&rgba, None)
            .expect("local ONNX OCR inference failed");

        assert!(
            result.text.contains("안녕하세요"),
            "Expected Korean text in OCR output, got: {:?}",
            result.text
        );
        assert!(
            result.text.contains("Hello OCR Test 2026"),
            "Expected English text and digits in OCR output, got: {:?}",
            result.text
        );
    }
}
