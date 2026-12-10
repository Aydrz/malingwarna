use std::collections::HashSet;
use std::path::Path;

use image::ImageFormat;

use crate::model::CoreError;

const RAW_EXTENSIONS: [&str; 10] = [
    "arw", "cr2", "cr3", "nef", "dng", "orf", "rw2", "pef", "srw", "raf",
];

const MAX_IFD_COUNT: usize = 64;
const MAX_IFD_DEPTH: u8 = 8;
const MAX_ISOBMFF_BOXES: usize = 512;

#[derive(Debug, Clone)]
pub struct RawPreviewResult {
    pub jpeg_bytes: Vec<u8>,
    pub container_format: String,
    pub exif_orientation: Option<u16>,
}

pub fn is_raw_extension(ext: &str) -> bool {
    let cleaned = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    RAW_EXTENSIONS.contains(&cleaned.as_str())
}

#[derive(Debug, Clone, Copy)]
struct JpegCandidate<'a> {
    bytes: &'a [u8],
    pixels: u64,
}

/// Returns `(width, height)` for baseline/extended/progressive JPEG (`SOF0..=SOF2`).
/// Rejects Lossless JPEG (`SOF3/7/11/15`) used for raw sensor strips in `.CR2`/`.DNG`.
fn inspect_standard_jpeg(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 16 || data[0] != 0xFF || data[1] != 0xD8 || data[2] != 0xFF {
        return None;
    }

    let mut pos = 2usize;
    let mut steps = 0usize;
    while pos + 1 < data.len() && steps < 256 {
        steps += 1;
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;

        match marker {
            0x00 | 0x01 | 0xD0..=0xD8 => continue,
            0xD9 | 0xDA => return None,
            // Baseline, extended, and progressive DCT frames
            0xC0..=0xC2 => {
                if pos + 7 > data.len() {
                    return None;
                }
                let height = u16::from_be_bytes([data[pos + 3], data[pos + 4]]) as u32;
                let width = u16::from_be_bytes([data[pos + 5], data[pos + 6]]) as u32;
                if width > 0 && height > 0 {
                    return Some((width, height));
                }
                return None;
            }
            // Reject lossless/differential SOF frames (RAW sensor data)
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            _ => {
                if pos + 2 > data.len() {
                    return None;
                }
                let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
                if seg_len < 2 {
                    return None;
                }
                pos = pos.checked_add(seg_len)?;
            }
        }
    }
    None
}

/// Slices a complete JPEG stream (`SOI..EOI`), skipping stuffed `0xFF00` bytes inside SOS scans.
fn slice_complete_jpeg(data: &[u8], start: usize) -> Option<&[u8]> {
    if start + 16 > data.len()
        || data[start] != 0xFF
        || data[start + 1] != 0xD8
        || data[start + 2] != 0xFF
    {
        return None;
    }

    let mut pos = start + 2;
    let mut in_scan = false;
    let mut marker_steps = 0usize;

    while pos + 1 < data.len() {
        if !in_scan {
            marker_steps += 1;
            if marker_steps > 512 {
                return None;
            }
            while pos < data.len() && data[pos] == 0xFF {
                pos += 1;
            }
            if pos >= data.len() {
                return None;
            }
            let marker = data[pos];
            pos += 1;

            match marker {
                0x00 | 0x01 | 0xD0..=0xD8 => continue,
                0xD9 => return Some(&data[start..pos]),
                0xDA => {
                    if pos + 2 > data.len() {
                        return None;
                    }
                    let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
                    if seg_len < 2 {
                        return None;
                    }
                    pos = pos.checked_add(seg_len)?;
                    in_scan = true;
                }
                _ => {
                    if pos + 2 > data.len() {
                        return None;
                    }
                    let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
                    if seg_len < 2 {
                        return None;
                    }
                    pos = pos.checked_add(seg_len)?;
                }
            }
        } else {
            let mut found = None;
            for (idx, &b) in data[pos..].iter().enumerate() {
                if b == 0xFF {
                    found = Some(pos + idx);
                    break;
                }
            }
            let Some(ff_pos) = found else {
                return None;
            };
            pos = ff_pos + 1;
            while pos < data.len() && data[pos] == 0xFF {
                pos += 1;
            }
            if pos >= data.len() {
                return None;
            }
            let marker = data[pos];
            pos += 1;
            match marker {
                // Byte stuffing or restart markers continue scan
                0x00 | 0xD0..=0xD7 => continue,
                0xD9 => return Some(&data[start..pos]),
                // Progressive JPEGs may emit additional DHT/SOS tables
                0xC4 | 0xDB | 0xDD | 0xDA => {
                    if pos + 2 > data.len() {
                        return None;
                    }
                    let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
                    if seg_len < 2 {
                        return None;
                    }
                    pos = pos.checked_add(seg_len)?;
                    in_scan = marker == 0xDA;
                }
                _ => {
                    in_scan = false;
                    // Rewind so outer loop interprets this marker
                    pos = pos.saturating_sub(2);
                }
            }
        }
    }

    None
}

