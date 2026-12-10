use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::imageops::FilterType as ResizeFilter;
use image::{DynamicImage, ImageEncoder, ImageFormat, ImageReader, RgbImage};
use rayon::prelude::*;

use crate::model::{CoreError, DecodedImage, HistogramData, LoadedImageBundle, LoadedImageMeta};
use crate::raw_preview::{
    extract_raw_preview_bytes, is_raw_extension, read_exif_orientation_from_jpeg,
};

pub const DEFAULT_PREVIEW_MAX_DIM: u32 = 1080;
pub const DEFAULT_FAST_PROXY_MAX_DIM: u32 = 720;
pub const DEFAULT_THUMB_MAX_DIM: u32 = 320;
pub const DEFAULT_ANALYSIS_MAX_DIM: u32 = 384;
pub const MWF1_MAGIC: &[u8; 4] = b"MWF1";
pub const MWF1_HEADER_BYTES: usize = 4112;

#[derive(Debug, Clone, Copy)]
pub struct ComparisonPanel<'a> {
    pub label: &'a str,
    pub width: u32,
    pub height: u32,
    pub rgb: &'a [u8],
}

fn apply_exif_orientation(img: DynamicImage, orientation: Option<u16>) -> DynamicImage {
    match orientation {
        Some(2) => img.fliph(),
        Some(3) => img.rotate180(),
        Some(4) => img.flipv(),
        Some(5) => img.rotate90().fliph(),
        Some(6) => img.rotate90(),
        Some(7) => img.rotate270().fliph(),
        Some(8) => img.rotate270(),
        _ => img,
    }
}

fn scaled_dimensions(width: u32, height: u32, max_dim: u32) -> (u32, u32) {
    let limit = max_dim.max(16);
    if width <= limit && height <= limit {
        return (width, height);
    }
    let scale = (f64::from(limit) / f64::from(width)).min(f64::from(limit) / f64::from(height));
    let nw = ((f64::from(width) * scale).round() as u32).max(1);
    let nh = ((f64::from(height) * scale).round() as u32).max(1);
    (nw, nh)
}

