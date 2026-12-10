use crate::model::{
    generate_xmp_uuid, AnalyzeOptions, BasicTone, CameraCalibration, ColorGrading, ColorZones,
    CoreError, Effects, Hsl8Channels, HslBandStats, HslBandsSummary, HslChannel, ImageDimensions,
    ImageStats, LuminancePercentiles, Presence, PresetRecipe, ToneCurves, ZoneSummary,
    DEFAULT_CAMERA_PROFILE, DEFAULT_DESCRIPTION, DEFAULT_PRESET_GROUP, DEFAULT_PRESET_NAME,
};

pub const BAND_CENTERS: [f64; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 225.0, 275.0, 320.0];

#[inline]
fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if !v.is_finite() {
        return lo;
    }
    v.clamp(lo, hi)
}

/// Rounds matching JavaScript `Math.round` semantics (half toward +infinity) after clamping.
#[inline]
pub(crate) fn round_int(v: f64, lo: i32, hi: i32) -> i32 {
    let clamped = clamp_f64(v, f64::from(lo), f64::from(hi));
    (clamped + 0.5).floor() as i32
}

#[inline]
fn round_decimals(v: f64, scale: f64) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    ((v * scale).round() / scale) as f32
}

#[inline]
pub fn circular_delta(hue: f64, center: f64) -> f64 {
    let mut d = ((hue - center + 540.0).rem_euclid(360.0)) - 180.0;
    if d == -180.0 {
        d = 180.0;
    }
    d
}

#[inline]
pub fn circular_dist(h1: f64, h2: f64) -> f64 {
    (((h1 - h2 + 540.0).rem_euclid(360.0)) - 180.0).abs()
}

/// Input RGB in 0..=255; returns (h: 0..360, s: 0..1, l: 0..1).
pub fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let rn = clamp_f64(r, 0.0, 255.0) / 255.0;
    let gn = clamp_f64(g, 0.0, 255.0) / 255.0;
    let bn = clamp_f64(b, 0.0, 255.0) / 255.0;

    let max = rn.max(gn).max(bn);
    let min = rn.min(gn).min(bn);
    let l = (max + min) * 0.5;
    let d = max - min;

    if d == 0.0 {
        return (0.0, 0.0, l);
    }

    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };

    let h = if max == rn {
        ((gn - bn) / d + if gn < bn { 6.0 } else { 0.0 }) * 60.0
    } else if max == gn {
        ((bn - rn) / d + 2.0) * 60.0
    } else {
        ((rn - gn) / d + 4.0) * 60.0
    };

    (h.rem_euclid(360.0), s, l)
}

/// Input h in degrees, s and l in 0..=1; returns normalized RGB in 0..=1.
pub fn hsl_to_rgb_float(h: f64, s: f64, l: f64) -> [f32; 3] {
    let hf = if h.is_finite() { h } else { 0.0 };
    let hn = hf.rem_euclid(360.0) / 360.0;
    let sn = clamp_f64(s, 0.0, 1.0);
    let ln = clamp_f64(l, 0.0, 1.0);

    if sn == 0.0 {
        let gray = ln as f32;
        return [gray, gray, gray];
    }

    let q = if ln < 0.5 {
        ln * (1.0 + sn)
    } else {
        ln + sn - ln * sn
    };
    let p = 2.0 * ln - q;

    let hue2rgb = |t: f64| -> f64 {
        let mut tn = t;
        if tn < 0.0 {
            tn += 1.0;
        }
        if tn > 1.0 {
            tn -= 1.0;
        }
        if tn < 1.0 / 6.0 {
            p + (q - p) * 6.0 * tn
        } else if tn < 0.5 {
            q
        } else if tn < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - tn) * 6.0
        } else {
            p
        }
    };

    [
        clamp_f64(hue2rgb(hn + 1.0 / 3.0), 0.0, 1.0) as f32,
        clamp_f64(hue2rgb(hn), 0.0, 1.0) as f32,
        clamp_f64(hue2rgb(hn - 1.0 / 3.0), 0.0, 1.0) as f32,
    ]
}