fn scan_embedded_jpegs<'a>(data: &'a [u8], out: &mut Vec<JpegCandidate<'a>>) {
    let mut pos = 0usize;
    let mut scanned = 0usize;
    while pos + 16 < data.len() && scanned < 64 {
        let Some(rel) = data[pos..].windows(3).position(|w| {
            w[0] == 0xFF
                && w[1] == 0xD8
                && w[2] == 0xFF
        }) else {
            break;
        };
        let soi = pos + rel;
        if let Some(jpeg) = slice_complete_jpeg(data, soi) {
            scanned += 1;
            if let Some((w, h)) = inspect_standard_jpeg(jpeg) {
                out.push(JpegCandidate {
                    bytes: jpeg,
                    pixels: u64::from(w) * u64::from(h),
                });
            }
            // Jump past this JPEG so embedded EXIF thumbnails inside APP1 aren't double-counted
            pos = soi + jpeg.len();
        } else {
            pos = soi + 3;
        }
    }
}

fn push_candidate_slice<'a>(slice: &'a [u8], out: &mut Vec<JpegCandidate<'a>>) {
    if slice.len() < 16 || slice[0] != 0xFF || slice[1] != 0xD8 {
        return;
    }
    if let Some((w, h)) = inspect_standard_jpeg(slice) {
        out.push(JpegCandidate {
            bytes: slice,
            pixels: u64::from(w) * u64::from(h),
        });
    }
}

#[derive(Clone, Copy)]
enum Endian {
    Little,
    Big,
}

impl Endian {
    #[inline]
    fn u16(self, data: &[u8], off: usize) -> Option<u16> {
        let bytes = data.get(off..off.checked_add(2)?)?;
        let arr = [bytes[0], bytes[1]];
        Some(match self {
            Endian::Little => u16::from_le_bytes(arr),
            Endian::Big => u16::from_be_bytes(arr),
        })
    }

    #[inline]
    fn u32(self, data: &[u8], off: usize) -> Option<u32> {
        let bytes = data.get(off..off.checked_add(4)?)?;
        let arr = [bytes[0], bytes[1], bytes[2], bytes[3]];
        Some(match self {
            Endian::Little => u32::from_le_bytes(arr),
            Endian::Big => u32::from_be_bytes(arr),
        })
    }
}

fn read_tiff_scalar(
    data: &[u8],
    endian: Endian,
    field_type: u16,
    count: u32,
    entry_val_off: usize,
) -> Option<u32> {
    if count != 1 {
        return None;
    }
    match field_type {
        // SHORT (u16)
        3 => endian.u16(data, entry_val_off).map(u32::from),
        // LONG (u32) or IFD (13)
        4 | 13 => endian.u32(data, entry_val_off),
        _ => None,
    }
}