/// Parallel RGB24 resizer: integer box averaging for >=2x downscales, fixed-point bilinear otherwise.
pub fn fast_resize_rgb(
    src_rgb: &[u8],
    sw: u32,
    sh: u32,
    nw: u32,
    nh: u32,
) -> Result<Vec<u8>, CoreError> {
    if sw == 0 || sh == 0 || nw == 0 || nh == 0 {
        return Err(CoreError::InvalidInput(
            "Resize source and target dimensions must be greater than zero.".to_string(),
        ));
    }
    let sw_u = sw as usize;
    let sh_u = sh as usize;
    let nw_u = nw as usize;
    let nh_u = nh as usize;
    let src_stride = sw_u
        .checked_mul(3)
        .ok_or_else(|| CoreError::InvalidInput("Source stride overflow.".to_string()))?;
    let src_needed = src_stride
        .checked_mul(sh_u)
        .ok_or_else(|| CoreError::InvalidInput("Source buffer size overflow.".to_string()))?;
    if src_rgb.len() < src_needed {
        return Err(CoreError::InvalidInput(format!(
            "Source RGB buffer too small: got {} bytes, expected at least {src_needed}.",
            src_rgb.len()
        )));
    }
    let dst_stride = nw_u
        .checked_mul(3)
        .ok_or_else(|| CoreError::InvalidInput("Target stride overflow.".to_string()))?;
    let dst_total = dst_stride
        .checked_mul(nh_u)
        .ok_or_else(|| CoreError::InvalidInput("Target buffer size overflow.".to_string()))?;

    if sw_u == nw_u && sh_u == nh_u {
        return Ok(src_rgb[..src_needed].to_vec());
    }

    let mut dst = vec![0u8; dst_total];

    if sw_u >= nw_u * 2 && sh_u >= nh_u * 2 {
        let x_bounds: Vec<(usize, usize)> = (0..nw_u)
            .map(|ox| {
                let x0 = (ox * sw_u) / nw_u;
                let x1 = (((ox + 1) * sw_u) / nw_u).max(x0 + 1).min(sw_u);
                (x0, x1)
            })
            .collect();

        dst.par_chunks_mut(dst_stride)
            .enumerate()
            .for_each(|(oy, out_row)| {
                let y0 = (oy * sh_u) / nh_u;
                let y1 = (((oy + 1) * sh_u) / nh_u).max(y0 + 1).min(sh_u);
                let y_span = (y1 - y0) as u32;

                for (ox, &(x0, x1)) in x_bounds.iter().enumerate() {
                    let count = y_span * ((x1 - x0) as u32);
                    let half = count / 2;
                    let mut sr = 0u32;
                    let mut sg = 0u32;
                    let mut sb = 0u32;

                    for sy in y0..y1 {
                        let row = &src_rgb[sy * src_stride..(sy + 1) * src_stride];
                        for sx in x0..x1 {
                            let off = sx * 3;
                            sr += u32::from(row[off]);
                            sg += u32::from(row[off + 1]);
                            sb += u32::from(row[off + 2]);
                        }
                    }

                    let out_off = ox * 3;
                    out_row[out_off] = ((sr + half) / count) as u8;
                    out_row[out_off + 1] = ((sg + half) / count) as u8;
                    out_row[out_off + 2] = ((sb + half) / count) as u8;
                }
            });
    } else {
        let max_sx = sw_u - 1;
        let max_sy = sh_u - 1;
        let x_lut: Vec<(usize, usize, u32)> = (0..nw_u)
            .map(|ox| {
                let src_x = (((ox as f64) + 0.5) * (sw_u as f64) / (nw_u as f64) - 0.5)
                    .clamp(0.0, max_sx as f64);
                let x0 = src_x.floor() as usize;
                let x1 = (x0 + 1).min(max_sx);
                let wx = ((src_x - (x0 as f64)) * 256.0 + 0.5).floor() as u32;
                (x0 * 3, x1 * 3, wx.min(256))
            })
            .collect();

        dst.par_chunks_mut(dst_stride)
            .enumerate()
            .for_each(|(oy, out_row)| {
                let src_y = (((oy as f64) + 0.5) * (sh_u as f64) / (nh_u as f64) - 0.5)
                    .clamp(0.0, max_sy as f64);
                let y0 = src_y.floor() as usize;
                let y1 = (y0 + 1).min(max_sy);
                let wy = (((src_y - (y0 as f64)) * 256.0 + 0.5).floor() as u32).min(256);
                let inv_wy = 256 - wy;

                let row0 = &src_rgb[y0 * src_stride..(y0 + 1) * src_stride];
                let row1 = &src_rgb[y1 * src_stride..(y1 + 1) * src_stride];

                for (ox, &(x0_off, x1_off, wx)) in x_lut.iter().enumerate() {
                    let inv_wx = 256 - wx;
                    let out_off = ox * 3;
                    for c in 0..3 {
                        let top = u32::from(row0[x0_off + c]) * inv_wx
                            + u32::from(row0[x1_off + c]) * wx;
                        let bot = u32::from(row1[x0_off + c]) * inv_wx
                            + u32::from(row1[x1_off + c]) * wx;
                        out_row[out_off + c] = ((top * inv_wy + bot * wy + 32_768) >> 16) as u8;
                    }
                }
            });
    }

    Ok(dst)
}

fn resize_raw_to_max(rgb: &[u8], width: u32, height: u32, max_dim: u32) -> Result<DecodedImage, CoreError> {
    let (nw, nh) = scaled_dimensions(width, height, max_dim);
    let out_rgb = fast_resize_rgb(rgb, width, height, nw, nh)?;
    Ok(DecodedImage {
        width: nw,
        height: nh,
        rgb: out_rgb,
    })
}

pub fn resize_rgb(img: &DecodedImage, max_dim: u32) -> Result<DecodedImage, CoreError> {
    let (nw, nh) = scaled_dimensions(img.width, img.height, max_dim);
    if nw == img.width && nh == img.height {
        let expected = (img.width as usize)
            .checked_mul(img.height as usize)
            .and_then(|n| n.checked_mul(3))
            .ok_or_else(|| CoreError::InvalidInput("DecodedImage dimensions overflow.".to_string()))?;
        if img.rgb.len() < expected {
            return Err(CoreError::InvalidInput(
                "DecodedImage buffer length does not match dimensions.".to_string(),
            ));
        }
        return Ok(img.clone());
    }
    let resized = fast_resize_rgb(&img.rgb, img.width, img.height, nw, nh)?;
    Ok(DecodedImage {
        width: nw,
        height: nh,
        rgb: resized,
    })
}

