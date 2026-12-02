use image::imageops::{self, FilterType};
use image::{GrayImage, Luma, RgbaImage};
use serde::Serialize;
use std::borrow::Cow;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QrMatch {
    pub content: String,
    pub is_url: bool,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
struct RawQrHit {
    content: String,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

pub fn is_http_url(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.contains(char::is_whitespace) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")) && trimmed.len() > 10
}

fn map_bounds_to_original(
    bounds: &[rqrr::Point; 4],
    pad: u32,
    offset_x: u32,
    offset_y: u32,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
) -> (u32, u32, u32, u32) {
    let min_x = bounds.iter().map(|p| p.x).min().unwrap_or(0);
    let min_y = bounds.iter().map(|p| p.y).min().unwrap_or(0);
    let max_x = bounds.iter().map(|p| p.x).max().unwrap_or(0);
    let max_y = bounds.iter().map(|p| p.y).max().unwrap_or(0);

    let pad_i = pad as i32;
    let rel_x0 = f64::from((min_x - pad_i).max(0));
    let rel_y0 = f64::from((min_y - pad_i).max(0));
    let rel_x1 = f64::from((max_x - pad_i).max(0));
    let rel_y1 = f64::from((max_y - pad_i).max(0));

    let orig_x0 = (f64::from(offset_x) + rel_x0 * scale_x)
        .floor()
        .clamp(0.0, f64::from(img_w.saturating_sub(1))) as u32;
    let orig_y0 = (f64::from(offset_y) + rel_y0 * scale_y)
        .floor()
        .clamp(0.0, f64::from(img_h.saturating_sub(1))) as u32;
    let orig_x1 = (f64::from(offset_x) + rel_x1 * scale_x)
        .ceil()
        .clamp(f64::from(orig_x0.saturating_add(1)), f64::from(img_w)) as u32;
    let orig_y1 = (f64::from(offset_y) + rel_y1 * scale_y)
        .ceil()
        .clamp(f64::from(orig_y0.saturating_add(1)), f64::from(img_h)) as u32;

    (
        orig_x0,
        orig_y0,
        orig_x1.saturating_sub(orig_x0).max(1),
        orig_y1.saturating_sub(orig_y0).max(1),
    )
}

fn decode_from_gray_mapped(
    gray: &GrayImage,
    pad: u32,
    offset_x: u32,
    offset_y: u32,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
) -> Vec<RawQrHit> {
    let mut prepared = rqrr::PreparedImage::prepare(gray.clone());
    let grids = prepared.detect_grids();
    let mut results = Vec::new();
    for grid in grids {
        let bounds = grid.bounds;
        if let Ok((_meta, content)) = grid.decode()
            && !content.is_empty()
        {
            let (x, y, width, height) =
                map_bounds_to_original(&bounds, pad, offset_x, offset_y, scale_x, scale_y, img_w, img_h);
            results.push(RawQrHit {
                content,
                x,
                y,
                width,
                height,
            });
        }
    }
    results
}

fn flatten_rgba_for_qr(image: &RgbaImage) -> Cow<'_, RgbaImage> {
    let raw = image.as_raw();
    let has_transparency = raw.chunks_exact(4).any(|px| px[3] < 255);
    if !has_transparency {
        return Cow::Borrowed(image);
    }

    let mut opaque_luma_sum = 0u64;
    let mut opaque_count = 0u64;
    for px in raw.chunks_exact(4) {
        if px[3] >= 128 {
            let luma = (u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29) >> 8;
            opaque_luma_sum += u64::from(luma);
            opaque_count += 1;
        }
    }
    let bg: u16 = if opaque_count > 0 && (opaque_luma_sum / opaque_count) > 160 {
        0
    } else {
        255
    };

    let mut out = Vec::with_capacity(raw.len());
    for px in raw.chunks_exact(4) {
        let a = u16::from(px[3]);
        let inv = 255 - a;
        let r = ((u16::from(px[0]) * a + bg * inv) / 255) as u8;
        let g = ((u16::from(px[1]) * a + bg * inv) / 255) as u8;
        let b = ((u16::from(px[2]) * a + bg * inv) / 255) as u8;
        out.extend_from_slice(&[r, g, b, 255]);
    }
    Cow::Owned(
        RgbaImage::from_raw(image.width(), image.height(), out)
            .expect("flattened rgba buffer size mismatch"),
    )
}

fn rgba_to_luma(image: &RgbaImage) -> GrayImage {
    let raw = image.as_raw();
    let mut luma = Vec::with_capacity((image.width() * image.height()) as usize);
    for px in raw.chunks_exact(4) {
        let y = (u32::from(px[0]) * 77 + u32::from(px[1]) * 150 + u32::from(px[2]) * 29) >> 8;
        luma.push(y as u8);
    }
    GrayImage::from_raw(image.width(), image.height(), luma).expect("luma buffer size mismatch")
}

fn stretch_contrast(gray: &GrayImage) -> Option<GrayImage> {
    let raw = gray.as_raw();
    let mut min_val = 255u8;
    let mut max_val = 0u8;
    for &v in raw {
        if v < min_val {
            min_val = v;
        }
        if v > max_val {
            max_val = v;
        }
    }
    let range = max_val.saturating_sub(min_val);
    if range == 0 || (min_val <= 10 && max_val >= 245) {
        return None;
    }
    let range_u32 = u32::from(range);
    let out: Vec<u8> = raw
        .iter()
        .map(|&v| ((u32::from(v - min_val) * 255) / range_u32) as u8)
        .collect();
    GrayImage::from_raw(gray.width(), gray.height(), out)
}

fn invert_gray(gray: &GrayImage) -> GrayImage {
    let out: Vec<u8> = gray.as_raw().iter().map(|&v| 255 - v).collect();
    GrayImage::from_raw(gray.width(), gray.height(), out).expect("invert buffer size mismatch")
}

fn erode_dark_cross_3x3(gray: &GrayImage) -> GrayImage {
    let w = gray.width() as usize;
    let h = gray.height() as usize;
    let src = gray.as_raw();
    let mut dst = src.clone();
    if w < 3 || h < 3 {
        return gray.clone();
    }
    for y in 1..h - 1 {
        let row_prev = (y - 1) * w;
        let row_curr = y * w;
        let row_next = (y + 1) * w;
        for x in 1..w - 1 {
            let min_v = src[row_curr + x]
                .min(src[row_prev + x])
                .min(src[row_next + x])
                .min(src[row_curr + x - 1])
                .min(src[row_curr + x + 1]);
            dst[row_curr + x] = min_v;
        }
    }
    GrayImage::from_raw(gray.width(), gray.height(), dst).expect("erode buffer size mismatch")
}

#[cfg(target_os = "macos")]
fn encode_gray_png_fast(gray: &GrayImage) -> Result<Vec<u8>, String> {
    use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
    use image::{ColorType, ImageEncoder};

    let mut bytes = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, PngFilter::Up);
    encoder
        .write_image(
            gray.as_raw(),
            gray.width(),
            gray.height(),
            ColorType::L8.into(),
        )
        .map_err(|err| format!("Failed to encode gray PNG for Vision: {err}"))?;
    Ok(bytes)
}

#[cfg(target_os = "macos")]
fn resize_gray_to_longest(gray: &GrayImage, target_longest: u32) -> GrayImage {
    let longest = gray.width().max(gray.height()).max(1);
    if longest == target_longest {
        return gray.clone();
    }
    let ratio = f64::from(target_longest) / f64::from(longest);
    let target_w = (f64::from(gray.width()) * ratio).round().max(1.0) as u32;
    let target_h = (f64::from(gray.height()) * ratio).round().max(1.0) as u32;
    imageops::resize(gray, target_w, target_h, FilterType::CatmullRom)
}