fn read_tiff_u32_list(
    data: &[u8],
    endian: Endian,
    field_type: u16,
    count: u32,
    entry_val_off: usize,
    max_items: usize,
) -> Vec<u32> {
    let mut out = Vec::new();
    let n = (count as usize).min(max_items);
    if n == 0 {
        return out;
    }
    match field_type {
        3 => {
            if n == 1 {
                if let Some(v) = endian.u16(data, entry_val_off) {
                    out.push(u32::from(v));
                }
            } else if n == 2 {
                if let Some(v0) = endian.u16(data, entry_val_off) {
                    out.push(u32::from(v0));
                }
                if let Some(v1) = endian.u16(data, entry_val_off + 2) {
                    out.push(u32::from(v1));
                }
            } else if let Some(ptr) = endian.u32(data, entry_val_off) {
                for i in 0..n {
                    let Some(off) = (ptr as usize).checked_add(i * 2) else {
                        break;
                    };
                    if let Some(v) = endian.u16(data, off) {
                        out.push(u32::from(v));
                    }
                }
            }
        }
        4 | 13 => {
            if n == 1 {
                if let Some(v) = endian.u32(data, entry_val_off) {
                    out.push(v);
                }
            } else if let Some(ptr) = endian.u32(data, entry_val_off) {
                for i in 0..n {
                    let Some(off) = (ptr as usize).checked_add(i * 4) else {
                        break;
                    };
                    if let Some(v) = endian.u32(data, off) {
                        out.push(v);
                    }
                }
            }
        }
        _ => {}
    }
    out
}