/// Input h in degrees, s and l in 0..=1; returns 8-bit RGB in 0..=255.
pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> [u8; 3] {
    let [rf, gf, bf] = hsl_to_rgb_float(h, s, l);
    [
        (f64::from(rf) * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8,
        (f64::from(gf) * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8,
        (f64::from(bf) * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8,
    ]
}

fn nearest_band_index(hue: f64) -> usize {
    let mut best = 0usize;
    let mut best_dist = 360.0_f64;
    for (idx, &center) in BAND_CENTERS.iter().enumerate() {
        let dist = circular_delta(hue, center).abs();
        if dist < best_dist {
            best_dist = dist;
            best = idx;
        }
    }
    best
}

fn percentile_from_hist(hist: &[u32; 256], total: usize, q: f64) -> u8 {
    if total == 0 {
        return 0;
    }
    let target = (total as f64) * q;
    let mut acc = 0.0_f64;
    for (i, &count) in hist.iter().enumerate() {
        acc += f64::from(count);
        if acc >= target {
            return i as u8;
        }
    }
    255
}

#[derive(Default)]
struct ZoneAcc {
    r: f64,
    g: f64,
    b: f64,
    count: u32,
}

fn summarize_zone(acc: &ZoneAcc) -> ZoneSummary {
    if acc.count == 0 {
        return ZoneSummary::default();
    }
    let denom = f64::from(acc.count);
    let r = acc.r / denom;
    let g = acc.g / denom;
    let b = acc.b / denom;
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let chroma_strength = (max_c - min_c) / 255.0;
    let effective_sat = if chroma_strength < 0.012 {
        0
    } else {
        round_int(chroma_strength * 180.0 + s * 20.0, 0, 100)
    };
    ZoneSummary {
        hue: if effective_sat == 0 {
            0
        } else {
            round_int(h, 0, 360)
        },
        sat: effective_sat,
        lum: round_int((l - 0.5) * 200.0, -100, 100),
        count: acc.count,
    }
}

fn zone_chroma_delta(ref_zone: ZoneSummary, tgt_zone: Option<ZoneSummary>) -> (f64, f64) {
    let r_sat = f64::from(ref_zone.sat);
    let r_hue = f64::from(ref_zone.hue);
    let Some(tgt) = tgt_zone else {
        return (r_hue, r_sat);
    };
    let t_sat = f64::from(tgt.sat);
    let t_hue = f64::from(tgt.hue);

    let r_rad = r_hue.to_radians();
    let t_rad = t_hue.to_radians();
    let dx = r_sat * r_rad.cos() - t_sat * t_rad.cos();
    let dy = r_sat * r_rad.sin() - t_sat * t_rad.sin();
    let sat = clamp_f64(dx.hypot(dy), 0.0, 100.0);
    if sat < 0.5 {
        return (0.0, 0.0);
    }
    let hue = (dy.atan2(dx).to_degrees() + 360.0).rem_euclid(360.0);
    (hue, sat)
}

#[derive(Default, Clone, Copy)]
struct BandAcc {
    count: u32,
    hue_delta_sum: f64,
    sat_sum: f64,
    lum_sum: f64,
}

pub fn analyze_pixels(rgb: &[u8], width: u32, height: u32) -> Result<ImageStats, CoreError> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "Image width and height must be greater than zero.".to_string(),
        ));
    }
    let total = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| CoreError::InvalidInput("Image dimensions overflow.".to_string()))?;
    let required_bytes = total
        .checked_mul(3)
        .ok_or_else(|| CoreError::InvalidInput("RGB buffer size overflow.".to_string()))?;
    if rgb.len() < required_bytes {
        return Err(CoreError::InvalidInput(format!(
            "RGB buffer too small: got {} bytes, expected at least {} bytes for {}x{}.",
            rgb.len(),
            required_bytes,
            width,
            height
        )));
    }

    let mut hist = [0u32; 256];
    let mut luma_grid = vec![0.0_f32; total];

    let mut shadows = ZoneAcc::default();
    let mut midtones = ZoneAcc::default();
    let mut highlights = ZoneAcc::default();
    let mut band_acc = [BandAcc::default(); 8];

    let mut sat_sum = 0.0_f64;
    let mut chroma_px = 0usize;
    let mut warmth_sum = 0.0_f64;
    let mut tint_sum = 0.0_f64;
    let mut r_sum = 0.0_f64;
    let mut g_sum = 0.0_f64;
    let mut b_sum = 0.0_f64;

    for i in 0..total {
        let base = i * 3;
        let r = f64::from(rgb[base]);
        let g = f64::from(rgb[base + 1]);
        let b = f64::from(rgb[base + 2]);
        r_sum += r;
        g_sum += g;
        b_sum += b;

        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        luma_grid[i] = lum as f32;
        let bin = round_int(lum, 0, 255) as usize;
        hist[bin] += 1;

        let lum_norm = lum / 255.0;
        if lum_norm < 0.28 {
            shadows.r += r;
            shadows.g += g;
            shadows.b += b;
            shadows.count += 1;
        } else if lum_norm <= 0.72 {
            midtones.r += r;
            midtones.g += g;
            midtones.b += b;
            midtones.count += 1;
        } else {
            highlights.r += r;
            highlights.g += g;
            highlights.b += b;
            highlights.count += 1;
        }

        warmth_sum += (r - b) / 255.0;
        tint_sum += (0.5 * (r + b) - g) / 255.0;

        let (h, s, l) = rgb_to_hsl(r, g, b);
        sat_sum += s;
        if s >= 0.05 {
            chroma_px += 1;
        }

        if s >= 0.08 && (0.06..=0.94).contains(&l) {
            let band_idx = nearest_band_index(h);
            let acc = &mut band_acc[band_idx];
            acc.count += 1;
            acc.hue_delta_sum += circular_delta(h, BAND_CENTERS[band_idx]);
            acc.sat_sum += s;
            acc.lum_sum += l;
        }
    }

    let p01 = percentile_from_hist(&hist, total, 0.01);
    let p05 = percentile_from_hist(&hist, total, 0.05);
    let p25 = percentile_from_hist(&hist, total, 0.25);
    let p50 = percentile_from_hist(&hist, total, 0.50);
    let p75 = percentile_from_hist(&hist, total, 0.75);
    let p95 = percentile_from_hist(&hist, total, 0.95);
    let p99 = percentile_from_hist(&hist, total, 0.99);

    let total_f = total as f64;
    let has_shadows = f64::from(shadows.count) / total_f >= 0.02;
    let has_highlights = f64::from(highlights.count) / total_f >= 0.02;
    let black_lift = if has_shadows { p01.min(72) } else { 0 };
    let white_roll_off = if has_highlights {
        (255u8.saturating_sub(p99)).min(72)
    } else {
        0
    };

    // High-frequency 4-neighbor Laplacian residual for film grain estimation
    let mut grain_acc = 0.0_f64;
    let mut grain_samples = 0usize;
    let w = width as usize;
    let h = height as usize;
    if w >= 3 && h >= 3 {
        for y in 1..(h - 1) {
            let row = y * w;
            for x in 1..(w - 1) {
                let idx = row + x;
                let center = f64::from(luma_grid[idx]);
                let neighbors = f64::from(luma_grid[idx - 1])
                    + f64::from(luma_grid[idx + 1])
                    + f64::from(luma_grid[idx - w])
                    + f64::from(luma_grid[idx + w]);
                grain_acc += (center - neighbors * 0.25).abs();
                grain_samples += 1;
            }
        }
    }
    let grain_estimate = if grain_samples > 0 {
        round_decimals(grain_acc / (grain_samples as f64), 100.0)
    } else {
        0.0
    };

    let mean_saturation = round_decimals(sat_sum / total_f, 10_000.0);
    let chroma_ratio = (chroma_px as f64) / total_f;
    let is_monochrome = f64::from(mean_saturation) < 0.015 || chroma_ratio < 0.01;

    let build_band = |acc: BandAcc| -> HslBandStats {
        if acc.count == 0 {
            HslBandStats::default()
        } else {
            let c = f64::from(acc.count);
            HslBandStats {
                coverage_pct: round_decimals((c / total_f) * 100.0, 100.0),
                mean_hue_offset: round_decimals(acc.hue_delta_sum / c, 10.0),
                mean_sat: round_decimals((acc.sat_sum / c) * 100.0, 10.0),
                mean_lum: round_decimals((acc.lum_sum / c) * 100.0, 10.0),
            }
        }
    };

    let hsl_bands = HslBandsSummary {
        red: build_band(band_acc[0]),
        orange: build_band(band_acc[1]),
        yellow: build_band(band_acc[2]),
        green: build_band(band_acc[3]),
        aqua: build_band(band_acc[4]),
        blue: build_band(band_acc[5]),
        purple: build_band(band_acc[6]),
        magenta: build_band(band_acc[7]),
    };

    Ok(ImageStats {
        dimensions: ImageDimensions { width, height },
        luminance_percentiles: LuminancePercentiles {
            p01,
            p05,
            p25,
            p50,
            p75,
            p95,
            p99,
        },
        black_lift,
        white_roll_off,
        contrast_score: round_decimals(f64::from(p95.saturating_sub(p05)) / 255.0, 10_000.0),
        mean_rgb: [
            round_int(r_sum / total_f, 0, 255) as u8,
            round_int(g_sum / total_f, 0, 255) as u8,
            round_int(b_sum / total_f, 0, 255) as u8,
        ],
        mean_saturation,
        is_monochrome,
        wb_warmth: round_decimals((warmth_sum / total_f) * 100.0, 10.0),
        wb_tint: round_decimals((tint_sum / total_f) * 100.0, 10.0),
        zones: ColorZones {
            shadows: summarize_zone(&shadows),
            midtones: summarize_zone(&midtones),
            highlights: summarize_zone(&highlights),
        },
        hsl_bands,
        grain_estimate,
    })
}