fn format_name(fmt: ImageFormat) -> &'static str {
    match fmt {
        ImageFormat::Jpeg => "JPEG",
        ImageFormat::Png => "PNG",
        ImageFormat::WebP => "WEBP",
        ImageFormat::Tiff => "TIFF",
        _ => "IMAGE",
    }
}

fn looks_like_raw_container(bytes: &[u8]) -> bool {
    if bytes.len() >= 16 && bytes.starts_with(b"FUJIFILMCCD-RAW ") {
        return true;
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && &bytes[8..12] == b"crx " {
        return true;
    }
    false
}

pub fn load_image_from_bytes(
    bytes: &[u8],
    file_name: &str,
    source_path: Option<String>,
    ext_or_mime_hint: Option<&str>,
    preview_max_dim: u32,
    analysis_max_dim: u32,
) -> Result<LoadedImageBundle, CoreError> {
    if bytes.is_empty() {
        return Err(CoreError::InvalidInput("Image payload is empty.".to_string()));
    }

    let hint_ext = ext_or_mime_hint.or_else(|| Path::new(file_name).extension().and_then(|s| s.to_str()));
    let treat_as_raw = hint_ext.is_some_and(is_raw_extension) || looks_like_raw_container(bytes);

    let (dyn_img, format_label, is_raw) = if treat_as_raw {
        let raw_preview = extract_raw_preview_bytes(bytes, hint_ext)?;
        let decoded = image::load_from_memory_with_format(&raw_preview.jpeg_bytes, ImageFormat::Jpeg)
            .map_err(|e| CoreError::ImageDecode(format!("RAW embedded JPEG decode error: {e}")))?;
        let oriented = apply_exif_orientation(decoded, raw_preview.exif_orientation);
        (
            oriented,
            format!("{} (RAW Preview)", raw_preview.container_format),
            true,
        )
    } else {
        let reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| CoreError::ImageDecode(e.to_string()))?;

        let guessed = reader.format();
        let (decoded, fmt_label) = match guessed {
            Some(fmt @ (ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Tiff)) => {
                let img = reader
                    .decode()
                    .map_err(|e| CoreError::ImageDecode(e.to_string()))?;
                let oriented = if fmt == ImageFormat::Jpeg {
                    apply_exif_orientation(img, read_exif_orientation_from_jpeg(bytes))
                } else {
                    img
                };
                (oriented, format_name(fmt).to_string())
            }
            Some(other) => {
                return Err(CoreError::UnsupportedFormat(format!(
                    "{other:?} (supported: JPG, PNG, WEBP, TIFF, and camera RAW previews)"
                )));
            }
            None => {
                return Err(CoreError::UnsupportedFormat(
                    "Unable to detect image format from file contents.".to_string(),
                ));
            }
        };
        (decoded, fmt_label, false)
    };

    let orig_rgb = dyn_img.to_rgb8();
    let original_width = orig_rgb.width();
    let original_height = orig_rgb.height();
    let preview = resize_raw_to_max(
        orig_rgb.as_raw(),
        original_width,
        original_height,
        preview_max_dim,
    )?;
    let fast_preview = resize_rgb(&preview, DEFAULT_FAST_PROXY_MAX_DIM)?;
    let analysis_src = if analysis_max_dim <= DEFAULT_FAST_PROXY_MAX_DIM {
        &fast_preview
    } else {
        &preview
    };
    let analysis = resize_rgb(analysis_src, analysis_max_dim)?;
    let thumb = resize_rgb(&fast_preview, DEFAULT_THUMB_MAX_DIM)?;

    let meta = LoadedImageMeta {
        file_name: file_name.to_string(),
        source_path,
        format: format_label,
        is_raw,
        original_width,
        original_height,
        preview_width: preview.width,
        preview_height: preview.height,
    };

    Ok(LoadedImageBundle {
        meta,
        preview,
        fast_preview,
        thumb,
        analysis,
    })
}