fn extract_from_tiff_container<'a>(
    data: &'a [u8],
) -> Option<(Vec<JpegCandidate<'a>>, Option<u16>)> {
    if data.len() < 8 {
        return None;
    }
    let endian = match &data[0..2] {
        b"II" => Endian::Little,
        b"MM" => Endian::Big,
        _ => return None,
    };
    let magic = endian.u16(data, 2)?;
    // 42 = standard TIFF/ARW/CR2/NEF/DNG/PEF/SRW, 0x0055 = Panasonic RW2, 0x4F52/0x5352 = Olympus ORF
    if !matches!(magic, 42 | 0x0055 | 0x4F52 | 0x5352) {
        return None;
    }

    let first_ifd = endian.u32(data, 4)? as usize;
    let mut candidates = Vec::new();
    let mut visited = HashSet::new();
    let mut stack: Vec<(usize, u8, bool)> = vec![(first_ifd, 0, true)];
    let mut orientation: Option<u16> = None;

    while let Some((ifd_off, depth, is_primary_ifd0)) = stack.pop() {
        if ifd_off == 0
            || ifd_off >= data.len()
            || depth > MAX_IFD_DEPTH
            || visited.len() >= MAX_IFD_COUNT
            || !visited.insert(ifd_off)
        {
            continue;
        }

        let Some(entry_count) = endian.u16(data, ifd_off) else {
            continue;
        };
        let entries_start = match ifd_off.checked_add(2) {
            Some(v) => v,
            None => continue,
        };
        let entries_bytes = match usize::from(entry_count).checked_mul(12) {
            Some(v) => v,
            None => continue,
        };
        let next_ifd_ptr_off = match entries_start.checked_add(entries_bytes) {
            Some(v) if v <= data.len() => v,
            _ => continue,
        };

        let mut jpg_off: Option<usize> = None;
        let mut jpg_len: Option<usize> = None;
        let mut strip_off: Option<usize> = None;
        let mut strip_len: Option<usize> = None;
        let mut compression: Option<u32> = None;

        for idx in 0..usize::from(entry_count) {
            let e_off = entries_start + idx * 12;
            let Some(tag) = endian.u16(data, e_off) else {
                break;
            };
            let Some(field_type) = endian.u16(data, e_off + 2) else {
                break;
            };
            let Some(count) = endian.u32(data, e_off + 4) else {
                break;
            };
            let val_off = e_off + 8;

            match tag {
                // Orientation
                0x0112 => {
                    if is_primary_ifd0 && orientation.is_none() {
                        if let Some(val) = read_tiff_scalar(data, endian, field_type, count, val_off)
                        {
                            if (1..=8).contains(&val) {
                                orientation = Some(val as u16);
                            }
                        }
                    }
                }
                // Compression
                0x0103 => {
                    compression = read_tiff_scalar(data, endian, field_type, count, val_off);
                }
                // JPEGInterchangeFormat
                0x0201 => {
                    jpg_off = read_tiff_scalar(data, endian, field_type, count, val_off)
                        .map(|v| v as usize);
                }
                // JPEGInterchangeFormatLength
                0x0202 => {
                    jpg_len = read_tiff_scalar(data, endian, field_type, count, val_off)
                        .map(|v| v as usize);
                }
                // StripOffsets
                0x0111 => {
                    let list = read_tiff_u32_list(data, endian, field_type, count, val_off, 1);
                    if let Some(&first) = list.first() {
                        strip_off = Some(first as usize);
                    }
                }
                // StripByteCounts
                0x0117 => {
                    let list = read_tiff_u32_list(data, endian, field_type, count, val_off, 1);
                    if let Some(&first) = list.first() {
                        strip_len = Some(first as usize);
                    }
                }
                // Panasonic RW2 JpgFromRaw (tag 0x002E)
                0x002E => {
                    if count >= 16 {
                        if let Some(ptr) = endian.u32(data, val_off) {
                            let start = ptr as usize;
                            if let Some(end) = start.checked_add(count as usize) {
                                if let Some(slice) = data.get(start..end) {
                                    push_candidate_slice(slice, &mut candidates);
                                }
                            }
                        }
                    }
                }
                // SubIFDs
                0x014A => {
                    for sub_off in read_tiff_u32_list(data, endian, field_type, count, val_off, 16)
                    {
                        stack.push((sub_off as usize, depth + 1, false));
                    }
                }
                // ExifIFD
                0x8769 => {
                    if let Some(exif_off) =
                        read_tiff_scalar(data, endian, field_type, count, val_off)
                    {
                        stack.push((exif_off as usize, depth + 1, false));
                    }
                }
                _ => {}
            }
        }

        if let (Some(off), Some(len)) = (jpg_off, jpg_len) {
            if len >= 16 {
                if let Some(end) = off.checked_add(len) {
                    if let Some(slice) = data.get(off..end) {
                        push_candidate_slice(slice, &mut candidates);
                    }
                }
            }
        }

        if let (Some(off), Some(len)) = (strip_off, strip_len) {
            let allow_strip = matches!(compression, None | Some(6) | Some(7));
            if allow_strip && len >= 16 {
                if let Some(end) = off.checked_add(len) {
                    if let Some(slice) = data.get(off..end) {
                        push_candidate_slice(slice, &mut candidates);
                    }
                }
            }
        }

        if let Some(next_ifd) = endian.u32(data, next_ifd_ptr_off) {
            if next_ifd != 0 {
                stack.push((next_ifd as usize, depth, false));
            }
        }
    }

    Some((candidates, orientation))
}

