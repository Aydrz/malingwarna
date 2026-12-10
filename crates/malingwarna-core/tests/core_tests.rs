use std::io::Cursor;
use std::path::PathBuf;
use std::time::Instant;

use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, ImageFormat, RgbImage};
use malingwarna_core::*;

fn make_solid_rgb(width: u32, height: u32, r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut buf = Vec::with_capacity((width * height * 3) as usize);
    for _ in 0..(width * height) {
        buf.push(r);
        buf.push(g);
        buf.push(b);
    }
    buf
}

fn make_split_tone_frame(width: u32, height: u32, add_noise: bool) -> Vec<u8> {
    let mut rgb = vec![0u8; (width * height * 3) as usize];
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 3) as usize;
            let noise: i32 = if add_noise {
                if (x + y) % 2 == 0 { 10 } else { -10 }
            } else {
                0
            };
            if y < height / 2 {
                rgb[idx] = (58 + noise).clamp(0, 255) as u8;
                rgb[idx + 1] = (44 + noise).clamp(0, 255) as u8;
                rgb[idx + 2] = (30 + noise).clamp(0, 255) as u8;
            } else {
                rgb[idx] = (195 + noise).clamp(0, 255) as u8;
                rgb[idx + 1] = (212 + noise).clamp(0, 255) as u8;
                rgb[idx + 2] = (232 + noise).clamp(0, 255) as u8;
            }
        }
    }
    rgb
}

fn make_test_jpeg(width: u32, height: u32, r: u8, g: u8, b: u8) -> Vec<u8> {
    let rgb = make_solid_rgb(width, height, r, g, b);
    let mut out = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut out, 85);
    encoder
        .write_image(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .expect("encode synthetic jpeg");
    out
}

fn make_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "malingwarna-core-test-{tag}-{}",
        generate_xmp_uuid()
    ));
    std::fs::create_dir_all(&dir).expect("create test temp dir");
    dir
}

fn build_synthetic_tiff_raw(
    small_jpeg: &[u8],
    large_jpeg: &[u8],
    orientation: Option<u16>,
    big_endian: bool,
) -> Vec<u8> {
    let mut buf = Vec::new();
    let write_u16 = |b: &mut Vec<u8>, v: u16| {
        if big_endian {
            b.extend_from_slice(&v.to_be_bytes());
        } else {
            b.extend_from_slice(&v.to_le_bytes());
        }
    };
    let write_u32 = |b: &mut Vec<u8>, v: u32| {
        if big_endian {
            b.extend_from_slice(&v.to_be_bytes());
        } else {
            b.extend_from_slice(&v.to_le_bytes());
        }
    };
    let write_entry = |b: &mut Vec<u8>, tag: u16, ftype: u16, count: u32, val: u32| {
        write_u16(b, tag);
        write_u16(b, ftype);
        write_u32(b, count);
        if ftype == 3 && count == 1 {
            write_u16(b, val as u16);
            write_u16(b, 0);
        } else {
            write_u32(b, val);
        }
    };

    if big_endian {
        buf.extend_from_slice(b"MM");
    } else {
        buf.extend_from_slice(b"II");
    }
    write_u16(&mut buf, 42);
    write_u32(&mut buf, 8);

    let ifd0_entries = if orientation.is_some() { 4u16 } else { 3u16 };
    let ifd0_size = 2 + usize::from(ifd0_entries) * 12 + 4;
    let subifd_off = 8 + ifd0_size;
    let subifd_size = 2 + 2 * 12 + 4;
    let small_off = subifd_off + subifd_size;
    let large_off = small_off + small_jpeg.len();

    write_u16(&mut buf, ifd0_entries);
    if let Some(orient) = orientation {
        write_entry(&mut buf, 0x0112, 3, 1, u32::from(orient));
    }
    write_entry(&mut buf, 0x014A, 4, 1, subifd_off as u32);
    write_entry(&mut buf, 0x0201, 4, 1, small_off as u32);
    write_entry(&mut buf, 0x0202, 4, 1, small_jpeg.len() as u32);
    write_u32(&mut buf, 0);

    assert_eq!(buf.len(), subifd_off);
    write_u16(&mut buf, 2);
    write_entry(&mut buf, 0x0201, 4, 1, large_off as u32);
    write_entry(&mut buf, 0x0202, 4, 1, large_jpeg.len() as u32);
    write_u32(&mut buf, 0);

    assert_eq!(buf.len(), small_off);
    buf.extend_from_slice(small_jpeg);
    assert_eq!(buf.len(), large_off);
    buf.extend_from_slice(large_jpeg);
    buf
}

fn build_synthetic_cr3(prvw_jpeg: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&24u32.to_be_bytes());
    out.extend_from_slice(b"ftypcrx \x00\x00\x00\x00crx isom");

    let mut prvw_payload = vec![0u8; 16];
    prvw_payload.extend_from_slice(prvw_jpeg);
    let prvw_size = (8 + prvw_payload.len()) as u32;
    let mut prvw_box = Vec::new();
    prvw_box.extend_from_slice(&prvw_size.to_be_bytes());
    prvw_box.extend_from_slice(b"PRVW");
    prvw_box.extend_from_slice(&prvw_payload);

    let uuid_size = (8 + 16 + prvw_box.len()) as u32;
    let mut uuid_box = Vec::new();
    uuid_box.extend_from_slice(&uuid_size.to_be_bytes());
    uuid_box.extend_from_slice(b"uuid");
    uuid_box.extend_from_slice(&[
        0xEA, 0xF4, 0x2B, 0x5E, 0x1C, 0x98, 0x4B, 0x88, 0xB9, 0xFB, 0xB7, 0xDC, 0x40, 0x6E, 0x4D,
        0x16,
    ]);
    uuid_box.extend_from_slice(&prvw_box);

    let moov_size = (8 + uuid_box.len()) as u32;
    out.extend_from_slice(&moov_size.to_be_bytes());
    out.extend_from_slice(b"moov");
    out.extend_from_slice(&uuid_box);
    out
}

fn build_synthetic_raf(jpeg: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 128];
    out[0..16].copy_from_slice(b"FUJIFILMCCD-RAW ");
    let jpeg_off: u32 = 128;
    let jpeg_len: u32 = jpeg.len() as u32;
    out[84..88].copy_from_slice(&jpeg_off.to_be_bytes());
    out[88..92].copy_from_slice(&jpeg_len.to_be_bytes());
    out.extend_from_slice(jpeg);
    out
}