pub fn load_image_from_path(
    path: &Path,
    preview_max_dim: u32,
    analysis_max_dim: u32,
) -> Result<LoadedImageBundle, CoreError> {
    if !path.exists() {
        return Err(CoreError::FileNotFound(path.display().to_string()));
    }
    let bytes = std::fs::read(path).map_err(|source| CoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("image")
        .to_string();
    let ext = path.extension().and_then(|s| s.to_str());
    load_image_from_bytes(
        &bytes,
        &file_name,
        Some(path.display().to_string()),
        ext,
        preview_max_dim,
        analysis_max_dim,
    )
}

/// Uses Fast compression with Sub filter to keep live preview IPC latency low.
pub fn encode_fast_png(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, CoreError> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "Cannot encode zero-sized image to PNG.".to_string(),
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(|| CoreError::InvalidInput("PNG buffer dimensions overflow.".to_string()))?;
    if rgb.len() < expected {
        return Err(CoreError::InvalidInput(format!(
            "RGB buffer too small for PNG encoding: got {}, expected {expected}.",
            rgb.len()
        )));
    }

    let mut buf = Vec::with_capacity(expected / 2);
    let encoder = PngEncoder::new_with_quality(&mut buf, CompressionType::Fast, FilterType::Sub);
    encoder
        .write_image(&rgb[..expected], width, height, image::ExtendedColorType::Rgb8)
        .map_err(|e| CoreError::ImageEncode(e.to_string()))?;
    Ok(buf)
}

pub fn encode_fast_jpeg(
    rgb: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<Vec<u8>, CoreError> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "Cannot encode zero-sized image to JPEG.".to_string(),
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(3))
        .ok_or_else(|| CoreError::InvalidInput("JPEG buffer dimensions overflow.".to_string()))?;
    if rgb.len() < expected {
        return Err(CoreError::InvalidInput(format!(
            "RGB buffer too small for JPEG encoding: got {}, expected {expected}.",
            rgb.len()
        )));
    }

    let q = quality.clamp(1, 100);
    let mut buf = Vec::with_capacity((expected / 8).max(4096));
    let encoder = JpegEncoder::new_with_quality(&mut buf, q);
    encoder
        .write_image(&rgb[..expected], width, height, image::ExtendedColorType::Rgb8)
        .map_err(|e| CoreError::ImageEncode(e.to_string()))?;
    Ok(buf)
}

/// Packs header (`MWF1`, width, height, total_pixels, 4x256 LE u32 histogram bins = 4112B) + raw RGBA.
pub fn pack_preview_frame_rgba(
    rgba: &[u8],
    width: u32,
    height: u32,
    histogram: &HistogramData,
) -> Vec<u8> {
    let expected_rgba = (width as usize).saturating_mul(height as usize).saturating_mul(4);
    let payload_len = rgba.len().min(expected_rgba);
    let mut packet = Vec::with_capacity(MWF1_HEADER_BYTES + payload_len);

    packet.extend_from_slice(MWF1_MAGIC);
    packet.extend_from_slice(&width.to_le_bytes());
    packet.extend_from_slice(&height.to_le_bytes());
    packet.extend_from_slice(&histogram.total_pixels.to_le_bytes());

    for bins in [&histogram.r, &histogram.g, &histogram.b, &histogram.luma] {
        for i in 0..256 {
            let v = bins.get(i).copied().unwrap_or(0);
            packet.extend_from_slice(&v.to_le_bytes());
        }
    }

    packet.extend_from_slice(&rgba[..payload_len]);
    packet
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
        '|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        ' ' => [0; 7],
        _ => [0b00000, 0b00000, 0b00000, 0b00100, 0b00000, 0b00000, 0b00000],
    }
}

fn fill_rect(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    color: [u8; 3],
) {
    let x_end = (x0 + w).min(canvas_w);
    let y_end = (y0 + h).min(canvas_h);
    for y in y0..y_end {
        for x in x0..x_end {
            let off = ((y * canvas_w + x) as usize) * 3;
            canvas[off] = color[0];
            canvas[off + 1] = color[1];
            canvas[off + 2] = color[2];
        }
    }
}