/// Extracts JPEG candidates from Canon `.CR3` boxes (`uuid/PRVW`, `THMB`, `mdat`).
fn extract_from_cr3_container<'a>(
    data: &'a [u8],
) -> Option<(Vec<JpegCandidate<'a>>, Option<u16>)> {
    if data.len() < 12 || &data[4..8] != b"ftyp" {
        return None;
    }

    let mut candidates = Vec::new();
    let mut orientation: Option<u16> = None;
    let mut boxes_seen = 0usize;

    fn walk_boxes<'a>(
        buf: &'a [u8],
        base_start: usize,
        base_end: usize,
        depth: u8,
        boxes_seen: &mut usize,
        candidates: &mut Vec<JpegCandidate<'a>>,
        orientation: &mut Option<u16>,
    ) {
        if depth > 6 || base_start >= base_end || base_end > buf.len() {
            return;
        }
        let mut pos = base_start;
        while pos + 8 <= base_end && *boxes_seen < MAX_ISOBMFF_BOXES {
            *boxes_seen += 1;
            let size32 =
                u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
            let box_type = &buf[pos + 4..pos + 8];
            let (header_len, box_size) = if size32 == 1 {
                if pos + 16 > base_end {
                    break;
                }
                let size64 = u64::from_be_bytes([
                    buf[pos + 8],
                    buf[pos + 9],
                    buf[pos + 10],
                    buf[pos + 11],
                    buf[pos + 12],
                    buf[pos + 13],
                    buf[pos + 14],
                    buf[pos + 15],
                ]);
                let Ok(sz) = usize::try_from(size64) else {
                    break;
                };
                (16usize, sz)
            } else if size32 == 0 {
                (8usize, base_end - pos)
            } else {
                (8usize, size32)
            };

            if box_size < header_len {
                break;
            }
            let Some(box_end) = pos.checked_add(box_size) else {
                break;
            };
            if box_end > base_end {
                break;
            }
            let payload_start = pos + header_len;
            let payload = &buf[payload_start..box_end];

            match box_type {
                b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => {
                    walk_boxes(
                        buf,
                        payload_start,
                        box_end,
                        depth + 1,
                        boxes_seen,
                        candidates,
                        orientation,
                    );
                }
                b"uuid" => {
                    // Canon CR3 uuid boxes hold 16-byte UUID followed by sub-boxes (CMT1, PRVW, THMB)
                    if payload.len() > 24 {
                        walk_boxes(
                            buf,
                            payload_start + 16,
                            box_end,
                            depth + 1,
                            boxes_seen,
                            candidates,
                            orientation,
                        );
                    }
                }
                b"CMT1" => {
                    // Canon IFD0 EXIF block inside moov/uuid
                    if orientation.is_none() {
                        if let Some((_, orient)) = extract_from_tiff_container(payload) {
                            *orientation = orient;
                        }
                    }
                }
                b"PRVW" | b"THMB" => {
                    if let Some(rel) = payload.windows(3).position(|w| {
                        w[0] == 0xFF && w[1] == 0xD8 && w[2] == 0xFF
                    }) {
                        let candidate_slice = &payload[rel..];
                        if let Some(exact) = slice_complete_jpeg(candidate_slice, 0) {
                            push_candidate_slice(exact, candidates);
                        } else {
                            push_candidate_slice(candidate_slice, candidates);
                        }
                    }
                }
                b"mdat" => {
                    scan_embedded_jpegs(payload, candidates);
                }
                _ => {}
            }

            pos = box_end;
        }
    }

    walk_boxes(
        data,
        0,
        data.len(),
        0,
        &mut boxes_seen,
        &mut candidates,
        &mut orientation,
    );
    Some((candidates, orientation))
}

/// Reads Fujifilm `.RAF` JPEG preview offset/length at header bytes `0x54` and `0x58`.
fn extract_from_raf_container<'a>(data: &'a [u8]) -> Option<Vec<JpegCandidate<'a>>> {
    if data.len() < 92 || !data.starts_with(b"FUJIFILMCCD-RAW ") {
        return None;
    }
    let jpeg_off = u32::from_be_bytes([data[84], data[85], data[86], data[87]]) as usize;
    let jpeg_len = u32::from_be_bytes([data[88], data[89], data[90], data[91]]) as usize;
    let mut candidates = Vec::new();
    if jpeg_len >= 16 {
        if let Some(end) = jpeg_off.checked_add(jpeg_len) {
            if let Some(slice) = data.get(jpeg_off..end) {
                push_candidate_slice(slice, &mut candidates);
            }
        }
    }
    Some(candidates)
}