/// Clamps orange (hue -12..=12, sat -20..=18, lum -15..=20) and red skin-tone ranges.
pub fn apply_skin_guard(hsl: &mut Hsl8Channels) {
    hsl.orange.hue = hsl.orange.hue.clamp(-12, 12);
    hsl.orange.sat = hsl.orange.sat.clamp(-20, 18);
    hsl.orange.lum = hsl.orange.lum.clamp(-15, 20);

    hsl.red.hue = hsl.red.hue.clamp(-15, 15);
    hsl.red.sat = hsl.red.sat.clamp(-25, 20);
    hsl.red.lum = hsl.red.lum.clamp(-20, 20);
}

pub fn suggest_base_recipe(ref_stats: &ImageStats, options: &AnalyzeOptions) -> PresetRecipe {
    suggest_recipe_inner(ref_stats, None, options)
}

pub fn suggest_matched_recipe(
    ref_stats: &ImageStats,
    target_stats: &ImageStats,
    options: &AnalyzeOptions,
) -> PresetRecipe {
    suggest_recipe_inner(ref_stats, Some(target_stats), options)
}

fn suggest_recipe_inner(
    ref_stats: &ImageStats,
    target_stats: Option<&ImageStats>,
    options: &AnalyzeOptions,
) -> PresetRecipe {
    let rp = ref_stats.luminance_percentiles;
    let base_p50 = target_stats
        .map(|t| f64::from(t.luminance_percentiles.p50))
        .unwrap_or(128.0);

    let exposure = if options.lock_exposure {
        let raw_exp = clamp_f64((f64::from(rp.p50) - base_p50) / 85.0, -1.5, 1.5);
        round_decimals(raw_exp, 100.0)
    } else {
        0.0
    };

    let base_contrast = target_stats
        .map(|t| f64::from(t.contrast_score))
        .unwrap_or(0.72);
    let contrast = round_int((f64::from(ref_stats.contrast_score) - base_contrast) * 75.0, -35, 45);

    let raw_black_delta = match target_stats {
        Some(t) => i32::from(ref_stats.black_lift) - i32::from(t.black_lift),
        None => i32::from(ref_stats.black_lift),
    };
    let raw_white_delta = match target_stats {
        Some(t) => i32::from(ref_stats.white_roll_off) - i32::from(t.white_roll_off),
        None => i32::from(ref_stats.white_roll_off),
    };

    let black_lift = round_int(f64::from(raw_black_delta.max(0)), 0, 44);
    let white_roll_off = round_int(f64::from(raw_white_delta.max(0)), 0, 44);
    let black_deepen = if raw_black_delta < 0 {
        round_int(f64::from(raw_black_delta) * 0.35, -25, 0)
    } else {
        0
    };
    let white_boost = if raw_white_delta < 0 {
        round_int(-f64::from(raw_white_delta) * 0.35, 0, 25)
    } else {
        0
    };

    let highlights = round_int(
        -f64::from(white_roll_off) * 0.55 + f64::from(white_boost),
        -45,
        25,
    );
    let shadows = round_int(
        f64::from(black_lift) * 0.35 + f64::from(black_deepen) * 0.5 - f64::from(contrast) * 0.15,
        -25,
        30,
    );
    let whites = round_int(
        -f64::from(white_roll_off) * 0.35 + f64::from(white_boost) * 0.7,
        -30,
        25,
    );
    let blacks = round_int(
        f64::from(black_lift) * 0.25 + f64::from(black_deepen) - if contrast > 15 { 8.0 } else { 0.0 },
        -25,
        12,
    );

    let base_sat = target_stats
        .map(|t| f64::from(t.mean_saturation))
        .unwrap_or(0.34);
    let sat_delta = if ref_stats.is_monochrome {
        -100
    } else {
        round_int((f64::from(ref_stats.mean_saturation) - base_sat) * 90.0, -55, 35)
    };
    let vibrance = if ref_stats.is_monochrome {
        0
    } else {
        round_int(-f64::from(sat_delta) * 0.25, -20, 25)
    };

    // RAW-Safe WB keeps White Balance As Shot (tempDelta = 0, tintDelta = 0)
    let (temp_delta, tint_delta) = if ref_stats.is_monochrome || options.raw_safe_wb {
        (0, 0)
    } else {
        let base_warm = target_stats.map(|t| f64::from(t.wb_warmth)).unwrap_or(0.0);
        let base_tint = target_stats.map(|t| f64::from(t.wb_tint)).unwrap_or(0.0);
        (
            round_int((f64::from(ref_stats.wb_warmth) - base_warm) * 0.35, -18, 18),
            round_int((f64::from(ref_stats.wb_tint) - base_tint) * 0.3, -15, 15),
        )
    };

    let y0 = round_int(f64::from(black_lift) * 0.6, 0, 28);
    let y64_raw = clamp_f64(
        64.0 + f64::from(y0) * 0.3 - f64::from(contrast) * 0.2,
        f64::from(y0 + 8),
        110.0,
    );
    let y64 = round_int(y64_raw, 8, 110);
    let y128_raw = clamp_f64(
        128.0 + (f64::from(rp.p50) - base_p50) * 0.1,
        f64::from(y64 + 16),
        170.0,
    );
    let y128 = round_int(y128_raw, 60, 170);
    let y255 = round_int(255.0 - f64::from(white_roll_off) * 0.55, 224, 255);
    let y192_raw = clamp_f64(
        192.0 + f64::from(contrast) * 0.16 - f64::from(white_roll_off) * 0.22,
        f64::from(y128 + 16),
        f64::from(y255 - 8),
    );
    let y192 = round_int(y192_raw, 140, 247);

    let luma_curve = vec![
        [0, y0 as u8],
        [64, y64 as u8],
        [128, y128 as u8],
        [192, y192 as u8],
        [255, y255 as u8],
    ];

    let (sh_hue, sh_sat) = if ref_stats.is_monochrome {
        (0.0, 0.0)
    } else {
        zone_chroma_delta(
            ref_stats.zones.shadows,
            target_stats.map(|t| t.zones.shadows),
        )
    };
    let (mid_hue, mid_sat) = if ref_stats.is_monochrome {
        (0.0, 0.0)
    } else {
        zone_chroma_delta(
            ref_stats.zones.midtones,
            target_stats.map(|t| t.zones.midtones),
        )
    };
    let (hi_hue, hi_sat) = if ref_stats.is_monochrome {
        (0.0, 0.0)
    } else {
        zone_chroma_delta(
            ref_stats.zones.highlights,
            target_stats.map(|t| t.zones.highlights),
        )
    };

    let sh_warm = if sh_sat > 0.0 {
        (sh_hue - 35.0).to_radians().cos() * (sh_sat / 100.0)
    } else {
        0.0
    };
    let hi_cool = if hi_sat > 0.0 {
        (hi_hue - 210.0).to_radians().cos() * (hi_sat / 100.0)
    } else {
        0.0
    };

    let r_curve = vec![
        [0, 0],
        [64, round_int(64.0 + sh_warm * 8.0, 52, 76) as u8],
        [128, 128],
        [192, round_int(192.0 - hi_cool * 6.0, 180, 204) as u8],
        [255, 255],
    ];
    let g_curve = vec![[0, 0], [64, 64], [128, 128], [192, 192], [255, 255]];
    let b_curve = vec![
        [0, 0],
        [64, round_int(64.0 - sh_warm * 9.0, 50, 78) as u8],
        [128, 128],
        [192, round_int(192.0 + hi_cool * 8.0, 180, 206) as u8],
        [255, 255],
    ];

    let compute_band = |rb: HslBandStats, tb: Option<HslBandStats>| -> HslChannel {
        if ref_stats.is_monochrome || rb.coverage_pct < 0.3 {
            return HslChannel::default();
        }
        let has_tb = tb.is_some_and(|t| t.coverage_pct >= 0.3);
        let base_hue_off = if has_tb {
            f64::from(tb.unwrap().mean_hue_offset)
        } else {
            0.0
        };
        let base_band_sat = if has_tb {
            f64::from(tb.unwrap().mean_sat)
        } else {
            38.0
        };
        let base_band_lum = if has_tb {
            f64::from(tb.unwrap().mean_lum)
        } else {
            50.0
        };

        HslChannel {
            hue: round_int((f64::from(rb.mean_hue_offset) - base_hue_off) * 1.4, -45, 45),
            sat: round_int((f64::from(rb.mean_sat) - base_band_sat) * 0.9, -65, 55),
            lum: round_int((f64::from(rb.mean_lum) - base_band_lum) * 0.5, -35, 35),
        }
    };

    let mut hsl = Hsl8Channels {
        red: compute_band(ref_stats.hsl_bands.red, target_stats.map(|t| t.hsl_bands.red)),
        orange: compute_band(
            ref_stats.hsl_bands.orange,
            target_stats.map(|t| t.hsl_bands.orange),
        ),
        yellow: compute_band(
            ref_stats.hsl_bands.yellow,
            target_stats.map(|t| t.hsl_bands.yellow),
        ),
        green: compute_band(
            ref_stats.hsl_bands.green,
            target_stats.map(|t| t.hsl_bands.green),
        ),
        aqua: compute_band(
            ref_stats.hsl_bands.aqua,
            target_stats.map(|t| t.hsl_bands.aqua),
        ),
        blue: compute_band(
            ref_stats.hsl_bands.blue,
            target_stats.map(|t| t.hsl_bands.blue),
        ),
        purple: compute_band(
            ref_stats.hsl_bands.purple,
            target_stats.map(|t| t.hsl_bands.purple),
        ),
        magenta: compute_band(
            ref_stats.hsl_bands.magenta,
            target_stats.map(|t| t.hsl_bands.magenta),
        ),
    };

    if options.skin_guard {
        apply_skin_guard(&mut hsl);
    }

    let color_grading = if ref_stats.is_monochrome {
        ColorGrading {
            blending: 50,
            ..ColorGrading::default()
        }
    } else {
        ColorGrading {
            shadow_hue: round_int(sh_hue, 0, 360),
            shadow_sat: round_int(sh_sat * 0.45, 0, 35),
            shadow_lum: 0,
            midtone_hue: round_int(mid_hue, 0, 360),
            midtone_sat: round_int(mid_sat * 0.2, 0, 18),
            midtone_lum: 0,
            highlight_hue: round_int(hi_hue, 0, 360),
            highlight_sat: round_int(hi_sat * 0.38, 0, 30),
            highlight_lum: 0,
            blending: 75,
            balance: 0,
        }
    };

    let grain_amount = if ref_stats.grain_estimate > 2.5 {
        round_int((f64::from(ref_stats.grain_estimate) - 2.0) * 3.2, 0, 35)
    } else {
        0
    };

    let name = if options.name.trim().is_empty() {
        DEFAULT_PRESET_NAME.to_string()
    } else {
        options.name.trim().to_string()
    };
    let group = if options.group.trim().is_empty() {
        DEFAULT_PRESET_GROUP.to_string()
    } else {
        options.group.trim().to_string()
    };

    PresetRecipe {
        uuid: generate_xmp_uuid(),
        name,
        group,
        description: DEFAULT_DESCRIPTION.to_string(),
        camera_profile: DEFAULT_CAMERA_PROFILE.to_string(),
        convert_to_grayscale: ref_stats.is_monochrome,
        raw_safe_wb: options.raw_safe_wb,
        skin_guard: options.skin_guard,
        lock_exposure: options.lock_exposure,
        amount: 100.0,
        basic: BasicTone {
            exposure,
            temp_delta,
            tint_delta,
            contrast,
            highlights,
            shadows,
            whites,
            blacks,
        },
        presence: Presence {
            texture: 0,
            clarity: 0,
            dehaze: 0,
            vibrance,
            saturation: sat_delta,
        },
        tone_curve: ToneCurves {
            luma: luma_curve,
            red: r_curve,
            green: g_curve,
            blue: b_curve,
        },
        hsl,
        color_grading,
        calibration: CameraCalibration::default(),
        effects: Effects {
            grain_amount,
            grain_size: if grain_amount > 0 { 35 } else { 25 },
            grain_frequency: 50,
            vignette_amount: 0,
            sharpness: 35,
        },
    }
}