fn draw_label_text(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    start_x: u32,
    start_y: u32,
    max_width: u32,
    text: &str,
    color: [u8; 3],
) {
    let scale = 2u32;
    let char_advance = 6 * scale;
    let mut cursor_x = start_x;
    let limit_x = start_x.saturating_add(max_width);

    for ch in text.chars() {
        if cursor_x + 5 * scale > limit_x {
            break;
        }
        let rows = glyph_5x7(ch);
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    let px = cursor_x + rx * scale;
                    let py = start_y + (ry as u32) * scale;
                    fill_rect(canvas, canvas_w, canvas_h, px, py, scale, scale, color);
                }
            }
        }
        cursor_x += char_advance;
    }
}

pub fn render_comparison_strip_png(panels: &[ComparisonPanel<'_>]) -> Result<Vec<u8>, CoreError> {
    if panels.is_empty() {
        return Err(CoreError::InvalidInput(
            "At least one panel is required to render a comparison strip.".to_string(),
        ));
    }

    let target_h = 480u32;
    let header_h = 36u32;
    let gap = 12u32;
    let pad = 12u32;

    let mut resized_panels: Vec<(String, RgbImage)> = Vec::with_capacity(panels.len());
    for (idx, panel) in panels.iter().enumerate() {
        if panel.width == 0 || panel.height == 0 {
            return Err(CoreError::InvalidInput(format!(
                "Panel {idx} has zero dimensions."
            )));
        }
        let required = (panel.width as usize)
            .checked_mul(panel.height as usize)
            .and_then(|n| n.checked_mul(3))
            .ok_or_else(|| CoreError::InvalidInput("Panel dimensions overflow.".to_string()))?;
        if panel.rgb.len() < required {
            return Err(CoreError::InvalidInput(format!(
                "Panel {idx} RGB buffer is smaller than expected ({} < {required}).",
                panel.rgb.len()
            )));
        }
        let src = RgbImage::from_raw(panel.width, panel.height, panel.rgb[..required].to_vec())
            .ok_or_else(|| CoreError::InvalidInput(format!("Panel {idx} image buffer invalid.")))?;
        let scaled_w = ((f64::from(panel.width) * (f64::from(target_h) / f64::from(panel.height)))
            .round() as u32)
            .max(120);
        let resized = image::imageops::resize(&src, scaled_w, target_h, ResizeFilter::CatmullRom);
        let label = if panel.label.trim().is_empty() {
            format!("PANEL {}", idx + 1)
        } else {
            panel.label.trim().to_string()
        };
        resized_panels.push((label, resized));
    }

    let panels_w: u32 = resized_panels.iter().map(|(_, img)| img.width()).sum();
    let total_w = pad * 2 + panels_w + gap * ((resized_panels.len() as u32).saturating_sub(1));
    let total_h = pad * 2 + header_h + target_h;

    let bg_color = [18u8, 17u8, 16u8];
    let header_bg = [35u8, 33u8, 32u8];
    let accent_bar = [204u8, 50u8, 25u8];
    let text_color = [243u8, 242u8, 239u8];

    let mut canvas = vec![0u8; (total_w as usize) * (total_h as usize) * 3];
    fill_rect(&mut canvas, total_w, total_h, 0, 0, total_w, total_h, bg_color);

    let mut cur_x = pad;
    for (label, img) in &resized_panels {
        let pw = img.width();
        fill_rect(&mut canvas, total_w, total_h, cur_x, pad, pw, header_h - 4, header_bg);
        fill_rect(&mut canvas, total_w, total_h, cur_x, pad, 4, header_h - 4, accent_bar);
        draw_label_text(
            &mut canvas,
            total_w,
            total_h,
            cur_x + 12,
            pad + 9,
            pw.saturating_sub(20),
            label,
            text_color,
        );

        let img_raw = img.as_raw();
        let row_bytes = (pw as usize) * 3;
        for y in 0..target_h {
            let dst_off = (((pad + header_h + y) * total_w + cur_x) as usize) * 3;
            let src_off = (y as usize) * row_bytes;
            canvas[dst_off..dst_off + row_bytes]
                .copy_from_slice(&img_raw[src_off..src_off + row_bytes]);
        }

        cur_x += pw + gap;
    }

    encode_fast_png(&canvas, total_w, total_h)
}