pub fn read_exif_orientation_from_jpeg(data: &[u8]) -> Option<u16> {
    if data.len() < 16 || data[0] != 0xFF || data[1] != 0xD8 {
        return None;
    }
    let mut pos = 2usize;
    let mut steps = 0usize;
    while pos + 4 < data.len() && steps < 64 {
        steps += 1;
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if matches!(marker, 0x00 | 0x01 | 0xD0..=0xD8) {
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 {
            break;
        }
        let seg_end = pos.checked_add(seg_len)?;
        if seg_end > data.len() {
            break;
        }
        if marker == 0xE1 && seg_len >= 16 {
            let payload = &data[pos + 2..seg_end];
            if payload.starts_with(b"Exif\0\0") {
                if let Some((_, orient)) = extract_from_tiff_container(&payload[6..]) {
                    return orient;
                }
            }
        }
        pos = seg_end;
    }
    None
}

fn select_best_decodable_jpeg<'a>(
    mut candidates: Vec<JpegCandidate<'a>>,
) -> Option<&'a [u8]> {
    candidates.sort_by(|a, b| {
        b.pixels
            .cmp(&a.pixels)
            .then_with(|| b.bytes.len().cmp(&a.bytes.len()))
    });

    for cand in candidates {
        if image::load_from_memory_with_format(cand.bytes, ImageFormat::Jpeg).is_ok() {
            return Some(cand.bytes);
        }
    }
    None
}

pub fn extract_raw_preview_bytes(
    data: &[u8],
    ext_hint: Option<&str>,
) -> Result<RawPreviewResult, CoreError> {
    let format_label = ext_hint
        .map(|e| e.trim().trim_start_matches('.').to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "RAW".to_string());

    if data.len() < 16 {
        return Err(CoreError::RawPreviewNotFound {
            format: format_label,
            reason: "File is empty or truncated (smaller than container header).".to_string(),
        });
    }

    let mut candidates: Vec<JpegCandidate<'_>> = Vec::new();
    let mut container_orient: Option<u16> = None;
    let detected_format: String;

    if data.starts_with(b"FUJIFILMCCD-RAW ") {
        detected_format = "RAF".to_string();
        if let Some(cands) = extract_from_raf_container(data) {
            candidates.extend(cands);
        }
    } else if data.len() >= 12 && &data[4..8] == b"ftyp" {
        detected_format = if format_label == "RAW" {
            "CR3".to_string()
        } else {
            format_label.clone()
        };
        if let Some((cands, orient)) = extract_from_cr3_container(data) {
            candidates.extend(cands);
            container_orient = orient;
        }
    } else if let Some((cands, orient)) = extract_from_tiff_container(data) {
        detected_format = format_label.clone();
        candidates.extend(cands);
        container_orient = orient;
    } else {
        return Err(CoreError::RawPreviewNotFound {
            format: format_label,
            reason: "Unrecognized RAW container signature (expected TIFF/EXIF, CR3 ISOBMFF, or Fujifilm RAF).".to_string(),
        });
    }

    if let Some(best) = select_best_decodable_jpeg(candidates) {
        let jpeg_orient = read_exif_orientation_from_jpeg(best).or(container_orient);
        return Ok(RawPreviewResult {
            jpeg_bytes: best.to_vec(),
            container_format: detected_format,
            exif_orientation: jpeg_orient,
        });
    }

    // Fallback scan for MakerNote / vendor-specific preview offsets
    let mut fallback_candidates = Vec::new();
    scan_embedded_jpegs(data, &mut fallback_candidates);
    if let Some(best) = select_best_decodable_jpeg(fallback_candidates) {
        let jpeg_orient = read_exif_orientation_from_jpeg(best).or(container_orient);
        return Ok(RawPreviewResult {
            jpeg_bytes: best.to_vec(),
            container_format: detected_format,
            exif_orientation: jpeg_orient,
        });
    }

    Err(CoreError::RawPreviewNotFound {
        format: detected_format,
        reason: "Container header parsed, but no decodable standard JPEG preview was found. Convert to DNG or JPG if this camera model omits embedded previews.".to_string(),
    })
}

pub fn extract_raw_preview_from_file(path: &Path) -> Result<RawPreviewResult, CoreError> {
    if !path.exists() {
        return Err(CoreError::FileNotFound(path.display().to_string()));
    }
    let data = std::fs::read(path).map_err(|source| CoreError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let ext = path.extension().and_then(|s| s.to_str());
    extract_raw_preview_bytes(&data, ext)
}