#[cfg(target_os = "macos")]
fn run_macos_vision_on_png(
    png_bytes: &[u8],
    offset_x: u32,
    offset_y: u32,
    region_w: u32,
    region_h: u32,
    img_w: u32,
    img_h: u32,
    out: &mut Vec<RawQrHit>,
) {
    use objc2::msg_send;
    use objc2::rc::{autoreleasepool, Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{
        NSArray, NSData, NSDictionary, NSIndexSet, NSNotFound, NSRect, NSString,
    };

    #[link(name = "Vision", kind = "framework")]
    unsafe extern "C" {
        static VNBarcodeSymbologyQR: &'static NSString;
    }

    autoreleasepool(|_| {
        let Some(req_cls) = AnyClass::get(c"VNDetectBarcodesRequest") else {
            return;
        };
        let Some(handler_cls) = AnyClass::get(c"VNImageRequestHandler") else {
            return;
        };

        let request: Retained<AnyObject> = unsafe { msg_send![req_cls, new] };
        let supported: Option<Retained<NSIndexSet>> =
            unsafe { msg_send![req_cls, supportedRevisions] };
        if let Some(revisions) = supported {
            let latest = revisions.lastIndex();
            if latest != (NSNotFound as usize) {
                let _: () = unsafe { msg_send![&*request, setRevision: latest] };
            }
        }
        let symbologies = NSArray::from_slice(&[unsafe { VNBarcodeSymbologyQR }]);
        let _: () = unsafe { msg_send![&*request, setSymbologies: &*symbologies] };

        let ns_data = NSData::with_bytes(png_bytes);
        let options = NSDictionary::<NSString, AnyObject>::new();
        let alloc: Allocated<AnyObject> = unsafe { msg_send![handler_cls, alloc] };
        let handler: Option<Retained<AnyObject>> =
            unsafe { msg_send![alloc, initWithData: &*ns_data, options: &*options] };
        let Some(handler) = handler else {
            return;
        };

        let requests = NSArray::from_slice(&[&*request]);
        let mut error: *mut AnyObject = std::ptr::null_mut();
        let ok: bool =
            unsafe { msg_send![&*handler, performRequests: &*requests, error: &mut error] };
        if !ok {
            return;
        }

        let results: Option<Retained<NSArray<AnyObject>>> =
            unsafe { msg_send![&*request, results] };
        let Some(results) = results else {
            return;
        };

        let count = results.count();
        for idx in 0..count {
            let obs = results.objectAtIndex(idx);
            let payload: Option<Retained<NSString>> =
                unsafe { msg_send![&*obs, payloadStringValue] };
            let Some(payload) = payload else {
                continue;
            };
            let content = payload.to_string();
            if content.is_empty() {
                continue;
            }

            let bbox: NSRect = unsafe { msg_send![&*obs, boundingBox] };
            let x0 = (f64::from(offset_x) + bbox.origin.x * f64::from(region_w))
                .floor()
                .clamp(0.0, f64::from(img_w.saturating_sub(1))) as u32;
            let y0 = (f64::from(offset_y)
                + (1.0 - bbox.origin.y - bbox.size.height) * f64::from(region_h))
                .floor()
                .clamp(0.0, f64::from(img_h.saturating_sub(1))) as u32;
            let w = (bbox.size.width * f64::from(region_w))
                .ceil()
                .clamp(1.0, f64::from(img_w.saturating_sub(x0).max(1))) as u32;
            let h = (bbox.size.height * f64::from(region_h))
                .ceil()
                .clamp(1.0, f64::from(img_h.saturating_sub(y0).max(1))) as u32;

            out.push(RawQrHit {
                content,
                x: x0,
                y: y0,
                width: w,
                height: h,
            });
        }
    });
}

#[cfg(target_os = "macos")]
fn collect_macos_vision_qrs(image: &RgbaImage, gray: &GrayImage, out: &mut Vec<RawQrHit>) {
    let img_w = image.width();
    let img_h = image.height();

    if let Ok(png_bytes) = crate::capture::encode_png_fast(image) {
        run_macos_vision_on_png(&png_bytes, 0, 0, img_w, img_h, img_w, img_h, out);
    }

    // Cross-shaped dark dilation (1-pass and 2-pass) bridges 2-4px orthogonal dot gaps without merging diagonal modules.
    let eroded_base = downscale_if_large(gray, 1400).unwrap_or_else(|| gray.clone());
    let eroded_1 = erode_dark_cross_3x3(&eroded_base);
    if let Ok(png_bytes) = encode_gray_png_fast(&eroded_1) {
        run_macos_vision_on_png(&png_bytes, 0, 0, img_w, img_h, img_w, img_h, out);
    }
    let eroded_2 = erode_dark_cross_3x3(&eroded_1);
    if let Ok(png_bytes) = encode_gray_png_fast(&eroded_2) {
        run_macos_vision_on_png(&png_bytes, 0, 0, img_w, img_h, img_w, img_h, out);
    }

    if img_w >= 700 && img_h >= 700 {
        let tile_w = ((u64::from(img_w) * 60) / 100).max(320) as u32;
        let tile_h = ((u64::from(img_h) * 60) / 100).max(320) as u32;
        let xs = [0, img_w.saturating_sub(tile_w)];
        let ys = [0, img_h.saturating_sub(tile_h)];
        for &ty in &ys {
            for &tx in &xs {
                let crop_w = tile_w.min(img_w.saturating_sub(tx));
                let crop_h = tile_h.min(img_h.saturating_sub(ty));
                if crop_w < 64 || crop_h < 64 {
                    continue;
                }
                let tile = imageops::crop_imm(gray, tx, ty, crop_w, crop_h).to_image();
                let tile_vision = downscale_if_large(&tile, 1000).unwrap_or(tile);
                if let Ok(png_bytes) = encode_gray_png_fast(&tile_vision) {
                    run_macos_vision_on_png(
                        &png_bytes, tx, ty, crop_w, crop_h, img_w, img_h, out,
                    );
                }
                let tile_eroded_1 = erode_dark_cross_3x3(&tile_vision);
                if let Ok(png_bytes) = encode_gray_png_fast(&tile_eroded_1) {
                    run_macos_vision_on_png(
                        &png_bytes, tx, ty, crop_w, crop_h, img_w, img_h, out,
                    );
                }
                let tile_eroded_2 = erode_dark_cross_3x3(&tile_eroded_1);
                if let Ok(png_bytes) = encode_gray_png_fast(&tile_eroded_2) {
                    run_macos_vision_on_png(
                        &png_bytes, tx, ty, crop_w, crop_h, img_w, img_h, out,
                    );
                }
            }
        }
    }

    if out.is_empty() {
        for target in [400u32, 480u32] {
            let norm_eroded = erode_dark_cross_3x3(&resize_gray_to_longest(gray, target));
            if let Ok(png_bytes) = encode_gray_png_fast(&norm_eroded) {
                run_macos_vision_on_png(&png_bytes, 0, 0, img_w, img_h, img_w, img_h, out);
            }
            if !out.is_empty() {
                break;
            }
        }
    }
}

fn pad_quiet_zone(gray: &GrayImage, pad: u32, fill: u8) -> GrayImage {
    let mut out = GrayImage::from_pixel(
        gray.width().saturating_add(pad * 2),
        gray.height().saturating_add(pad * 2),
        Luma([fill]),
    );
    imageops::overlay(&mut out, gray, i64::from(pad), i64::from(pad));
    out
}

fn downscale_if_large(gray: &GrayImage, max_side: u32) -> Option<GrayImage> {
    let longest = gray.width().max(gray.height());
    if longest <= max_side {
        return None;
    }
    let ratio = f64::from(max_side) / f64::from(longest);
    let target_w = (f64::from(gray.width()) * ratio).round().max(1.0) as u32;
    let target_h = (f64::from(gray.height()) * ratio).round().max(1.0) as u32;
    Some(imageops::resize(gray, target_w, target_h, FilterType::Triangle))
}

fn collect_variants(
    gray: &GrayImage,
    offset_x: u32,
    offset_y: u32,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
    try_quiet_zone: bool,
    out: &mut Vec<RawQrHit>,
) {
    let before = out.len();
    out.extend(decode_from_gray_mapped(
        gray, 0, offset_x, offset_y, scale_x, scale_y, img_w, img_h,
    ));

    if let Some(stretched) = stretch_contrast(gray) {
        out.extend(decode_from_gray_mapped(
            &stretched, 0, offset_x, offset_y, scale_x, scale_y, img_w, img_h,
        ));
    }

    let inverted = invert_gray(gray);
    out.extend(decode_from_gray_mapped(
        &inverted, 0, offset_x, offset_y, scale_x, scale_y, img_w, img_h,
    ));

    if try_quiet_zone && out.len() == before {
        let eroded = erode_dark_cross_3x3(gray);
        out.extend(decode_from_gray_mapped(
            &eroded, 0, offset_x, offset_y, scale_x, scale_y, img_w, img_h,
        ));

        let pad = (gray.width().min(gray.height()) / 12).clamp(16, 48);
        let padded = pad_quiet_zone(gray, pad, 255);
        out.extend(decode_from_gray_mapped(
            &padded, pad, offset_x, offset_y, scale_x, scale_y, img_w, img_h,
        ));
        let padded_inv = pad_quiet_zone(&inverted, pad, 255);
        out.extend(decode_from_gray_mapped(
            &padded_inv, pad, offset_x, offset_y, scale_x, scale_y, img_w, img_h,
        ));
    }
}

fn collect_overlapping_tiles(gray: &GrayImage, out: &mut Vec<RawQrHit>) {
    let img_w = gray.width();
    let img_h = gray.height();
    if img_w < 560 || img_h < 560 {
        return;
    }

    let tile_w = ((u64::from(img_w) * 60) / 100).max(280) as u32;
    let tile_h = ((u64::from(img_h) * 60) / 100).max(280) as u32;
    let xs = [0, img_w.saturating_sub(tile_w)];
    let ys = [0, img_h.saturating_sub(tile_h)];

    for &ty in &ys {
        for &tx in &xs {
            let crop_w = tile_w.min(img_w.saturating_sub(tx));
            let crop_h = tile_h.min(img_h.saturating_sub(ty));
            if crop_w < 64 || crop_h < 64 {
                continue;
            }
            let cropped = imageops::crop_imm(gray, tx, ty, crop_w, crop_h).to_image();
            let (target, sx, sy) = match downscale_if_large(&cropped, 960) {
                Some(scaled) => {
                    let sx = f64::from(crop_w) / f64::from(scaled.width().max(1));
                    let sy = f64::from(crop_h) / f64::from(scaled.height().max(1));
                    (scaled, sx, sy)
                }
                None => (cropped, 1.0, 1.0),
            };
            out.extend(decode_from_gray_mapped(
                &target, 0, tx, ty, sx, sy, img_w, img_h,
            ));
            let inv = invert_gray(&target);
            out.extend(decode_from_gray_mapped(
                &inv, 0, tx, ty, sx, sy, img_w, img_h,
            ));
        }
    }
}

fn is_same_qr_location(a: &RawQrHit, b: &RawQrHit) -> bool {
    if a.content != b.content {
        return false;
    }

    let ax2 = a.x.saturating_add(a.width);
    let ay2 = a.y.saturating_add(a.height);
    let bx2 = b.x.saturating_add(b.width);
    let by2 = b.y.saturating_add(b.height);

    let inter_x0 = a.x.max(b.x);
    let inter_y0 = a.y.max(b.y);
    let inter_x1 = ax2.min(bx2);
    let inter_y1 = ay2.min(by2);

    if inter_x1 > inter_x0 && inter_y1 > inter_y0 {
        let inter_area = f64::from(inter_x1 - inter_x0) * f64::from(inter_y1 - inter_y0);
        let area_a = f64::from(a.width) * f64::from(a.height);
        let area_b = f64::from(b.width) * f64::from(b.height);
        let min_area = area_a.min(area_b).max(1.0);
        if inter_area / min_area >= 0.3 {
            return true;
        }
    }

    let acx = f64::from(a.x) + f64::from(a.width) * 0.5;
    let acy = f64::from(a.y) + f64::from(a.height) * 0.5;
    let bcx = f64::from(b.x) + f64::from(b.width) * 0.5;
    let bcy = f64::from(b.y) + f64::from(b.height) * 0.5;
    let dist = (acx - bcx).hypot(acy - bcy);
    let diag_a = f64::from(a.width).hypot(f64::from(a.height));
    let diag_b = f64::from(b.width).hypot(f64::from(b.height));
    dist <= diag_a.max(diag_b) * 0.35
}

fn deduplicate_and_sort_hits(raw_hits: Vec<RawQrHit>) -> Vec<QrMatch> {
    let mut unique: Vec<RawQrHit> = Vec::new();
    for hit in raw_hits {
        if !unique.iter().any(|existing| is_same_qr_location(existing, &hit)) {
            unique.push(hit);
        }
    }

    unique.sort_by(|a, b| {
        let same_row = a.y.abs_diff(b.y) <= (a.height.min(b.height) / 2).max(12);
        if same_row {
            a.x.cmp(&b.x).then_with(|| a.y.cmp(&b.y))
        } else {
            a.y.cmp(&b.y).then_with(|| a.x.cmp(&b.x))
        }
    });

    unique
        .into_iter()
        .map(|hit| QrMatch {
            is_url: is_http_url(&hit.content),
            content: hit.content,
            x: hit.x,
            y: hit.y,
            width: hit.width,
            height: hit.height,
        })
        .collect()
}

fn map_rxing_points_to_original(
    points: &[rxing::Point],
    offset_x: u32,
    offset_y: u32,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
) -> (u32, u32, u32, u32) {
    if points.is_empty() {
        return (offset_x, offset_y, img_w.max(1), img_h.max(1));
    }
    let min_x = points
        .iter()
        .map(|p| f64::from(p.x))
        .fold(f64::INFINITY, f64::min);
    let min_y = points
        .iter()
        .map(|p| f64::from(p.y))
        .fold(f64::INFINITY, f64::min);
    let max_x = points
        .iter()
        .map(|p| f64::from(p.x))
        .fold(0.0_f64, f64::max);
    let max_y = points
        .iter()
        .map(|p| f64::from(p.y))
        .fold(0.0_f64, f64::max);

    // ZXing returns finder centers (~3.5 modules inside each corner); expand ~18% for outer bounds.
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    let pad_x = span_x * 0.18;
    let pad_y = span_y * 0.18;

    let orig_x0 = (f64::from(offset_x) + (min_x - pad_x).max(0.0) * scale_x)
        .floor()
        .clamp(0.0, f64::from(img_w.saturating_sub(1))) as u32;
    let orig_y0 = (f64::from(offset_y) + (min_y - pad_y).max(0.0) * scale_y)
        .floor()
        .clamp(0.0, f64::from(img_h.saturating_sub(1))) as u32;
    let orig_x1 = (f64::from(offset_x) + (max_x + pad_x) * scale_x)
        .ceil()
        .clamp(f64::from(orig_x0.saturating_add(1)), f64::from(img_w)) as u32;
    let orig_y1 = (f64::from(offset_y) + (max_y + pad_y) * scale_y)
        .ceil()
        .clamp(f64::from(orig_y0.saturating_add(1)), f64::from(img_h)) as u32;

    (
        orig_x0,
        orig_y0,
        orig_x1.saturating_sub(orig_x0).max(1),
        orig_y1.saturating_sub(orig_y0).max(1),
    )
}

fn run_rxing_pass(
    gray: &GrayImage,
    offset_x: u32,
    offset_y: u32,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
    out: &mut Vec<RawQrHit>,
) {
    use rxing::common::{GlobalHistogramBinarizer, HybridBinarizer};
    use rxing::multi::qrcode::QRCodeMultiReader;
    use rxing::multi::MultipleBarcodeReader;
    use rxing::{BarcodeFormat, BinaryBitmap, DecodeHints, Luma8Source};
    use std::collections::HashSet;

    let mut formats = HashSet::new();
    formats.insert(BarcodeFormat::QR_CODE);
    let hints = DecodeHints {
        TryHarder: Some(true),
        PossibleFormats: Some(formats),
        AlsoInverted: Some(true),
        ..Default::default()
    };

    let mut reader = QRCodeMultiReader::default();

    let mut push_results = |results: Vec<rxing::RXingResult>| {
        for res in results {
            let content = res.getText().to_string();
            if content.is_empty() {
                continue;
            }
            let (x, y, width, height) = map_rxing_points_to_original(
                res.getPoints(),
                offset_x,
                offset_y,
                scale_x,
                scale_y,
                img_w,
                img_h,
            );
            out.push(RawQrHit {
                content,
                x,
                y,
                width,
                height,
            });
        }
    };

    if let Ok(source) = Luma8Source::new_with_slice(gray.as_raw(), gray.width(), gray.height()) {
        let mut bitmap = BinaryBitmap::new(HybridBinarizer::new(source));
        if let Ok(results) = reader.decode_multiple_with_hints(&mut bitmap, &hints) {
            push_results(results);
        }
    }

    if let Ok(source) = Luma8Source::new_with_slice(gray.as_raw(), gray.width(), gray.height()) {
        let mut bitmap = BinaryBitmap::new(GlobalHistogramBinarizer::new(source));
        if let Ok(results) = reader.decode_multiple_with_hints(&mut bitmap, &hints) {
            push_results(results);
        }
    }
}

fn collect_rxing_qrs(gray: &GrayImage, out: &mut Vec<RawQrHit>) {
    let img_w = gray.width();
    let img_h = gray.height();

    let (base, sx, sy) = match downscale_if_large(gray, 1600) {
        Some(scaled) => {
            let sx = f64::from(img_w) / f64::from(scaled.width().max(1));
            let sy = f64::from(img_h) / f64::from(scaled.height().max(1));
            (scaled, sx, sy)
        }
        None => (gray.clone(), 1.0, 1.0),
    };

    run_rxing_pass(&base, 0, 0, sx, sy, img_w, img_h, out);

    let eroded_1 = erode_dark_cross_3x3(&base);
    run_rxing_pass(&eroded_1, 0, 0, sx, sy, img_w, img_h, out);
    let eroded_2 = erode_dark_cross_3x3(&eroded_1);
    run_rxing_pass(&eroded_2, 0, 0, sx, sy, img_w, img_h, out);

    let inverted = invert_gray(&base);
    run_rxing_pass(&inverted, 0, 0, sx, sy, img_w, img_h, out);

    if img_w >= 700 && img_h >= 700 {
        let tile_w = ((u64::from(img_w) * 60) / 100).max(320) as u32;
        let tile_h = ((u64::from(img_h) * 60) / 100).max(320) as u32;
        let xs = [0, img_w.saturating_sub(tile_w)];
        let ys = [0, img_h.saturating_sub(tile_h)];
        for &ty in &ys {
            for &tx in &xs {
                let crop_w = tile_w.min(img_w.saturating_sub(tx));
                let crop_h = tile_h.min(img_h.saturating_sub(ty));
                if crop_w < 64 || crop_h < 64 {
                    continue;
                }
                let cropped = imageops::crop_imm(gray, tx, ty, crop_w, crop_h).to_image();
                let (tile, tsx, tsy) = match downscale_if_large(&cropped, 1000) {
                    Some(scaled) => {
                        let tsx = f64::from(crop_w) / f64::from(scaled.width().max(1));
                        let tsy = f64::from(crop_h) / f64::from(scaled.height().max(1));
                        (scaled, tsx, tsy)
                    }
                    None => (cropped, 1.0, 1.0),
                };
                run_rxing_pass(&tile, tx, ty, tsx, tsy, img_w, img_h, out);
                let tile_eroded_1 = erode_dark_cross_3x3(&tile);
                run_rxing_pass(&tile_eroded_1, tx, ty, tsx, tsy, img_w, img_h, out);
                let tile_eroded_2 = erode_dark_cross_3x3(&tile_eroded_1);
                run_rxing_pass(&tile_eroded_2, tx, ty, tsx, tsy, img_w, img_h, out);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FinderTriad {
    tl: (f64, f64),
    tr: (f64, f64),
    bl: (f64, f64),
    mod_size: f64,
}

#[derive(Debug, Clone, Copy)]
struct CandidateBox {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    triad: Option<FinderTriad>,
}

fn boxes_overlap_heavily(ax: u32, ay: u32, aw: u32, ah: u32, bx: u32, by: u32, bw: u32, bh: u32) -> bool {
    let ax2 = ax.saturating_add(aw);
    let ay2 = ay.saturating_add(ah);
    let bx2 = bx.saturating_add(bw);
    let by2 = by.saturating_add(bh);

    let ix0 = ax.max(bx);
    let iy0 = ay.max(by);
    let ix1 = ax2.min(bx2);
    let iy1 = ay2.min(by2);
    if ix1 > ix0 && iy1 > iy0 {
        let inter = f64::from(ix1 - ix0) * f64::from(iy1 - iy0);
        let min_area = (f64::from(aw) * f64::from(ah))
            .min(f64::from(bw) * f64::from(bh))
            .max(1.0);
        if inter / min_area >= 0.35 {
            return true;
        }
    }
    false
}

fn push_unique_candidate(candidates: &mut Vec<CandidateBox>, cand: CandidateBox) {
    if cand.width < 28 || cand.height < 28 {
        return;
    }
    if candidates
        .iter()
        .any(|c| boxes_overlap_heavily(c.x, c.y, c.width, c.height, cand.x, cand.y, cand.width, cand.height))
    {
        return;
    }
    candidates.push(cand);
}

fn collect_rxing_finder_candidates(
    gray: &GrayImage,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
    candidates: &mut Vec<CandidateBox>,
) {
    use rxing::common::{GlobalHistogramBinarizer, HybridBinarizer};
    use rxing::multi::qrcode::detector::MultiFinderPatternFinder;
    use rxing::{BinaryBitmap, DecodeHints, Luma8Source, Point};

    let hints = DecodeHints {
        TryHarder: Some(true),
        ..Default::default()
    };

    let mut scan_matrix = |matrix: &rxing::common::BitMatrix| {
        let mut finder = MultiFinderPatternFinder::new(matrix, None);
        let Ok(infos) = finder.findMulti(&hints) else {
            return;
        };
        for info in infos {
            let tl = Point::from(info.getTopLeft());
            let tr = Point::from(info.getTopRight());
            let bl = Point::from(info.getBottomLeft());
            let br_x = tr.x + bl.x - tl.x;
            let br_y = tr.y + bl.y - tl.y;

            let min_x = tl.x.min(tr.x).min(bl.x).min(br_x);
            let min_y = tl.y.min(tr.y).min(bl.y).min(br_y);
            let max_x = tl.x.max(tr.x).max(bl.x).max(br_x);
            let max_y = tl.y.max(tr.y).max(bl.y).max(br_y);

            let mod_size = (info.getTopLeft().getEstimatedModuleSize()
                + info.getTopRight().getEstimatedModuleSize()
                + info.getBottomLeft().getEstimatedModuleSize())
                / 3.0;
            let span = (max_x - min_x).max(max_y - min_y).max(1.0);
            let margin = (mod_size * 7.5).max(span * 0.22);

            let x0 = (f64::from((min_x - margin).max(0.0)) * scale_x)
                .floor()
                .clamp(0.0, f64::from(img_w.saturating_sub(1))) as u32;
            let y0 = (f64::from((min_y - margin).max(0.0)) * scale_y)
                .floor()
                .clamp(0.0, f64::from(img_h.saturating_sub(1))) as u32;
            let x1 = (f64::from(max_x + margin) * scale_x)
                .ceil()
                .clamp(f64::from(x0.saturating_add(1)), f64::from(img_w)) as u32;
            let y1 = (f64::from(max_y + margin) * scale_y)
                .ceil()
                .clamp(f64::from(y0.saturating_add(1)), f64::from(img_h)) as u32;

            push_unique_candidate(
                candidates,
                CandidateBox {
                    x: x0,
                    y: y0,
                    width: x1.saturating_sub(x0),
                    height: y1.saturating_sub(y0),
                    triad: Some(FinderTriad {
                        tl: (f64::from(tl.x) * scale_x, f64::from(tl.y) * scale_y),
                        tr: (f64::from(tr.x) * scale_x, f64::from(tr.y) * scale_y),
                        bl: (f64::from(bl.x) * scale_x, f64::from(bl.y) * scale_y),
                        mod_size: f64::from(mod_size) * (scale_x + scale_y) * 0.5,
                    }),
                },
            );
        }
    };

    if let Ok(source) = Luma8Source::new_with_slice(gray.as_raw(), gray.width(), gray.height()) {
        let bitmap = BinaryBitmap::new(HybridBinarizer::new(source));
        let matrix = bitmap.get_black_matrix();
        scan_matrix(matrix);
    }
    if let Ok(source) = Luma8Source::new_with_slice(gray.as_raw(), gray.width(), gray.height()) {
        let bitmap = BinaryBitmap::new(GlobalHistogramBinarizer::new(source));
        let matrix = bitmap.get_black_matrix();
        scan_matrix(matrix);
    }
}

fn collect_rqrr_grid_candidates(
    gray: &GrayImage,
    scale_x: f64,
    scale_y: f64,
    img_w: u32,
    img_h: u32,
    candidates: &mut Vec<CandidateBox>,
) {
    let mut prepared = rqrr::PreparedImage::prepare(gray.clone());
    for grid in prepared.detect_grids() {
        let (bx, by, bw, bh) =
            map_bounds_to_original(&grid.bounds, 0, 0, 0, scale_x, scale_y, img_w, img_h);
        let pad_x = (bw / 5).max(16);
        let pad_y = (bh / 5).max(16);
        let x0 = bx.saturating_sub(pad_x);
        let y0 = by.saturating_sub(pad_y);
        let x1 = bx.saturating_add(bw).saturating_add(pad_x).min(img_w);
        let y1 = by.saturating_add(bh).saturating_add(pad_y).min(img_h);
        push_unique_candidate(
            candidates,
            CandidateBox {
                x: x0,
                y: y0,
                width: x1.saturating_sub(x0),
                height: y1.saturating_sub(y0),
                triad: None,
            },
        );
    }
}

fn sample_gray_patch(gray: &GrayImage, cx: f64, cy: f64, radius: i32) -> (f64, u8, u8) {
    let w = gray.width() as i32;
    let h = gray.height() as i32;
    let raw = gray.as_raw();
    let stride = gray.width() as usize;
    let ix = cx.round() as i32;
    let iy = cy.round() as i32;
    let step = if radius > 5 { 2 } else { 1 };

    let mut sum = 0u64;
    let mut count = 0u64;
    let mut min_v = 255u8;
    let mut max_v = 0u8;

    let mut dy = -radius;
    while dy <= radius {
        let py = iy + dy;
        if py >= 0 && py < h {
            let row = (py as usize) * stride;
            let mut dx = -radius;
            while dx <= radius {
                let px = ix + dx;
                if px >= 0 && px < w {
                    let v = raw[row + px as usize];
                    sum += u64::from(v);
                    count += 1;
                    if v < min_v {
                        min_v = v;
                    }
                    if v > max_v {
                        max_v = v;
                    }
                }
                dx += step;
            }
        }
        dy += step;
    }

    if count == 0 {
        (255.0, 255, 255)
    } else {
        (sum as f64 / count as f64, min_v, max_v)
    }
}

fn decode_affine_from_triad(
    gray: &GrayImage,
    triad: FinderTriad,
    img_w: u32,
    img_h: u32,
    out: &mut Vec<RawQrHit>,
) {
    use rxing::common::BitMatrix;
    use rxing::qrcode::decoder::qrcode_decoder;

    let dist_x = (triad.tr.0 - triad.tl.0).hypot(triad.tr.1 - triad.tl.1);
    let dist_y = (triad.bl.0 - triad.tl.0).hypot(triad.bl.1 - triad.tl.1);
    if dist_x < 14.0 || dist_y < 14.0 || triad.mod_size < 1.0 {
        return;
    }

    let est_d = ((dist_x + dist_y) / (2.0 * triad.mod_size)).round() as i32 + 7;
    let d0 = ((est_d - 21 + 2).div_euclid(4) * 4 + 21).clamp(21, 177);

    let mut candidate_dims = Vec::with_capacity(5);
    for delta in [0, -4, 4, -8, 8] {
        let d = d0 + delta;
        if (21..=177).contains(&d) && !candidate_dims.contains(&(d as u32)) {
            candidate_dims.push(d as u32);
        }
    }

    for dim in candidate_dims {
        let span = f64::from(dim - 7);
        let ux = (triad.tr.0 - triad.tl.0) / span;
        let uy = (triad.tr.1 - triad.tl.1) / span;
        let vx = (triad.bl.0 - triad.tl.0) / span;
        let vy = (triad.bl.1 - triad.tl.1) / span;
        let ox = triad.tl.0 - 3.0 * ux - 3.0 * vx;
        let oy = triad.tl.1 - 3.0 * uy - 3.0 * vy;

        let mod_px = (ux.hypot(uy) + vx.hypot(vy)) * 0.5;
        let max_radius = (mod_px * 0.36).floor().clamp(0.0, 16.0);
        let radius = (mod_px * 0.28).round().clamp(0.0, max_radius) as i32;

        let total = (dim * dim) as usize;
        let mut samples = Vec::with_capacity(total);
        for row in 0..dim {
            let rf = f64::from(row);
            for col in 0..dim {
                let cf = f64::from(col);
                let cx = ox + cf * ux + rf * vx;
                let cy = oy + cf * uy + rf * vy;
                samples.push(sample_gray_patch(gray, cx, cy, radius));
            }
        }

        let dim_usize = dim as usize;
        let mut center_sum = 0.0;
        let mut center_cnt = 0.0;
        let mut ring_sum = 0.0;
        let mut ring_cnt = 0.0;
        for (fx, fy) in [(0usize, 0usize), (dim_usize - 7, 0), (0, dim_usize - 7)] {
            for dr in 1..=5 {
                for dc in 1..=5 {
                    let avg = samples[(fy + dr) * dim_usize + (fx + dc)].0;
                    if (2..=4).contains(&dr) && (2..=4).contains(&dc) {
                        center_sum += avg;
                        center_cnt += 1.0;
                    } else {
                        ring_sum += avg;
                        ring_cnt += 1.0;
                    }
                }
            }
        }

        let center_luma = center_sum / center_cnt;
        let ring_luma = ring_sum / ring_cnt;
        if (ring_luma - center_luma).abs() < 15.0 {
            continue;
        }
        let inverted = center_luma > ring_luma;
        let dark_ref = center_luma.min(ring_luma);
        let light_ref = center_luma.max(ring_luma);
        let range = light_ref - dark_ref;

        let modes: [(bool, f64); 6] = [
            (false, 0.50),
            (false, 0.65),
            (false, 0.35),
            (true, 0.62),
            (true, 0.78),
            (true, 0.42),
        ];

        for (use_extremum, ratio) in modes {
            let threshold = dark_ref + range * ratio;
            let Ok(mut bits) = BitMatrix::new(dim, dim) else {
                continue;
            };
            for row in 0..dim {
                let row_off = (row as usize) * dim_usize;
                for col in 0..dim {
                    let (avg, min_v, max_v) = samples[row_off + col as usize];
                    let val = if use_extremum {
                        f64::from(if inverted { max_v } else { min_v })
                    } else {
                        avg
                    };
                    let is_dark = if inverted {
                        val > threshold
                    } else {
                        val < threshold
                    };
                    if is_dark {
                        bits.set(col, row);
                    }
                }
            }

            if let Ok(decoded) = qrcode_decoder::decode_bitmatrix(&bits) {
                let content = decoded.getText().to_string();
                if !content.is_empty() {
                    let x0 = ox
                        .min(ox + f64::from(dim) * ux)
                        .min(ox + f64::from(dim) * vx)
                        .min(ox + f64::from(dim) * (ux + vx))
                        .floor()
                        .clamp(0.0, f64::from(img_w.saturating_sub(1))) as u32;
                    let y0 = oy
                        .min(oy + f64::from(dim) * uy)
                        .min(oy + f64::from(dim) * vy)
                        .min(oy + f64::from(dim) * (uy + vy))
                        .floor()
                        .clamp(0.0, f64::from(img_h.saturating_sub(1))) as u32;
                    let x1 = ox
                        .max(ox + f64::from(dim) * ux)
                        .max(ox + f64::from(dim) * vx)
                        .max(ox + f64::from(dim) * (ux + vx))
                        .ceil()
                        .clamp(f64::from(x0.saturating_add(1)), f64::from(img_w)) as u32;
                    let y1 = oy
                        .max(oy + f64::from(dim) * uy)
                        .max(oy + f64::from(dim) * vy)
                        .max(oy + f64::from(dim) * (uy + vy))
                        .ceil()
                        .clamp(f64::from(y0.saturating_add(1)), f64::from(img_h)) as u32;

                    out.push(RawQrHit {
                        content,
                        x: x0,
                        y: y0,
                        width: x1.saturating_sub(x0).max(1),
                        height: y1.saturating_sub(y0).max(1),
                    });
                    return;
                }
            }
        }
    }
}

fn decode_unresolved_finder_rois(
    image: &RgbaImage,
    gray: &GrayImage,
    use_macos_vision: bool,
    out: &mut Vec<RawQrHit>,
) {
    let img_w = image.width();
    let img_h = image.height();

    let (base, sx, sy) = match downscale_if_large(gray, 1600) {
        Some(scaled) => {
            let sx = f64::from(img_w) / f64::from(scaled.width().max(1));
            let sy = f64::from(img_h) / f64::from(scaled.height().max(1));
            (scaled, sx, sy)
        }
        None => (gray.clone(), 1.0, 1.0),
    };

    let mut candidates = Vec::new();
    collect_rxing_finder_candidates(&base, sx, sy, img_w, img_h, &mut candidates);
    let eroded = erode_dark_cross_3x3(&base);
    collect_rxing_finder_candidates(&eroded, sx, sy, img_w, img_h, &mut candidates);
    let inverted = invert_gray(&base);
    collect_rxing_finder_candidates(&inverted, sx, sy, img_w, img_h, &mut candidates);
    collect_rqrr_grid_candidates(&base, sx, sy, img_w, img_h, &mut candidates);
    collect_rqrr_grid_candidates(&eroded, sx, sy, img_w, img_h, &mut candidates);

    let mut processed = 0usize;
    for cand in candidates {
        if processed >= 12 {
            break;
        }
        if out.iter().any(|hit| {
            boxes_overlap_heavily(
                hit.x,
                hit.y,
                hit.width,
                hit.height,
                cand.x,
                cand.y,
                cand.width,
                cand.height,
            )
        }) {
            continue;
        }
        processed += 1;

        let roi_gray = imageops::crop_imm(gray, cand.x, cand.y, cand.width, cand.height).to_image();
        let before = out.len();

        #[cfg(target_os = "macos")]
        if use_macos_vision {
            let roi_rgba =
                imageops::crop_imm(image, cand.x, cand.y, cand.width, cand.height).to_image();
            if let Ok(png_bytes) = crate::capture::encode_png_fast(&roi_rgba) {
                run_macos_vision_on_png(
                    &png_bytes, cand.x, cand.y, cand.width, cand.height, img_w, img_h, out,
                );
            }
            if out.len() == before {
                for target in [400u32, 480u32, 640u32] {
                    let norm = resize_gray_to_longest(&roi_gray, target);
                    let e1 = erode_dark_cross_3x3(&norm);
                    if let Ok(png_bytes) = encode_gray_png_fast(&e1) {
                        run_macos_vision_on_png(
                            &png_bytes, cand.x, cand.y, cand.width, cand.height, img_w, img_h, out,
                        );
                    }
                    if out.len() > before {
                        break;
                    }
                    let e2 = erode_dark_cross_3x3(&e1);
                    if let Ok(png_bytes) = encode_gray_png_fast(&e2) {
                        run_macos_vision_on_png(
                            &png_bytes, cand.x, cand.y, cand.width, cand.height, img_w, img_h, out,
                        );
                    }
                    if out.len() > before {
                        break;
                    }
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = use_macos_vision;

        if out.len() == before
            && let Some(triad) = cand.triad
        {
            decode_affine_from_triad(gray, triad, img_w, img_h, out);
        }

        if out.len() == before {
            run_rxing_pass(&roi_gray, cand.x, cand.y, 1.0, 1.0, img_w, img_h, out);
            let e1 = erode_dark_cross_3x3(&roi_gray);
            run_rxing_pass(&e1, cand.x, cand.y, 1.0, 1.0, img_w, img_h, out);
            let e2 = erode_dark_cross_3x3(&e1);
            run_rxing_pass(&e2, cand.x, cand.y, 1.0, 1.0, img_w, img_h, out);
            let inv = invert_gray(&roi_gray);
            run_rxing_pass(&inv, cand.x, cand.y, 1.0, 1.0, img_w, img_h, out);
        }

        if out.len() == before {
            collect_variants(
                &roi_gray, cand.x, cand.y, 1.0, 1.0, img_w, img_h, true, out,
            );
        }
    }
}

fn decode_qr_from_rgba_with_options(image: &RgbaImage, use_macos_vision: bool) -> Vec<QrMatch> {
    let img_w = image.width();
    let img_h = image.height();
    if img_w == 0 || img_h == 0 {
        return Vec::new();
    }
    let flattened = flatten_rgba_for_qr(image);
    let image = flattened.as_ref();
    let mut raw_hits = Vec::new();
    let gray = rgba_to_luma(image);

    #[cfg(target_os = "macos")]
    if use_macos_vision {
        collect_macos_vision_qrs(image, &gray, &mut raw_hits);
    }

    collect_rxing_qrs(&gray, &mut raw_hits);

    if let Some(scaled) = downscale_if_large(&gray, 1600) {
        let sx = f64::from(img_w) / f64::from(scaled.width().max(1));
        let sy = f64::from(img_h) / f64::from(scaled.height().max(1));
        collect_variants(&scaled, 0, 0, sx, sy, img_w, img_h, true, &mut raw_hits);

        if let Some(hi) = downscale_if_large(&gray, 2400) {
            let hsx = f64::from(img_w) / f64::from(hi.width().max(1));
            let hsy = f64::from(img_h) / f64::from(hi.height().max(1));
            raw_hits.extend(decode_from_gray_mapped(
                &hi, 0, 0, 0, hsx, hsy, img_w, img_h,
            ));
        } else {
            raw_hits.extend(decode_from_gray_mapped(
                &gray, 0, 0, 0, 1.0, 1.0, img_w, img_h,
            ));
        }
    } else {
        collect_variants(&gray, 0, 0, 1.0, 1.0, img_w, img_h, true, &mut raw_hits);
    }

    collect_overlapping_tiles(&gray, &mut raw_hits);
    decode_unresolved_finder_rois(image, &gray, use_macos_vision, &mut raw_hits);
    deduplicate_and_sort_hits(raw_hits)
}

pub fn decode_qr_from_rgba(image: &RgbaImage) -> Vec<QrMatch> {
    decode_qr_from_rgba_with_options(image, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use qrcode::QrCode;

    fn render_qr_rgba(data: &str, module_px: u32, fg: Rgba<u8>, bg: Rgba<u8>) -> RgbaImage {
        let code = QrCode::new(data.as_bytes()).expect("failed to encode QR");
        let quiet = 4u32;
        let modules = code.width() as u32;
        let size = (modules + quiet * 2) * module_px;
        let mut img = RgbaImage::from_pixel(size, size, bg);
        for my in 0..modules {
            for mx in 0..modules {
                let is_dark = matches!(code[(mx as usize, my as usize)], qrcode::Color::Dark);
                let color = if is_dark { fg } else { bg };
                let x0 = (mx + quiet) * module_px;
                let y0 = (my + quiet) * module_px;
                for dy in 0..module_px {
                    for dx in 0..module_px {
                        img.put_pixel(x0 + dx, y0 + dy, color);
                    }
                }
            }
        }
        img
    }

    #[test]
    fn decodes_korean_text_qr() {
        let img = render_qr_rgba(
            "안녕하세요 GodseonSnap",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        let hits = decode_qr_from_rgba(&img);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].content, "안녕하세요 GodseonSnap");
        assert!(!hits[0].is_url);
    }

    #[test]
    fn decodes_url_qr_and_marks_is_url() {
        let url = "https://github.com/afy0817/GodseonSnap";
        let img = render_qr_rgba(url, 6, Rgba([0, 0, 0, 255]), Rgba([255, 255, 255, 255]));
        let hits = decode_qr_from_rgba(&img);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].content, url);
        assert!(hits[0].is_url);
    }

    #[test]
    fn decodes_low_contrast_qr() {
        let img = render_qr_rgba(
            "low-contrast-ok",
            6,
            Rgba([140, 140, 140, 255]),
            Rgba([205, 205, 205, 255]),
        );
        let hits = decode_qr_from_rgba(&img);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].content, "low-contrast-ok");
    }

    #[test]
    fn decodes_inverted_dark_mode_qr() {
        let img = render_qr_rgba(
            "dark-mode-qr",
            6,
            Rgba([245, 245, 245, 255]),
            Rgba([15, 15, 18, 255]),
        );
        let hits = decode_qr_from_rgba(&img);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].content, "dark-mode-qr");
    }

    #[test]
    fn decodes_hidpi_large_qr() {
        let img = render_qr_rgba(
            "hidpi-4k-qr",
            52,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        assert!(img.width() > 1400);
        let hits = decode_qr_from_rgba(&img);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].content, "hidpi-4k-qr");
    }

    #[test]
    fn decodes_qr_without_quiet_zone() {
        let code = QrCode::new(b"https://github.com/afy0817/GodseonSnap").expect("qr");
        let modules = code.width() as u32;
        let module_px = 10u32;
        let mut img = RgbaImage::from_pixel(
            modules * module_px,
            modules * module_px,
            Rgba([255, 255, 255, 255]),
        );
        for my in 0..modules {
            for mx in 0..modules {
                if matches!(code[(mx as usize, my as usize)], qrcode::Color::Dark) {
                    for dy in 0..module_px {
                        for dx in 0..module_px {
                            img.put_pixel(
                                mx * module_px + dx,
                                my * module_px + dy,
                                Rgba([0, 0, 0, 255]),
                            );
                        }
                    }
                }
            }
        }
        let hits = decode_qr_from_rgba(&img);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].content, "https://github.com/afy0817/GodseonSnap");
        assert!(hits[0].is_url);
    }

    #[test]
    fn decodes_multiple_qrs_in_single_capture_in_reading_order() {
        let mut canvas = RgbaImage::from_pixel(1100, 900, Rgba([238, 240, 244, 255]));
        let qr_tl = render_qr_rgba(
            "https://example.com/first",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        let qr_tr = render_qr_rgba(
            "두번째 한글 QR",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        let qr_bl = render_qr_rgba(
            "third-dark-mode-qr",
            6,
            Rgba([245, 245, 245, 255]),
            Rgba([16, 18, 22, 255]),
        );
        let qr_br = render_qr_rgba(
            "https://github.com/afy0817/GodseonSnap",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );

        imageops::overlay(&mut canvas, &qr_tl, 60, 50);
        imageops::overlay(&mut canvas, &qr_tr, 620, 65);
        imageops::overlay(&mut canvas, &qr_bl, 70, 500);
        imageops::overlay(&mut canvas, &qr_br, 610, 490);

        let hits = decode_qr_from_rgba(&canvas);
        let contents: Vec<&str> = hits.iter().map(|h| h.content.as_str()).collect();
        assert_eq!(
            contents,
            vec![
                "https://example.com/first",
                "두번째 한글 QR",
                "third-dark-mode-qr",
                "https://github.com/afy0817/GodseonSnap",
            ]
        );
        assert!(hits[0].x < hits[1].x);
        assert!(hits[0].y < hits[2].y);
        assert!(hits[2].x < hits[3].x);
        assert!(hits.iter().all(|h| h.width > 40 && h.height > 40));
    }

    #[test]
    fn decodes_mixed_large_and_small_qrs_on_hidpi_canvas() {
        let mut canvas = RgbaImage::from_pixel(3000, 2000, Rgba([245, 246, 250, 255]));
        let qr_large = render_qr_rgba(
            "large-qr-main",
            22,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        let qr_small_a = render_qr_rgba(
            "small-qr-alpha",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        let qr_small_b = render_qr_rgba(
            "small-qr-beta",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );

        imageops::overlay(&mut canvas, &qr_large, 160, 180);
        imageops::overlay(&mut canvas, &qr_small_a, 2400, 220);
        imageops::overlay(&mut canvas, &qr_small_b, 2380, 1520);

        let hits = decode_qr_from_rgba(&canvas);
        let contents: Vec<&str> = hits.iter().map(|h| h.content.as_str()).collect();
        assert_eq!(contents.len(), 3, "Expected all 3 QRs, got: {hits:?}");
        assert!(contents.contains(&"large-qr-main"));
        assert!(contents.contains(&"small-qr-alpha"));
        assert!(contents.contains(&"small-qr-beta"));
    }

    #[test]
    fn preserves_same_content_qrs_at_distinct_positions() {
        let mut canvas = RgbaImage::from_pixel(900, 400, Rgba([255, 255, 255, 255]));
        let qr = render_qr_rgba(
            "https://example.com/dup",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );
        imageops::overlay(&mut canvas, &qr, 60, 80);
        imageops::overlay(&mut canvas, &qr, 560, 80);

        let hits = decode_qr_from_rgba(&canvas);
        assert_eq!(hits.len(), 2, "Expected 2 distinct QR locations, got: {hits:?}");
        assert!(hits[0].x + 200 < hits[1].x);
    }

    #[test]
    fn decodes_chrome_dot_logo_qr_fixture() {
        let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("qr_chrome_dino.png");
        let rgba = image::open(&fixture)
            .expect("failed to open qr_chrome_dino.png fixture")
            .to_rgba8();
        let hits = decode_qr_from_rgba(&rgba);
        assert_eq!(hits.len(), 1, "Expected 1 Chrome dino QR, got: {hits:?}");
        assert_eq!(hits[0].content, "https://www.google.co.kr/");
        assert!(hits[0].is_url);
        assert!(hits[0].width > 100 && hits[0].height > 100);
    }

    #[test]
    fn decodes_google_dot_logo_qr_fixture_and_resized_variants() {
        let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("qr_google_dot_logo.jpg");
        let rgba = image::open(&fixture)
            .expect("failed to open qr_google_dot_logo.jpg fixture")
            .to_rgba8();
        let expected =
            "https://www.youtube.com/watch?v=2__b8J3V7YY&list=PLSwjWTK1h-SnU1FJ1OJk5yYWNO0QQ3H1v";

        let full_hits = decode_qr_from_rgba(&rgba);
        assert_eq!(
            full_hits.len(),
            1,
            "Expected 1 Google dot logo QR on original, got: {full_hits:?}"
        );
        assert_eq!(full_hits[0].content, expected);
        assert!(full_hits[0].is_url);

        let cp_full_hits = decode_qr_from_rgba_with_options(&rgba, false);
        assert_eq!(
            cp_full_hits.len(),
            1,
            "Expected 1 Google dot logo QR without macOS Vision on original, got: {cp_full_hits:?}"
        );
        assert_eq!(cp_full_hits[0].content, expected);

        for size in [200u32, 240, 320, 480, 640, 800] {
            let resized = imageops::resize(&rgba, size, size, FilterType::Triangle);
            let hits = decode_qr_from_rgba(&resized);
            assert_eq!(
                hits.len(),
                1,
                "Expected 1 Google dot logo QR at {size}px, got: {hits:?}"
            );
            assert_eq!(hits[0].content, expected);

            let cp_hits = decode_qr_from_rgba_with_options(&resized, false);
            assert_eq!(
                cp_hits.len(),
                1,
                "Expected 1 Google dot logo QR without macOS Vision at {size}px, got: {cp_hits:?}"
            );
            assert_eq!(cp_hits[0].content, expected);
        }
    }

    #[test]
    fn decodes_multiple_stylized_dot_logo_qrs_together() {
        let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures");
        let dino = imageops::resize(
            &image::open(fixtures.join("qr_chrome_dino.png"))
                .expect("dino fixture")
                .to_rgba8(),
            420,
            420,
            FilterType::CatmullRom,
        );
        let google = imageops::resize(
            &image::open(fixtures.join("qr_google_dot_logo.jpg"))
                .expect("google fixture")
                .to_rgba8(),
            420,
            420,
            FilterType::CatmullRom,
        );
        let plain = render_qr_rgba(
            "일반 QR 코드",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([255, 255, 255, 255]),
        );

        let mut canvas = RgbaImage::from_pixel(1400, 950, Rgba([24, 26, 32, 255]));
        imageops::overlay(&mut canvas, &dino, 60, 60);
        imageops::overlay(&mut canvas, &google, 860, 70);
        imageops::overlay(&mut canvas, &plain, 520, 560);

        let expected = vec![
            "https://www.google.co.kr/",
            "https://www.youtube.com/watch?v=2__b8J3V7YY&list=PLSwjWTK1h-SnU1FJ1OJk5yYWNO0QQ3H1v",
            "일반 QR 코드",
        ];

        let hits = decode_qr_from_rgba(&canvas);
        let contents: Vec<&str> = hits.iter().map(|h| h.content.as_str()).collect();
        assert_eq!(
            contents, expected,
            "Expected all 3 stylized + plain QRs, got: {hits:?}"
        );

        let cp_hits = decode_qr_from_rgba_with_options(&canvas, false);
        let cp_contents: Vec<&str> = cp_hits.iter().map(|h| h.content.as_str()).collect();
        assert_eq!(
            cp_contents, expected,
            "Expected all 3 stylized + plain QRs without macOS Vision, got: {cp_hits:?}"
        );
    }

    fn render_stylized_logo_qr(
        data: &str,
        module_px: u32,
        fg: Rgba<u8>,
        bg: Rgba<u8>,
        dot_modules: bool,
        logo_color: Rgba<u8>,
        logo_ratio: f32,
    ) -> RgbaImage {
        let code = QrCode::with_error_correction_level(data.as_bytes(), qrcode::EcLevel::H)
            .expect("failed to encode ECC-H QR");
        let quiet = 4u32;
        let modules = code.width() as u32;
        let size = (modules + quiet * 2) * module_px;
        let mut img = RgbaImage::from_pixel(size, size, bg);

        let is_finder = |mx: u32, my: u32| -> bool {
            (mx < 7 && my < 7)
                || (mx >= modules - 7 && my < 7)
                || (mx < 7 && my >= modules - 7)
        };

        let half = module_px as f32 * 0.5;
        let dot_r = module_px as f32 * 0.43;

        for my in 0..modules {
            for mx in 0..modules {
                if !matches!(code[(mx as usize, my as usize)], qrcode::Color::Dark) {
                    continue;
                }
                let x0 = (mx + quiet) * module_px;
                let y0 = (my + quiet) * module_px;
                let draw_dot = dot_modules && !is_finder(mx, my);
                for dy in 0..module_px {
                    for dx in 0..module_px {
                        if draw_dot {
                            let d = (dx as f32 + 0.5 - half).hypot(dy as f32 + 0.5 - half);
                            if d > dot_r {
                                continue;
                            }
                        }
                        img.put_pixel(x0 + dx, y0 + dy, fg);
                    }
                }
            }
        }

        // Overlay a generic circular white-ringed brand badge in the center.
        let center = size as f32 * 0.5;
        let qr_span = (modules * module_px) as f32;
        let outer_r = qr_span * logo_ratio * 0.5;
        let inner_r = outer_r * 0.78;
        for y in 0..size {
            for x in 0..size {
                let d = (x as f32 + 0.5 - center).hypot(y as f32 + 0.5 - center);
                if d <= inner_r {
                    img.put_pixel(x, y, logo_color);
                } else if d <= outer_r {
                    img.put_pixel(x, y, bg);
                }
            }
        }
        img
    }

    #[test]
    fn decodes_arbitrary_stylized_logo_and_colored_qrs() {
        // 1) Square modules + large green circular brand logo (Kakao/Naver-like)
        let green_logo = render_stylized_logo_qr(
            "https://example.com/brand-green-logo",
            8,
            Rgba([18, 22, 28, 255]),
            Rgba([255, 255, 255, 255]),
            false,
            Rgba([3, 199, 90, 255]),
            0.26,
        );
        for use_vision in [true, false] {
            let hits = decode_qr_from_rgba_with_options(&green_logo, use_vision);
            assert_eq!(hits.len(), 1, "green logo QR failed (vision={use_vision}): {hits:?}");
            assert_eq!(hits[0].content, "https://example.com/brand-green-logo");
        }

        // 2) Dot modules + blue brand logo
        let dot_blue_logo = render_stylized_logo_qr(
            "https://example.com/dot-blue-badge",
            10,
            Rgba([16, 24, 40, 255]),
            Rgba([255, 255, 255, 255]),
            true,
            Rgba([37, 99, 235, 255]),
            0.24,
        );
        for use_vision in [true, false] {
            let hits = decode_qr_from_rgba_with_options(&dot_blue_logo, use_vision);
            assert_eq!(hits.len(), 1, "dot blue logo QR failed (vision={use_vision}): {hits:?}");
            assert_eq!(hits[0].content, "https://example.com/dot-blue-badge");
        }

        // 3) Colored navy foreground + warm cream background + orange logo
        let colored_logo = render_stylized_logo_qr(
            "컬러 로고 QR 테스트 1234",
            10,
            Rgba([24, 58, 122, 255]),
            Rgba([252, 248, 238, 255]),
            true,
            Rgba([249, 115, 22, 255]),
            0.24,
        );
        for use_vision in [true, false] {
            let hits = decode_qr_from_rgba_with_options(&colored_logo, use_vision);
            assert_eq!(hits.len(), 1, "colored logo QR failed (vision={use_vision}): {hits:?}");
            assert_eq!(hits[0].content, "컬러 로고 QR 테스트 1234");
        }
    }

    #[test]
    fn decodes_transparent_background_dark_and_white_qrs() {
        let dark_on_transparent = render_qr_rgba(
            "https://en.m.wikipedia.org",
            6,
            Rgba([0, 0, 0, 255]),
            Rgba([0, 0, 0, 0]),
        );
        let dark_hits = decode_qr_from_rgba(&dark_on_transparent);
        assert_eq!(dark_hits.len(), 1, "dark-on-transparent failed: {dark_hits:?}");
        assert_eq!(dark_hits[0].content, "https://en.m.wikipedia.org");

        let white_on_transparent = render_qr_rgba(
            "https://example.com/white-alpha",
            6,
            Rgba([255, 255, 255, 255]),
            Rgba([0, 0, 0, 0]),
        );
        let white_hits = decode_qr_from_rgba(&white_on_transparent);
        assert_eq!(white_hits.len(), 1, "white-on-transparent failed: {white_hits:?}");
        assert_eq!(white_hits[0].content, "https://example.com/white-alpha");
    }

    #[test]
    fn url_detection_handles_edge_cases() {
        assert!(is_http_url("https://example.com/path?a=1"));
        assert!(is_http_url("http://localhost:8080"));
        assert!(!is_http_url("https://example.com with spaces"));
        assert!(!is_http_url("plain text"));
    }
}