#[test]
fn test_01_rgb_hsl_round_trip_primaries_and_skin_tones() {
    let samples = [
        [255u8, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [214, 158, 122],
        [128, 128, 128],
        [24, 30, 36],
        [245, 92, 15],
    ];
    for [r, g, b] in samples {
        let (h, s, l) = rgb_to_hsl(f64::from(r), f64::from(g), f64::from(b));
        let [r2, g2, b2] = hsl_to_rgb(h, s, l);
        assert!((i32::from(r) - i32::from(r2)).abs() <= 1);
        assert!((i32::from(g) - i32::from(g2)).abs() <= 1);
        assert!((i32::from(b) - i32::from(b2)).abs() <= 1);
    }
}

#[test]
fn test_02_analyze_pixels_split_tone_and_grain() {
    let rgb = make_split_tone_frame(32, 32, true);
    let stats = analyze_pixels(&rgb, 32, 32).expect("analyze split tone");
    assert!(!stats.is_monochrome);
    assert!(stats.black_lift >= 20, "black_lift={}", stats.black_lift);
    assert!(
        (15..=70).contains(&stats.zones.shadows.hue),
        "shadow hue={}",
        stats.zones.shadows.hue
    );
    assert!(
        (180..=250).contains(&stats.zones.highlights.hue),
        "highlight hue={}",
        stats.zones.highlights.hue
    );
    assert!(stats.grain_estimate > 5.0);
    assert!(stats.hsl_bands.orange.coverage_pct > 0.0);
    assert!(stats.hsl_bands.blue.coverage_pct > 0.0);
}

#[test]
fn test_03_monochrome_grayscale_produces_zero_color_grading_and_hsl() {
    let mut rgb = vec![0u8; 16 * 16 * 3];
    for i in 0..(16 * 16) {
        let v = (i % 256) as u8;
        rgb[i * 3] = v;
        rgb[i * 3 + 1] = v;
        rgb[i * 3 + 2] = v;
    }
    let stats = analyze_pixels(&rgb, 16, 16).expect("analyze mono");
    assert!(stats.is_monochrome);
    assert_eq!(stats.mean_saturation, 0.0);

    let recipe = suggest_base_recipe(
        &stats,
        &AnalyzeOptions {
            name: "BW Film".to_string(),
            raw_safe_wb: false,
            ..AnalyzeOptions::default()
        },
    );
    assert!(recipe.convert_to_grayscale);
    assert_eq!(recipe.presence.saturation, -100);
    assert_eq!(recipe.basic.temp_delta, 0);
    assert_eq!(recipe.basic.tint_delta, 0);
    assert_eq!(recipe.color_grading.shadow_hue, 0);
    assert_eq!(recipe.color_grading.shadow_sat, 0);
    assert_eq!(recipe.color_grading.highlight_hue, 0);
    assert_eq!(recipe.color_grading.highlight_sat, 0);
    assert!(recipe.hsl.is_neutral());
}

#[test]
fn test_04_clipped_all_black_and_all_white_safe() {
    for val in [0u8, 255u8] {
        let rgb = make_solid_rgb(16, 16, val, val, val);
        let stats = analyze_pixels(&rgb, 16, 16).expect("analyze clipped");
        assert!(stats.contrast_score.is_finite());
        assert_eq!(stats.black_lift, 0);
        assert_eq!(stats.white_roll_off, 0);
        let p = stats.luminance_percentiles;
        assert!(p.p01 <= p.p05 && p.p05 <= p.p25 && p.p25 <= p.p50 && p.p50 <= p.p75 && p.p75 <= p.p95 && p.p95 <= p.p99);

        let recipe = suggest_base_recipe(&stats, &AnalyzeOptions::default());
        for w in recipe.tone_curve.luma.windows(2) {
            assert!(w[1][0] > w[0][0]);
            assert!(w[1][1] >= w[0][1]);
        }
    }
}

#[test]
fn test_05_high_key_and_low_key_matte_guards() {
    let high_stats = analyze_pixels(&make_solid_rgb(32, 32, 195, 195, 195), 32, 32).unwrap();
    assert_eq!(high_stats.black_lift, 0);
    let high_recipe = suggest_base_recipe(&high_stats, &AnalyzeOptions::default());
    assert_eq!(high_recipe.tone_curve.luma[0][1], 0);
    assert!(high_recipe.basic.blacks <= 0);

    let low_stats = analyze_pixels(&make_solid_rgb(32, 32, 55, 55, 55), 32, 32).unwrap();
    assert_eq!(low_stats.white_roll_off, 0);
    let low_recipe = suggest_base_recipe(&low_stats, &AnalyzeOptions::default());
    assert_eq!(low_recipe.tone_curve.luma[4][1], 255);
    assert!(low_recipe.basic.highlights >= 0);
}

#[test]
fn test_06_red_hue_wraparound_0_360() {
    let neg_red = analyze_pixels(&make_solid_rgb(16, 16, 240, 20, 40), 16, 16).unwrap();
    assert!(neg_red.hsl_bands.red.coverage_pct > 99.0);
    assert!(neg_red.hsl_bands.red.mean_hue_offset < 0.0);
    assert!(neg_red.hsl_bands.red.mean_hue_offset > -15.0);

    let pos_red = analyze_pixels(&make_solid_rgb(16, 16, 240, 40, 20), 16, 16).unwrap();
    assert!(pos_red.hsl_bands.red.coverage_pct > 99.0);
    assert!(pos_red.hsl_bands.red.mean_hue_offset > 0.0);
    assert!(pos_red.hsl_bands.red.mean_hue_offset < 15.0);
}

#[test]
fn test_07_analyze_pixels_rejects_invalid_buffers() {
    assert!(analyze_pixels(&[], 0, 0).is_err());
    assert!(analyze_pixels(&[0u8; 6], 4, 4).is_err());
}

#[test]
fn test_08_skin_tone_guard_and_lock_exposure() {
    let orange_ref = analyze_pixels(&make_solid_rgb(32, 32, 245, 92, 15), 32, 32).unwrap();

    let safe_recipe = suggest_base_recipe(
        &orange_ref,
        &AnalyzeOptions {
            name: "Sunset Portrait".to_string(),
            group: "Malingwarna".to_string(),
            skin_guard: true,
            raw_safe_wb: true,
            lock_exposure: false,
        },
    );
    assert_eq!(safe_recipe.basic.exposure, 0.0);
    assert_eq!(safe_recipe.hsl.orange.hue, -12);
    assert_eq!(safe_recipe.hsl.orange.sat, 18);

    let raw_recipe = suggest_base_recipe(
        &orange_ref,
        &AnalyzeOptions {
            name: "Sunset Stylized".to_string(),
            group: "Malingwarna".to_string(),
            skin_guard: false,
            raw_safe_wb: false,
            lock_exposure: true,
        },
    );
    assert!(raw_recipe.hsl.orange.hue < safe_recipe.hsl.orange.hue);
    assert!(raw_recipe.hsl.orange.sat > safe_recipe.hsl.orange.sat);
    assert_ne!(raw_recipe.basic.exposure, 0.0);
}

#[test]
fn test_09_raw_safe_wb_enforces_zero_temp_and_tint() {
    let warm_ref = analyze_pixels(&make_solid_rgb(32, 32, 220, 140, 60), 32, 32).unwrap();

    let raw_safe = suggest_base_recipe(
        &warm_ref,
        &AnalyzeOptions {
            raw_safe_wb: true,
            ..AnalyzeOptions::default()
        },
    );
    assert!(raw_safe.raw_safe_wb);
    assert_eq!(raw_safe.basic.temp_delta, 0);
    assert_eq!(raw_safe.basic.tint_delta, 0);

    let non_raw = suggest_base_recipe(
        &warm_ref,
        &AnalyzeOptions {
            raw_safe_wb: false,
            ..AnalyzeOptions::default()
        },
    );
    assert!(!non_raw.raw_safe_wb);
    assert!(non_raw.basic.temp_delta > 0);
}

#[test]
fn test_10_mode2_matched_identical_target_produces_zero_deltas() {
    let ref_stats = analyze_pixels(&make_split_tone_frame(32, 32, false), 32, 32).unwrap();
    let matched = suggest_matched_recipe(
        &ref_stats,
        &ref_stats,
        &AnalyzeOptions {
            name: "Already Matched".to_string(),
            ..AnalyzeOptions::default()
        },
    );
    assert_eq!(matched.basic.contrast, 0);
    assert_eq!(matched.basic.highlights, 0);
    assert_eq!(matched.basic.shadows, 0);
    assert_eq!(matched.basic.blacks, 0);
    assert_eq!(matched.basic.whites, 0);
    assert_eq!(matched.tone_curve.luma[0][1], 0);
    assert_eq!(matched.tone_curve.luma[4][1], 255);
    assert_eq!(matched.color_grading.shadow_sat, 0);
    assert_eq!(matched.color_grading.highlight_sat, 0);
    assert_eq!(matched.tone_curve.red[1][1], 64);
    assert_eq!(matched.tone_curve.blue[1][1], 64);
}

#[test]
fn test_11_mode2_matched_different_target_computes_relative_delta() {
    let warm_ref = analyze_pixels(&make_split_tone_frame(32, 32, false), 32, 32).unwrap();
    let neutral_tgt = analyze_pixels(&make_solid_rgb(32, 32, 128, 128, 128), 32, 32).unwrap();
    let matched = suggest_matched_recipe(&warm_ref, &neutral_tgt, &AnalyzeOptions::default());
    assert!(matched.tone_curve.luma[0][1] > 0);
    assert!(matched.color_grading.shadow_sat > 0);
    assert!(matched.color_grading.highlight_sat > 0);
}

#[test]
fn test_12_normalize_curve_sorts_deduplicates_clamps_and_anchors() {
    let curve = normalize_curve_f32(&[
        (128.0, 300.0),
        (0.0, -10.0),
        (f32::NAN, 100.0),
        (128.0, 140.0),
        (255.0, 230.0),
        (60.0, 70.0),
    ]);
    assert_eq!(curve[0], [0, 0]);
    assert_eq!(curve[curve.len() - 1], [255, 230]);
    assert!(curve.contains(&[128, 140]));
    for w in curve.windows(2) {
        assert!(w[1][0] > w[0][0]);
    }

    let anchored = normalize_curve(&[[64, 50], [192, 210]]);
    assert_eq!(anchored.first(), Some(&[0, 50]));
    assert_eq!(anchored.last(), Some(&[255, 210]));
}

#[test]
fn test_13_fritsch_carlson_curve_is_strictly_monotone_without_overshoot() {
    let pts = [[0, 24], [32, 26], [128, 130], [210, 230], [255, 234]];
    let lut256 = build_curve_lut_256(&pts);
    for i in 1..256 {
        assert!(
            lut256[i] >= lut256[i - 1] - 1e-6,
            "Monotonicity violated at i={i}: {} < {}",
            lut256[i],
            lut256[i - 1]
        );
    }
    for [x, y] in pts {
        let val = lut256[usize::from(x)] * 255.0;
        assert!(
            (val - f32::from(y)).abs() < 0.05,
            "Knot mismatch at x={x}: got {val}, expected {y}"
        );
    }

    let lut1024 = build_curve_lut_1024(&pts);
    assert_eq!(lut1024.len(), 1024);
    for i in 1..1024 {
        assert!(lut1024[i] >= lut1024[i - 1] - 1e-6);
    }
}

#[test]
fn test_14_processor_identity_round_trip() {
    let mut src = vec![0u8; 8 * 8 * 3];
    for i in 0..(8 * 8) {
        src[i * 3] = ((i * 4) % 256) as u8;
        src[i * 3 + 1] = ((i * 3 + 20) % 256) as u8;
        src[i * 3 + 2] = ((i * 2 + 40) % 256) as u8;
    }
    let identity = PresetRecipe::identity();
    let out = apply_recipe_to_rgb(&src, 8, 8, &identity, false).unwrap();
    let max_diff = src
        .iter()
        .zip(out.iter())
        .map(|(&a, &b)| (i32::from(a) - i32::from(b)).abs())
        .max()
        .unwrap_or(0);
    assert!(max_diff <= 1, "Identity max_diff={max_diff}");
}

#[test]
fn test_15_processor_curve_calibration_color_grading_and_presence() {
    let mut lifted = PresetRecipe::identity();
    lifted.tone_curve.luma = vec![[0, 28], [128, 134], [255, 232]];
    lifted.color_grading.shadow_hue = 40;
    lifted.color_grading.shadow_sat = 30;
    let out_black = apply_recipe_to_rgb(&[0, 0, 0], 1, 1, &lifted, false).unwrap();
    assert!(out_black[0] >= 22, "out_black={out_black:?}");
    assert!(out_black[0] > out_black[2]);

    let mut cal = PresetRecipe::identity();
    cal.calibration.blue_hue = -60;
    cal.calibration.red_hue = 40;
    cal.calibration.shadow_tint = 40;
    let blue_px = [40u8, 80, 220];
    let out_cal = apply_recipe_to_rgb(&blue_px, 1, 1, &cal, false).unwrap();
    assert!(out_cal[1] > blue_px[1] + 5, "out_cal={out_cal:?}");

    let mut lum_cg = PresetRecipe::identity();
    lum_cg.color_grading.shadow_lum = 60;
    lum_cg.color_grading.highlight_lum = -60;
    let out_dark = apply_recipe_to_rgb(&[40, 40, 40], 1, 1, &lum_cg, false).unwrap();
    let out_bright = apply_recipe_to_rgb(&[220, 220, 220], 1, 1, &lum_cg, false).unwrap();
    assert!(out_dark[0] > 48);
    assert!(out_bright[0] < 212);

    let mut bal_left = PresetRecipe::identity();
    bal_left.color_grading.shadow_hue = 35;
    bal_left.color_grading.shadow_sat = 60;
    bal_left.color_grading.highlight_hue = 215;
    bal_left.color_grading.highlight_sat = 60;
    bal_left.color_grading.balance = -80;
    let mut bal_right = bal_left.clone();
    bal_right.color_grading.balance = 80;
    let out_left = apply_recipe_to_rgb(&[128, 128, 128], 1, 1, &bal_left, false).unwrap();
    let out_right = apply_recipe_to_rgb(&[128, 128, 128], 1, 1, &bal_right, false).unwrap();
    assert!(
        i32::from(out_left[0]) - i32::from(out_left[2])
            > i32::from(out_right[0]) - i32::from(out_right[2])
    );

    let mut dh = PresetRecipe::identity();
    dh.presence.dehaze = 50;
    let out_dh = apply_recipe_to_rgb(&[60, 60, 60], 1, 1, &dh, false).unwrap();
    assert!(out_dh[0] < 55);
}

#[test]
fn test_16_processor_preset_amount_blending_0_100_200() {
    let mut recipe = PresetRecipe::identity();
    recipe.basic.contrast = 30;
    recipe.tone_curve.luma = vec![[0, 20], [128, 138], [255, 240]];

    let px = [100u8, 120, 140];

    recipe.amount = 0.0;
    let out_0 = apply_recipe_to_rgb(&px, 1, 1, &recipe, false).unwrap();
    assert_eq!(out_0, px.to_vec());

    recipe.amount = 100.0;
    let out_100 = apply_recipe_to_rgb(&px, 1, 1, &recipe, false).unwrap();

    recipe.amount = 200.0;
    let out_200 = apply_recipe_to_rgb(&px, 1, 1, &recipe, false).unwrap();

    let delta_100 = (i32::from(out_100[1]) - i32::from(px[1])).abs();
    let delta_200 = (i32::from(out_200[1]) - i32::from(px[1])).abs();
    assert!(delta_100 > 0);
    assert!(delta_200 >= delta_100);
}

#[test]
fn test_17_processor_raw_safe_wb_blocks_temp_tint_shift() {
    let mut recipe = PresetRecipe::identity();
    recipe.basic.temp_delta = 50;
    recipe.basic.tint_delta = 30;
    recipe.raw_safe_wb = true;

    let neutral = [128u8, 128, 128];
    let out_safe = apply_recipe_to_rgb(&neutral, 1, 1, &recipe, false).unwrap();
    assert_eq!(out_safe, neutral.to_vec());

    recipe.raw_safe_wb = false;
    let out_custom = apply_recipe_to_rgb(&neutral, 1, 1, &recipe, false).unwrap();
    assert!(out_custom[0] > out_custom[2]);
}

#[test]
fn test_18_processor_spatial_vignette_and_deterministic_grain() {
    let src = make_solid_rgb(64, 64, 140, 140, 140);

    let mut vig_recipe = PresetRecipe::identity();
    vig_recipe.effects.vignette_amount = -60;
    let out_vig = apply_recipe_to_rgb(&src, 64, 64, &vig_recipe, true).unwrap();
    let corner_val = out_vig[0];
    let center_idx = ((32 * 64 + 32) * 3) as usize;
    let center_val = out_vig[center_idx];
    assert!(corner_val + 10 < center_val, "corner={corner_val}, center={center_val}");

    let out_no_spatial = apply_recipe_to_rgb(&src, 64, 64, &vig_recipe, false).unwrap();
    assert_eq!(out_no_spatial[0], out_no_spatial[center_idx]);

    let mut grain_recipe = PresetRecipe::identity();
    grain_recipe.effects.grain_amount = 40;
    let run1 = apply_recipe_to_rgb(&src, 64, 64, &grain_recipe, true).unwrap();
    let run2 = apply_recipe_to_rgb(&src, 64, 64, &grain_recipe, true).unwrap();
    assert_eq!(run1, run2);
    assert_ne!(run1, src);
}

#[test]
fn test_19_compute_histogram_exact_bins() {
    let rgb = [0u8, 0, 0, 255, 255, 255, 255, 0, 0, 0, 255, 0];
    let hist = compute_histogram(&rgb);
    assert_eq!(hist.r.len(), 256);
    assert_eq!(hist.g.len(), 256);
    assert_eq!(hist.b.len(), 256);
    assert_eq!(hist.luma.len(), 256);
    assert_eq!(hist.total_pixels, 4);
    assert_eq!(hist.r[0], 2);
    assert_eq!(hist.r[255], 2);
    assert_eq!(hist.g[0], 2);
    assert_eq!(hist.g[255], 2);
    assert_eq!(hist.b[0], 3);
    assert_eq!(hist.b[255], 1);
    assert_eq!(hist.luma.iter().sum::<u32>(), 4);
}

#[test]
fn test_20_xmp_header_uuid_escaping_and_non_destructive_omissions() {
    let mut recipe = PresetRecipe::identity();
    recipe.name = "Amber & Sunset <1> \"Gold\" 'A'".to_string();
    recipe.group = "Malingwarna & Studio".to_string();
    recipe.description = "Warm <film> & 'grain'".to_string();
    recipe.camera_profile = "Adobe \"Color\" & <Raw>".to_string();
    recipe.basic.exposure = 0.0;
    // Ignored while raw_safe_wb is enabled.
    recipe.basic.temp_delta = 12;
    recipe.raw_safe_wb = true;

    let xmp = render_xmp(&recipe);
    assert!(!xmp.starts_with('\u{FEFF}'), "XMP must not contain UTF-8 BOM");
    assert!(xmp.contains("crs:PresetType=\"Normal\""));
    assert!(xmp.contains("crs:Version=\"17.4\""));
    assert!(xmp.contains("crs:ProcessVersion=\"15.4\""));
    assert!(xmp.contains("crs:SupportsAmount=\"True\""));
    assert!(xmp.contains("crs:SupportsAmount2=\"True\""));
    assert!(xmp.contains("crs:HasSettings=\"True\""));

    let uuid_prefix = "crs:UUID=\"";
    let start = xmp.find(uuid_prefix).expect("crs:UUID present") + uuid_prefix.len();
    let uuid_str = &xmp[start..start + 32];
    assert_eq!(&xmp[start + 32..start + 33], "\"");
    assert!(uuid_str.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')));

    assert!(xmp.contains("Amber &amp; Sunset &lt;1&gt; &quot;Gold&quot; &apos;A&apos;"));
    assert!(xmp.contains("Malingwarna &amp; Studio"));
    assert!(xmp.contains("Warm &lt;film&gt; &amp; &apos;grain&apos;"));
    assert!(xmp.contains("crs:CameraProfile=\"Adobe &quot;Color&quot; &amp; &lt;Raw&gt;\""));
    assert!(!xmp.contains("crs:Exposure2012="));
    assert!(!xmp.contains("crs:WhiteBalance="));
    assert!(!xmp.contains("crs:IncrementalTemperature="));
    assert!(!xmp.contains("crs:IncrementalTint="));
    assert!(xmp.contains("<crs:ToneCurvePV2012>"));
    assert!(xmp.contains("crs:HueAdjustmentOrange="));
}

#[test]
fn test_21_xmp_emits_exposure_and_custom_wb_when_enabled() {
    let mut recipe = PresetRecipe::identity();
    recipe.raw_safe_wb = false;
    recipe.basic.exposure = 0.45;
    recipe.basic.temp_delta = 8;
    recipe.basic.tint_delta = -4;

    let xmp = render_xmp(&recipe);
    assert!(xmp.contains("crs:Exposure2012=\"+0.45\""));
    assert!(xmp.contains("crs:WhiteBalance=\"Custom\""));
    assert!(xmp.contains("crs:IncrementalTemperature=\"+8\""));
    assert!(xmp.contains("crs:IncrementalTint=\"-4\""));

    recipe.basic.temp_delta = 0;
    recipe.basic.tint_delta = 0;
    let xmp_zero_wb = render_xmp(&recipe);
    assert!(!xmp_zero_wb.contains("crs:WhiteBalance="));
}

#[test]
fn test_22_cube_lut_33_exact_35937_rows_and_bgr_loop_order() {
    let mut recipe = PresetRecipe::identity();
    recipe.name = "Identity \"Test\"\nLUT".to_string();

    let cube = render_cube_lut(&recipe, 33).expect("render cube 33");
    let lines: Vec<&str> = cube.lines().collect();
    assert_eq!(lines[0], "TITLE \"Identity TestLUT\"");
    assert_eq!(lines[1], "LUT_3D_SIZE 33");
    assert_eq!(lines[2], "DOMAIN_MIN 0.0 0.0 0.0");
    assert_eq!(lines[3], "DOMAIN_MAX 1.0 1.0 1.0");

    let data_lines: Vec<&str> = lines[5..].iter().copied().filter(|l| !l.is_empty()).collect();
    assert_eq!(data_lines.len(), 35_937);

    let parse_row = |idx: usize| -> [f32; 3] {
        let parts: Vec<&str> = data_lines[idx].split_whitespace().collect();
        assert_eq!(parts.len(), 3);
        for p in &parts {
            assert_eq!(p.len(), 8, "Expected 6 decimals like 0.000000, got {p}");
        }
        [
            parts[0].parse::<f32>().unwrap(),
            parts[1].parse::<f32>().unwrap(),
            parts[2].parse::<f32>().unwrap(),
        ]
    };

    assert_eq!(parse_row(0), [0.0, 0.0, 0.0]);
    let r1 = parse_row(1);
    assert!(r1[0] > 0.02 && r1[1] == 0.0 && r1[2] == 0.0, "r1={r1:?}");
    let g1 = parse_row(33);
    assert!(g1[0] == 0.0 && g1[1] > 0.02 && g1[2] == 0.0, "g1={g1:?}");
    let b1 = parse_row(1089);
    assert!(b1[0] == 0.0 && b1[1] == 0.0 && b1[2] > 0.02, "b1={b1:?}");
    assert_eq!(parse_row(35_936), [1.0, 1.0, 1.0]);

    let cube17 = render_cube_lut(&recipe, 17).unwrap();
    let rows17 = cube17.lines().skip(5).filter(|l| !l.is_empty()).count();
    assert_eq!(rows17, 4_913);
    assert!(matches!(render_cube_lut(&recipe, 32), Err(CoreError::InvalidCubeSize(32))));
    assert!(matches!(render_cube_lut(&recipe, 0), Err(CoreError::InvalidCubeSize(0))));
}

#[test]
fn test_23_cube_excludes_spatial_effects_and_bakes_amount() {
    let mut base = PresetRecipe::identity();
    base.tone_curve.luma = vec![[0, 24], [128, 140], [255, 240]];
    let cube_base = render_cube_lut(&base, 17).unwrap();

    let mut with_spatial = base.clone();
    with_spatial.effects.grain_amount = 80;
    with_spatial.effects.vignette_amount = -70;
    let cube_spatial = render_cube_lut(&with_spatial, 17).unwrap();
    assert_eq!(cube_base, cube_spatial, "Spatial effects must not alter .cube LUT");

    let mut amt_zero = base.clone();
    amt_zero.amount = 0.0;
    let cube_zero = render_cube_lut(&amt_zero, 17).unwrap();
    let first_row = cube_zero.lines().nth(5).unwrap();
    assert_eq!(first_row, "0.000000 0.000000 0.000000");
}

#[test]
fn test_24_raw_preview_tiff_le_picks_largest_subifd_preview_and_orientation() {
    let thumb = make_test_jpeg(16, 16, 200, 40, 40);
    let preview = make_test_jpeg(64, 48, 40, 180, 90);
    let raw_bytes = build_synthetic_tiff_raw(&thumb, &preview, Some(6), false);

    let extracted = extract_raw_preview_bytes(&raw_bytes, Some("arw")).expect("extract ARW");
    assert_eq!(extracted.container_format, "ARW");
    assert_eq!(extracted.exif_orientation, Some(6));

    let decoded = image::load_from_memory_with_format(&extracted.jpeg_bytes, ImageFormat::Jpeg)
        .expect("decode extracted preview");
    assert_eq!(decoded.width(), 64);
    assert_eq!(decoded.height(), 48);

    // Orientation 6 rotates 64x48 -> 48x64.
    let bundle = load_image_from_bytes(&raw_bytes, "DSC0001.ARW", None, Some("arw"), 1080, 384)
        .expect("load ARW bundle");
    assert!(bundle.meta.is_raw);
    assert_eq!(bundle.meta.original_width, 48);
    assert_eq!(bundle.meta.original_height, 64);
}

#[test]
fn test_25_raw_preview_tiff_be_and_lossless_sof3_skip() {
    let preview = make_test_jpeg(48, 32, 80, 120, 210);
    // Lossless JPEG (SOF3 0xFF 0xC3) mimics a CR2 raw sensor strip.
    let mut lossless_decoy = vec![0xFF, 0xD8, 0xFF, 0xC3, 0x00, 0x0B, 0x0E, 0x10, 0x00, 0x18, 0x00, 0x01, 0x01, 0x11, 0x00];
    lossless_decoy.resize(4096, 0x55);
    lossless_decoy.extend_from_slice(&[0xFF, 0xD9]);

    let raw_be = build_synthetic_tiff_raw(&preview, &lossless_decoy, None, true);
    let extracted = extract_raw_preview_bytes(&raw_be, Some("cr2")).expect("extract CR2 BE");
    let decoded = image::load_from_memory_with_format(&extracted.jpeg_bytes, ImageFormat::Jpeg)
        .expect("decode preview after skipping lossless SOF3");
    assert_eq!(decoded.width(), 48);
    assert_eq!(decoded.height(), 32);
}

#[test]
fn test_26_raw_preview_canon_cr3_prvw_box() {
    let preview = make_test_jpeg(80, 54, 180, 140, 100);
    let cr3_bytes = build_synthetic_cr3(&preview);

    let extracted = extract_raw_preview_bytes(&cr3_bytes, Some("cr3")).expect("extract CR3");
    assert_eq!(extracted.container_format, "CR3");
    let decoded = image::load_from_memory_with_format(&extracted.jpeg_bytes, ImageFormat::Jpeg)
        .expect("decode CR3 preview");
    assert_eq!(decoded.width(), 80);
    assert_eq!(decoded.height(), 54);
}

#[test]
fn test_27_raw_preview_fujifilm_raf_header() {
    let preview = make_test_jpeg(72, 48, 90, 160, 140);
    let raf_bytes = build_synthetic_raf(&preview);

    let extracted = extract_raw_preview_bytes(&raf_bytes, Some("raf")).expect("extract RAF");
    assert_eq!(extracted.container_format, "RAF");
    let decoded = image::load_from_memory_with_format(&extracted.jpeg_bytes, ImageFormat::Jpeg)
        .expect("decode RAF preview");
    assert_eq!(decoded.width(), 72);
    assert_eq!(decoded.height(), 48);
}

#[test]
fn test_28_raw_preview_corrupt_truncated_and_cyclic_ifd_never_panic() {
    assert!(matches!(
        extract_raw_preview_bytes(&[], Some("arw")),
        Err(CoreError::RawPreviewNotFound { .. })
    ));
    assert!(matches!(
        extract_raw_preview_bytes(b"NOT_A_RAW_FILE_1234567890", Some("nef")),
        Err(CoreError::RawPreviewNotFound { .. })
    ));

    // Self-referential TIFF IFD cycling back to offset 8.
    let mut cyclic = Vec::new();
    cyclic.extend_from_slice(b"II");
    cyclic.extend_from_slice(&42u16.to_le_bytes());
    cyclic.extend_from_slice(&8u32.to_le_bytes());
    cyclic.extend_from_slice(&1u16.to_le_bytes());
    cyclic.extend_from_slice(&0x014Au16.to_le_bytes());
    cyclic.extend_from_slice(&4u16.to_le_bytes());
    cyclic.extend_from_slice(&1u32.to_le_bytes());
    cyclic.extend_from_slice(&8u32.to_le_bytes());
    cyclic.extend_from_slice(&8u32.to_le_bytes());
    assert!(matches!(
        extract_raw_preview_bytes(&cyclic, Some("dng")),
        Err(CoreError::RawPreviewNotFound { .. })
    ));
}

#[test]
fn test_29_image_io_decode_resize_fast_png_and_comparison_strip() {
    let tmp = make_temp_dir("imgio");
    let src_rgb = make_split_tone_frame(640, 480, false);
    let png_bytes = encode_fast_png(&src_rgb, 640, 480).expect("encode fast png");
    assert_eq!(&png_bytes[..4], &[0x89, 0x50, 0x4E, 0x47]);

    let png_path = tmp.join("sample.png");
    atomic_write_bytes(&png_path, &png_bytes).unwrap();

    let loaded = load_image_from_path(&png_path, 320, 160).expect("load png");
    assert_eq!(loaded.meta.format, "PNG");
    assert!(!loaded.meta.is_raw);
    assert_eq!(loaded.meta.original_width, 640);
    assert_eq!(loaded.meta.original_height, 480);
    assert_eq!(loaded.preview.width, 320);
    assert_eq!(loaded.preview.height, 240);
    assert_eq!(loaded.analysis.width, 160);
    assert_eq!(loaded.analysis.height, 120);

    let tiff_img = RgbImage::from_raw(32, 24, make_solid_rgb(32, 24, 120, 140, 160)).unwrap();
    let mut tiff_cursor = Cursor::new(Vec::new());
    tiff_img
        .write_to(&mut tiff_cursor, ImageFormat::Tiff)
        .expect("encode tiff");
    let loaded_tiff =
        load_image_from_bytes(tiff_cursor.get_ref(), "photo.tiff", None, Some("tiff"), 1080, 384)
            .expect("decode tiff");
    assert_eq!(loaded_tiff.meta.format, "TIFF");

    let panels = [
        ComparisonPanel {
            label: "REFERENCE",
            width: loaded.analysis.width,
            height: loaded.analysis.height,
            rgb: &loaded.analysis.rgb,
        },
        ComparisonPanel {
            label: "BEFORE",
            width: loaded.analysis.width,
            height: loaded.analysis.height,
            rgb: &loaded.analysis.rgb,
        },
        ComparisonPanel {
            label: "AFTER (Preset)",
            width: loaded.analysis.width,
            height: loaded.analysis.height,
            rgb: &loaded.analysis.rgb,
        },
    ];
    let strip_png = render_comparison_strip_png(&panels).expect("render 3-panel strip");
    assert_eq!(&strip_png[..4], &[0x89, 0x50, 0x4E, 0x47]);
    let strip_dec = image::load_from_memory_with_format(&strip_png, ImageFormat::Png).unwrap();
    assert!(strip_dec.width() > 1000);
    assert_eq!(strip_dec.height(), 12 * 2 + 36 + 480);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_30_storage_atomic_write_settings_history_cap_legacy_json_and_export() {
    let tmp = make_temp_dir("storage");

    let file_path = tmp.join("nested").join("hello.txt");
    atomic_write_str(&file_path, "first").unwrap();
    assert_eq!(std::fs::read_to_string(&file_path).unwrap(), "first");
    atomic_write_str(&file_path, "second").unwrap();
    assert_eq!(std::fs::read_to_string(&file_path).unwrap(), "second");
    let leftover_tmp = std::fs::read_dir(file_path.parent().unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().ends_with(".malingwarna.tmp"));
    assert!(!leftover_tmp, "No .malingwarna.tmp files should remain");

    let app_dir = tmp.join("appdata");
    let settings = AppSettings {
        theme: "light".to_string(),
        default_group: "Studio Film".to_string(),
        last_export_dir: Some("C:\\Exports".to_string()),
        default_cube_size: 65,
        default_skin_guard: true,
        default_raw_safe_wb: false,
        default_lock_exposure: true,
    };
    save_settings_in(&app_dir, &settings).unwrap();
    assert_eq!(load_settings_in(&app_dir).unwrap(), settings);

    for i in 0..25u32 {
        let entry = HistoryEntry {
            id: format!("id-{i}"),
            saved_at: utc_now_iso8601(),
            preset_name: format!("Preset {i}"),
            group: "Malingwarna".to_string(),
            mode: "single".to_string(),
            reference_name: Some("ref.jpg".to_string()),
            target_name: None,
            exported_xmp_path: None,
            exported_cube_path: None,
            recipe: PresetRecipe::identity(),
        };
        push_history_entry_in(&app_dir, entry).unwrap();
    }
    let history = load_history_in(&app_dir).unwrap();
    assert_eq!(history.len(), MAX_HISTORY_ITEMS);
    assert_eq!(history[0].id, "id-24");
    assert_eq!(history[19].id, "id-5");

    let legacy_json = r#"{
        "recipe": {
            "name": "Legacy Film",
            "group": "Malingwarna",
            "basic": {
                "exposure": 0,
                "contrast": 14,
                "vibrance": 12,
                "saturation": -18,
                "clarity": 6
            }
        }
    }"#;
    let legacy_path = tmp.join("legacy.json");
    atomic_write_str(&legacy_path, legacy_json).unwrap();
    let loaded_legacy = load_recipe_json(&legacy_path).unwrap();
    assert_eq!(loaded_legacy.name, "Legacy Film");
    assert_eq!(loaded_legacy.basic.contrast, 14);
    assert_eq!(loaded_legacy.presence.vibrance, 12);
    assert_eq!(loaded_legacy.presence.saturation, -18);
    assert_eq!(loaded_legacy.presence.clarity, 6);
    assert!(is_valid_xmp_uuid(&loaded_legacy.uuid));

    assert_eq!(sanitize_filename("CON", "Preset"), "CON_preset");
    assert_eq!(sanitize_filename("Warm:Film/01*?", "Preset"), "Warm_Film_01");

    let lr_root = tmp.join("CameraRawSettings");
    let install_res = install_xmp_to_dir(&lr_root, &loaded_legacy).unwrap();
    assert!(!install_res.lightroom_dir_existed);
    assert!(PathBuf::from(&install_res.installed_path).exists());

    let export_dir = tmp.join("exports");
    let panel_rgb = make_solid_rgb(32, 24, 120, 100, 90);
    let panels = [ComparisonPanel {
        label: "AFTER",
        width: 32,
        height: 24,
        rgb: &panel_rgb,
    }];
    let exp_res = export_preset_files(
        &loaded_legacy,
        &ExportRequest {
            output_dir: export_dir.display().to_string(),
            file_stem: Some("My Bundle".to_string()),
            export_xmp: true,
            export_cube: true,
            cube_size: 17,
            export_preview_strip: true,
            ..ExportRequest::default()
        },
        Some(&panels),
    )
    .unwrap();
    assert!(PathBuf::from(exp_res.xmp_path.unwrap()).exists());
    assert!(PathBuf::from(exp_res.cube_path.unwrap()).exists());
    assert!(PathBuf::from(exp_res.preview_strip_path.unwrap()).exists());
    assert_eq!(exp_res.cube_rows, Some(4_913));

    let bad_dir = tmp.join("bad_export");
    assert!(export_preset_files(
        &loaded_legacy,
        &ExportRequest {
            output_dir: bad_dir.display().to_string(),
            export_xmp: true,
            export_cube: true,
            cube_size: 99,
            export_preview_strip: false,
            ..ExportRequest::default()
        },
        None,
    )
    .is_err());
    assert!(!bad_dir.exists(), "Must not write partial files on validation failure");

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn test_31_serde_camelcase_json_contract() {
    let recipe = PresetRecipe::identity();
    let val = serde_json::to_value(&recipe).unwrap();
    assert!(val.get("cameraProfile").is_some());
    assert!(val.get("convertToGrayscale").is_some());
    assert!(val.get("rawSafeWb").is_some());
    assert!(val.get("skinGuard").is_some());
    assert!(val.get("lockExposure").is_some());
    assert!(val.get("toneCurve").is_some());
    assert!(val.get("colorGrading").is_some());
    assert!(val["basic"].get("tempDelta").is_some());
    assert!(val["basic"].get("tintDelta").is_some());
    assert!(val["presence"].get("vibrance").is_some());
    assert!(val["colorGrading"].get("shadowHue").is_some());
    assert!(val["calibration"].get("shadowTint").is_some());
    assert!(val["effects"].get("grainAmount").is_some());

    let hist_val = serde_json::to_value(HistogramData::empty()).unwrap();
    assert!(hist_val.get("totalPixels").is_some());
}

#[test]
fn test_32_performance_sanity_preview_analysis_and_cube33() {
    let analysis_rgb = make_split_tone_frame(384, 256, true);
    let t0 = Instant::now();
    let stats = analyze_pixels(&analysis_rgb, 384, 256).unwrap();
    let analyze_ms = t0.elapsed().as_millis();

    let recipe = suggest_base_recipe(&stats, &AnalyzeOptions::default());

    let preview_rgb = make_split_tone_frame(1080, 720, false);
    let t1 = Instant::now();
    let (graded, hist) = apply_recipe_and_histogram(&preview_rgb, 1080, 720, &recipe).unwrap();
    let preview_ms = t1.elapsed().as_millis();
    assert_eq!(graded.len(), preview_rgb.len());
    assert_eq!(hist.total_pixels, 1080 * 720);

    let t2 = Instant::now();
    let cube = render_cube_lut(&recipe, 33).unwrap();
    let cube_ms = t2.elapsed().as_millis();
    assert!(cube.len() > 900_000);

    // Debug-mode ceilings (release builds run ~10-20x faster).
    assert!(analyze_ms < 5_000, "analyze took {analyze_ms}ms");
    assert!(preview_ms < 5_000, "preview took {preview_ms}ms");
    assert!(cube_ms < 5_000, "cube33 took {cube_ms}ms");
}

#[test]
fn test_33_fast_resize_rgb_box_and_bilinear_paths() {
    let solid = make_solid_rgb(400, 300, 180, 95, 42);
    let box_down = fast_resize_rgb(&solid, 400, 300, 100, 75).unwrap();
    assert_eq!(box_down.len(), 100 * 75 * 3);
    for px in box_down.chunks_exact(3) {
        assert_eq!(px, [180, 95, 42]);
    }

    let bilin_down = fast_resize_rgb(&solid, 400, 300, 300, 225).unwrap();
    assert_eq!(bilin_down.len(), 300 * 225 * 3);
    for px in bilin_down.chunks_exact(3) {
        assert_eq!(px, [180, 95, 42]);
    }

    let split = make_split_tone_frame(200, 200, false);
    let down = fast_resize_rgb(&split, 200, 200, 50, 50).unwrap();
    assert!(down[0] < 80);
    let bot_off = (49 * 50 + 25) * 3;
    assert!(down[bot_off] > 180);

    let same = fast_resize_rgb(&solid, 400, 300, 400, 300).unwrap();
    assert_eq!(same, solid);

    assert!(fast_resize_rgb(&solid, 0, 300, 100, 75).is_err());
    assert!(fast_resize_rgb(&[0u8; 9], 400, 300, 100, 75).is_err());
}

#[test]
fn test_34_auto_proxy_bundle_tiers_from_large_image() {
    let jpeg = make_test_jpeg(1600, 1200, 110, 145, 175);
    let bundle = load_image_from_bytes(
        &jpeg,
        "large.jpg",
        None,
        Some("jpg"),
        DEFAULT_PREVIEW_MAX_DIM,
        DEFAULT_ANALYSIS_MAX_DIM,
    )
    .expect("load 1600x1200 jpeg");

    assert_eq!(bundle.meta.original_width, 1600);
    assert_eq!(bundle.meta.original_height, 1200);
    assert_eq!((bundle.preview.width, bundle.preview.height), (1080, 810));
    assert_eq!((bundle.fast_preview.width, bundle.fast_preview.height), (720, 540));
    assert_eq!((bundle.analysis.width, bundle.analysis.height), (384, 288));
    assert_eq!((bundle.thumb.width, bundle.thumb.height), (320, 240));
    assert_eq!(bundle.preview.rgb.len(), 1080 * 810 * 3);
    assert_eq!(bundle.fast_preview.rgb.len(), 720 * 540 * 3);
    assert_eq!(bundle.analysis.rgb.len(), 384 * 288 * 3);
    assert_eq!(bundle.thumb.rgb.len(), 320 * 240 * 3);
}

#[test]
fn test_35_encode_fast_jpeg_quality_and_validation() {
    let rgb = make_split_tone_frame(320, 240, true);
    let jpeg_90 = encode_fast_jpeg(&rgb, 320, 240, 90).expect("encode jpeg q90");
    let jpeg_82 = encode_fast_jpeg(&rgb, 320, 240, 82).expect("encode jpeg q82");
    let png = encode_fast_png(&rgb, 320, 240).expect("encode png");

    assert_eq!(&jpeg_90[..2], &[0xFF, 0xD8]);
    assert_eq!(&jpeg_82[..2], &[0xFF, 0xD8]);
    assert!(jpeg_82.len() <= jpeg_90.len());
    assert!(jpeg_90.len() < png.len());

    let decoded = image::load_from_memory_with_format(&jpeg_90, ImageFormat::Jpeg).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (320, 240));

    assert!(encode_fast_jpeg(&rgb, 0, 240, 90).is_err());
    assert!(encode_fast_jpeg(&[0u8; 6], 320, 240, 90).is_err());
}

#[test]
fn test_36_single_pass_rgba_and_histogram_matches_rgb_pipeline() {
    let rgb = make_split_tone_frame(96, 64, true);
    let mut recipe = PresetRecipe::identity();
    recipe.basic.contrast = 18;
    recipe.basic.shadows = 15;
    recipe.tone_curve.luma = vec![[0, 18], [64, 70], [128, 134], [192, 198], [255, 242]];
    recipe.hsl.orange = HslChannel { hue: -8, sat: 10, lum: 4 };
    recipe.color_grading.shadow_hue = 38;
    recipe.color_grading.shadow_sat = 22;
    recipe.calibration.blue_hue = -14;
    recipe.effects.vignette_amount = -18;
    recipe.effects.grain_amount = 16;

    let (graded_rgb, hist_rgb) = apply_recipe_and_histogram(&rgb, 96, 64, &recipe).unwrap();
    let (graded_rgba, hist_rgba) =
        apply_recipe_to_rgba_and_histogram(&rgb, 96, 64, &recipe).unwrap();

    assert_eq!(graded_rgba.len(), 96 * 64 * 4);
    assert_eq!(hist_rgba, hist_rgb);
    for i in 0..(96 * 64) {
        assert_eq!(graded_rgba[i * 4], graded_rgb[i * 3]);
        assert_eq!(graded_rgba[i * 4 + 1], graded_rgb[i * 3 + 1]);
        assert_eq!(graded_rgba[i * 4 + 2], graded_rgb[i * 3 + 2]);
        assert_eq!(graded_rgba[i * 4 + 3], 255);
    }
}

#[test]
fn test_37_pack_preview_frame_rgba_mwf1_header_and_payload() {
    let rgb = make_split_tone_frame(64, 48, false);
    let recipe = PresetRecipe::identity();
    let (rgba, hist) = apply_recipe_to_rgba_and_histogram(&rgb, 64, 48, &recipe).unwrap();
    let packet = pack_preview_frame_rgba(&rgba, 64, 48, &hist);

    assert_eq!(MWF1_HEADER_BYTES, 4112);
    assert_eq!(packet.len(), MWF1_HEADER_BYTES + 64 * 48 * 4);
    assert_eq!(&packet[0..4], MWF1_MAGIC);

    let read_u32 = |off: usize| -> u32 {
        u32::from_le_bytes([packet[off], packet[off + 1], packet[off + 2], packet[off + 3]])
    };
    assert_eq!(read_u32(4), 64);
    assert_eq!(read_u32(8), 48);
    assert_eq!(read_u32(12), 64 * 48);

    let mut r_sum = 0u32;
    let mut g_sum = 0u32;
    let mut b_sum = 0u32;
    let mut l_sum = 0u32;
    for i in 0..256 {
        let r_bin = read_u32(16 + i * 4);
        let g_bin = read_u32(16 + (256 + i) * 4);
        let b_bin = read_u32(16 + (512 + i) * 4);
        let l_bin = read_u32(16 + (768 + i) * 4);
        assert_eq!(r_bin, hist.r[i]);
        assert_eq!(g_bin, hist.g[i]);
        assert_eq!(b_bin, hist.b[i]);
        assert_eq!(l_bin, hist.luma[i]);
        r_sum += r_bin;
        g_sum += g_bin;
        b_sum += b_bin;
        l_sum += l_bin;
    }
    assert_eq!(r_sum, 64 * 48);
    assert_eq!(g_sum, 64 * 48);
    assert_eq!(b_sum, 64 * 48);
    assert_eq!(l_sum, 64 * 48);
    assert_eq!(&packet[MWF1_HEADER_BYTES..], rgba.as_slice());
}

#[test]
fn test_38_proxy_downscale_and_mwf1_pipeline_timings() {
    let mp24 = vec![128u8; 6000 * 4000 * 3];
    let t_down = Instant::now();
    let preview = fast_resize_rgb(&mp24, 6000, 4000, 1080, 720).unwrap();
    let down_ms = t_down.elapsed().as_millis();

    let fast_proxy = fast_resize_rgb(&preview, 1080, 720, 720, 480).unwrap();
    let mut recipe = PresetRecipe::identity();
    recipe.basic.contrast = 20;
    recipe.color_grading.shadow_hue = 36;
    recipe.color_grading.shadow_sat = 20;
    recipe.effects.grain_amount = 15;

    let t_fast = Instant::now();
    let (rgba720, hist720) =
        apply_recipe_to_rgba_and_histogram(&fast_proxy, 720, 480, &recipe).unwrap();
    let pkt720 = pack_preview_frame_rgba(&rgba720, 720, 480, &hist720);
    let fast_ms = t_fast.elapsed().as_millis();

    let t_full = Instant::now();
    let (rgba1080, hist1080) =
        apply_recipe_to_rgba_and_histogram(&preview, 1080, 720, &recipe).unwrap();
    let pkt1080 = pack_preview_frame_rgba(&rgba1080, 1080, 720, &hist1080);
    let full_ms = t_full.elapsed().as_millis();

    let t_jpg = Instant::now();
    let jpg1080 = encode_fast_jpeg(&preview, 1080, 720, 90).unwrap();
    let jpg_ms = t_jpg.elapsed().as_millis();

    println!(
        "PERF: 24MP->1080p={}ms | 720p_rgba_hist_mwf1={}ms ({}B) | 1080p_rgba_hist_mwf1={}ms ({}B) | 1080p_jpeg_q90={}ms ({}B)",
        down_ms,
        fast_ms,
        pkt720.len(),
        full_ms,
        pkt1080.len(),
        jpg_ms,
        jpg1080.len()
    );
    assert_eq!(pkt720.len(), MWF1_HEADER_BYTES + 720 * 480 * 4);
    assert_eq!(pkt1080.len(), MWF1_HEADER_BYTES + 1080 * 720 * 4);
    assert!(down_ms < 5_000);
    assert!(fast_ms < 5_000);
    assert!(full_ms < 5_000);
}
