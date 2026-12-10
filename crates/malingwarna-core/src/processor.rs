use rayon::prelude::*;

use crate::color_math::{circular_dist, hsl_to_rgb_float, rgb_to_hsl};
use crate::curve::{build_curve_lut_1024, sample_lut};
use crate::model::{CoreError, HistogramData, HslChannel, PresetRecipe};

struct HslBandDef {
    center: f64,
    width: f64,
}

const HSL_BAND_DEFS: [HslBandDef; 8] = [
    HslBandDef { center: 0.0, width: 35.0 },
    HslBandDef { center: 30.0, width: 30.0 },
    HslBandDef { center: 60.0, width: 35.0 },
    HslBandDef { center: 120.0, width: 55.0 },
    HslBandDef { center: 180.0, width: 45.0 },
    HslBandDef { center: 225.0, width: 45.0 },
    HslBandDef { center: 275.0, width: 45.0 },
    HslBandDef { center: 320.0, width: 40.0 },
];

#[derive(Debug, Clone)]
pub struct RenderContext {
    exposure_mul: f32,
    has_exposure: bool,
    wb_r_mul: f32,
    wb_g_mul: f32,
    wb_b_mul: f32,
    has_wb: bool,

    shadows: f32,
    highlights: f32,
    blacks: f32,
    whites: f32,
    contrast: f32,

    texture: f32,
    clarity: f32,
    dehaze: f32,
    vibrance: f32,
    saturation: f32,

    cal_shadow_tint: f32,
    cal_red_hue: f32,
    cal_red_sat: f32,
    cal_green_hue: f32,
    cal_green_sat: f32,
    cal_blue_hue: f32,
    cal_blue_sat: f32,
    has_calibration: bool,

    luma_lut: Vec<f32>,
    red_lut: Vec<f32>,
    green_lut: Vec<f32>,
    blue_lut: Vec<f32>,

    hsl: [HslChannel; 8],
    has_hsl: bool,
    convert_to_grayscale: bool,

    cg_shadow_rgb: [f32; 3],
    cg_mid_rgb: [f32; 3],
    cg_hi_rgb: [f32; 3],
    cg_shadow_sat: f32,
    cg_mid_sat: f32,
    cg_hi_sat: f32,
    cg_shadow_lum: f32,
    cg_mid_lum: f32,
    cg_hi_lum: f32,
    cg_blending: f32,
    cg_balance: f32,

    amount_factor: f32,
    vignette_amount: f32,
    grain_amount: f32,
    grain_size: f32,
    grain_frequency: f32,
}

#[inline]
fn clamp01(v: f32) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    v.clamp(0.0, 1.0)
}

#[inline]
fn norm_slider(v: i32) -> f32 {
    (v.clamp(-100, 100) as f32) / 100.0
}

impl RenderContext {
    pub fn new(recipe: &PresetRecipe) -> Self {
        let exp = if recipe.basic.exposure.is_finite() {
            recipe.basic.exposure.clamp(-5.0, 5.0)
        } else {
            0.0
        };
        let has_exposure = exp.abs() > 1e-6;
        let exposure_mul = if has_exposure {
            2.0_f32.powf(exp.clamp(-3.0, 3.0))
        } else {
            1.0
        };

        let (temp, tint) = if recipe.raw_safe_wb {
            (0.0, 0.0)
        } else {
            (
                norm_slider(recipe.basic.temp_delta),
                norm_slider(recipe.basic.tint_delta),
            )
        };
        let has_wb = temp != 0.0 || tint != 0.0;

        let shadow_rgb_raw = hsl_to_rgb_float(
            f64::from(recipe.color_grading.shadow_hue.clamp(0, 360)),
            0.75,
            0.5,
        );
        let mid_rgb_raw = hsl_to_rgb_float(
            f64::from(recipe.color_grading.midtone_hue.clamp(0, 360)),
            0.75,
            0.5,
        );
        let hi_rgb_raw = hsl_to_rgb_float(
            f64::from(recipe.color_grading.highlight_hue.clamp(0, 360)),
            0.75,
            0.5,
        );

        let amount_factor = if recipe.amount.is_finite() {
            recipe.amount.clamp(0.0, 200.0) / 100.0
        } else {
            1.0
        };

        Self {
            exposure_mul,
            has_exposure,
            wb_r_mul: 1.0 + temp * 0.14 + tint * 0.06,
            wb_g_mul: 1.0 - tint * 0.10,
            wb_b_mul: 1.0 - temp * 0.14 + tint * 0.06,
            has_wb,

            shadows: norm_slider(recipe.basic.shadows),
            highlights: norm_slider(recipe.basic.highlights),
            blacks: norm_slider(recipe.basic.blacks),
            whites: norm_slider(recipe.basic.whites),
            contrast: norm_slider(recipe.basic.contrast),

            texture: norm_slider(recipe.presence.texture),
            clarity: norm_slider(recipe.presence.clarity),
            dehaze: norm_slider(recipe.presence.dehaze),
            vibrance: norm_slider(recipe.presence.vibrance),
            saturation: norm_slider(recipe.presence.saturation),

            cal_shadow_tint: norm_slider(recipe.calibration.shadow_tint),
            cal_red_hue: norm_slider(recipe.calibration.red_hue),
            cal_red_sat: norm_slider(recipe.calibration.red_sat),
            cal_green_hue: norm_slider(recipe.calibration.green_hue),
            cal_green_sat: norm_slider(recipe.calibration.green_sat),
            cal_blue_hue: norm_slider(recipe.calibration.blue_hue),
            cal_blue_sat: norm_slider(recipe.calibration.blue_sat),
            has_calibration: !recipe.calibration.is_neutral(),

            luma_lut: build_curve_lut_1024(&recipe.tone_curve.luma),
            red_lut: build_curve_lut_1024(&recipe.tone_curve.red),
            green_lut: build_curve_lut_1024(&recipe.tone_curve.green),
            blue_lut: build_curve_lut_1024(&recipe.tone_curve.blue),

            hsl: recipe.hsl.as_array(),
            has_hsl: !recipe.hsl.is_neutral(),
            convert_to_grayscale: recipe.convert_to_grayscale,

            cg_shadow_rgb: [
                shadow_rgb_raw[0] - 0.5,
                shadow_rgb_raw[1] - 0.5,
                shadow_rgb_raw[2] - 0.5,
            ],
            cg_mid_rgb: [
                mid_rgb_raw[0] - 0.5,
                mid_rgb_raw[1] - 0.5,
                mid_rgb_raw[2] - 0.5,
            ],
            cg_hi_rgb: [
                hi_rgb_raw[0] - 0.5,
                hi_rgb_raw[1] - 0.5,
                hi_rgb_raw[2] - 0.5,
            ],
            cg_shadow_sat: (recipe.color_grading.shadow_sat.clamp(0, 100) as f32) / 100.0,
            cg_mid_sat: (recipe.color_grading.midtone_sat.clamp(0, 100) as f32) / 100.0,
            cg_hi_sat: (recipe.color_grading.highlight_sat.clamp(0, 100) as f32) / 100.0,
            cg_shadow_lum: norm_slider(recipe.color_grading.shadow_lum),
            cg_mid_lum: norm_slider(recipe.color_grading.midtone_lum),
            cg_hi_lum: norm_slider(recipe.color_grading.highlight_lum),
            cg_blending: (recipe.color_grading.blending.clamp(0, 100) as f32) / 100.0,
            cg_balance: norm_slider(recipe.color_grading.balance),

            amount_factor,
            vignette_amount: norm_slider(recipe.effects.vignette_amount),
            grain_amount: (recipe.effects.grain_amount.clamp(0, 100) as f32) / 100.0,
            grain_size: (recipe.effects.grain_size.clamp(0, 100) as f32) / 100.0,
            grain_frequency: (recipe.effects.grain_frequency.clamp(0, 100) as f32) / 100.0,
        }
    }
}

/// Runs per-pixel color grading without spatial effects so preview and `.cube` LUT stay identical.
#[inline]
pub fn transform_rgb_float(rn: f32, gn: f32, bn: f32, ctx: &RenderContext) -> [f32; 3] {
    let orig_r = clamp01(rn);
    let orig_g = clamp01(gn);
    let orig_b = clamp01(bn);

    if ctx.amount_factor <= 0.0 {
        return [orig_r, orig_g, orig_b];
    }

    let mut r = orig_r;
    let mut g = orig_g;
    let mut bl = orig_b;

    if ctx.has_exposure {
        r *= ctx.exposure_mul;
        g *= ctx.exposure_mul;
        bl *= ctx.exposure_mul;
    }
    if ctx.has_wb {
        r *= ctx.wb_r_mul;
        g *= ctx.wb_g_mul;
        bl *= ctx.wb_b_mul;
    }
    r = clamp01(r);
    g = clamp01(g);
    bl = clamp01(bl);

    if ctx.shadows != 0.0 || ctx.highlights != 0.0 || ctx.blacks != 0.0 || ctx.whites != 0.0 {
        let lum0 = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        let inv_lum = 1.0 - lum0;
        let sh_mask = inv_lum * inv_lum;
        let hi_mask = lum0 * lum0;
        let tone_shift = ctx.shadows * 0.18 * sh_mask
            + ctx.highlights * 0.18 * hi_mask
            + ctx.blacks * 0.08 * sh_mask * inv_lum
            + ctx.whites * 0.08 * hi_mask * lum0;
        if tone_shift != 0.0 {
            r = clamp01(r + tone_shift);
            g = clamp01(g + tone_shift);
            bl = clamp01(bl + tone_shift);
        }
    }
    if ctx.contrast != 0.0 {
        let factor = 1.0 + ctx.contrast * 0.45;
        r = clamp01((r - 0.5) * factor + 0.5);
        g = clamp01((g - 0.5) * factor + 0.5);
        bl = clamp01((bl - 0.5) * factor + 0.5);
    }

    if ctx.has_calibration && !ctx.convert_to_grayscale {
        let lum_cal = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        if ctx.cal_shadow_tint != 0.0 {
            let sw = (1.0 - lum_cal) * (1.0 - lum_cal);
            r = clamp01(r + ctx.cal_shadow_tint * 0.06 * sw);
            g = clamp01(g - ctx.cal_shadow_tint * 0.08 * sw);
            bl = clamp01(bl + ctx.cal_shadow_tint * 0.06 * sw);
        }
        let c_r = (r - lum_cal).max(0.0);
        let c_g = (g - lum_cal).max(0.0);
        let c_b = (bl - lum_cal).max(0.0);
        let c_sum = c_r + c_g + c_b;
        if c_sum > 1e-5 {
            let mut nr = r;
            let mut ng = g;
            let mut nb = bl;
            if ctx.cal_red_hue != 0.0 && c_r > 0.0 {
                if ctx.cal_red_hue > 0.0 {
                    ng += ctx.cal_red_hue * 0.30 * c_r;
                    nb -= ctx.cal_red_hue * 0.08 * c_r;
                } else {
                    nb += -ctx.cal_red_hue * 0.22 * c_r;
                    ng -= -ctx.cal_red_hue * 0.10 * c_r;
                }
            }
            if ctx.cal_green_hue != 0.0 && c_g > 0.0 {
                if ctx.cal_green_hue > 0.0 {
                    nb += ctx.cal_green_hue * 0.28 * c_g;
                    nr -= ctx.cal_green_hue * 0.14 * c_g;
                } else {
                    nr += -ctx.cal_green_hue * 0.26 * c_g;
                    nb -= -ctx.cal_green_hue * 0.10 * c_g;
                }
            }
            if ctx.cal_blue_hue != 0.0 && c_b > 0.0 {
                if ctx.cal_blue_hue < 0.0 {
                    ng += -ctx.cal_blue_hue * 0.32 * c_b;
                    nr -= -ctx.cal_blue_hue * 0.12 * c_b;
                } else {
                    nr += ctx.cal_blue_hue * 0.25 * c_b;
                    ng -= ctx.cal_blue_hue * 0.12 * c_b;
                }
            }
            r = clamp01(nr);
            g = clamp01(ng);
            bl = clamp01(nb);

            if ctx.cal_red_sat != 0.0 || ctx.cal_green_sat != 0.0 || ctx.cal_blue_sat != 0.0 {
                let lum_post = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
                let sat_factor = 1.0
                    + ((c_r * ctx.cal_red_sat + c_g * ctx.cal_green_sat + c_b * ctx.cal_blue_sat)
                        / c_sum)
                        * 0.5;
                r = clamp01(lum_post + (r - lum_post) * sat_factor);
                g = clamp01(lum_post + (g - lum_post) * sat_factor);
                bl = clamp01(lum_post + (bl - lum_post) * sat_factor);
            }
        }
    }

    r = sample_lut(&ctx.luma_lut, sample_lut(&ctx.red_lut, r));
    g = sample_lut(&ctx.luma_lut, sample_lut(&ctx.green_lut, g));
    bl = sample_lut(&ctx.luma_lut, sample_lut(&ctx.blue_lut, bl));

    if ctx.convert_to_grayscale {
        let gray = clamp01(0.2126 * r + 0.7152 * g + 0.0722 * bl);
        r = gray;
        g = gray;
        bl = gray;
    } else if ctx.has_hsl || ctx.saturation != 0.0 || ctx.vibrance != 0.0 {
        let (mut h, mut s, mut l) = rgb_to_hsl(
            f64::from(r) * 255.0,
            f64::from(g) * 255.0,
            f64::from(bl) * 255.0,
        );

        if ctx.has_hsl && s > 0.02 {
            let mut dh = 0.0_f64;
            let mut ds = 0.0_f64;
            let mut dl = 0.0_f64;
            for (idx, def) in HSL_BAND_DEFS.iter().enumerate() {
                let adj = ctx.hsl[idx];
                let ah = f64::from(adj.hue.clamp(-100, 100));
                let as_ = f64::from(adj.sat.clamp(-100, 100));
                let al = f64::from(adj.lum.clamp(-100, 100));
                if ah == 0.0 && as_ == 0.0 && al == 0.0 {
                    continue;
                }
                let dist = circular_dist(h, def.center);
                if dist < def.width {
                    let w = 0.5 * (1.0 + (std::f64::consts::PI * dist / def.width).cos());
                    dh += (ah / 100.0) * 28.0 * w;
                    ds += (as_ / 100.0) * w;
                    dl += (al / 100.0) * 0.22 * w;
                }
            }
            h = (h + dh).rem_euclid(360.0);
            s = (s * (1.0 + ds)).clamp(0.0, 1.0);
            l = (l + dl * s).clamp(0.0, 1.0);
        }

        if ctx.vibrance != 0.0 {
            s = (s + f64::from(ctx.vibrance) * (1.0 - s) * s * 0.8).clamp(0.0, 1.0);
        }
        if ctx.saturation != 0.0 {
            s = (s * (1.0 + f64::from(ctx.saturation))).clamp(0.0, 1.0);
        }

        let [nr, ng, nb] = hsl_to_rgb_float(h, s, l);
        r = nr;
        g = ng;
        bl = nb;
    }

    // Point-wise tonal approximation so `.cube` LUT matches live preview.
    if ctx.clarity != 0.0 || ctx.texture != 0.0 || ctx.dehaze != 0.0 {
        let lum_p = clamp01(0.2126 * r + 0.7152 * g + 0.0722 * bl);
        let mid_w = (4.0 * lum_p * (1.0 - lum_p)).max(0.0);
        let micro_delta =
            (ctx.clarity * 0.14 + ctx.texture * 0.05) * (lum_p - 0.5) * mid_w;
        if micro_delta != 0.0 {
            r = clamp01(r + micro_delta);
            g = clamp01(g + micro_delta);
            bl = clamp01(bl + micro_delta);
        }
        if ctx.dehaze != 0.0 {
            let black_shift = -ctx.dehaze * 0.05 * (1.0 - lum_p);
            let dh_contrast = 1.0 + ctx.dehaze * 0.22;
            r = clamp01((r - 0.5) * dh_contrast + 0.5 + black_shift);
            g = clamp01((g - 0.5) * dh_contrast + 0.5 + black_shift);
            bl = clamp01((bl - 0.5) * dh_contrast + 0.5 + black_shift);
            if !ctx.convert_to_grayscale {
                let lum_d = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
                let sat_boost = 1.0 + ctx.dehaze * 0.12;
                r = clamp01(lum_d + (r - lum_d) * sat_boost);
                g = clamp01(lum_d + (g - lum_d) * sat_boost);
                bl = clamp01(lum_d + (bl - lum_d) * sat_boost);
            }
        }
    }

    let has_cg_lum = ctx.cg_shadow_lum != 0.0 || ctx.cg_mid_lum != 0.0 || ctx.cg_hi_lum != 0.0;
    let has_cg_sat = !ctx.convert_to_grayscale
        && (ctx.cg_shadow_sat > 0.0 || ctx.cg_mid_sat > 0.0 || ctx.cg_hi_sat > 0.0);
    if has_cg_lum || has_cg_sat {
        let lum1 = clamp01(0.2126 * r + 0.7152 * g + 0.0722 * bl);
        let u = lum1.powf(2.0_f32.powf(-ctx.cg_balance));
        let zone_exp = 3.0 - ctx.cg_blending * 1.6;
        let s_mask = (1.0 - u).powf(zone_exp);
        let h_mask = u.powf(zone_exp);
        let m_mask = (4.0 * u * (1.0 - u))
            .max(0.0)
            .powf(0.7 + (1.0 - ctx.cg_blending) * 1.1);

        if has_cg_lum {
            let cg_lum_shift =
                (ctx.cg_shadow_lum * s_mask + ctx.cg_mid_lum * m_mask + ctx.cg_hi_lum * h_mask)
                    * 0.16;
            r = clamp01(r + cg_lum_shift);
            g = clamp01(g + cg_lum_shift);
            bl = clamp01(bl + cg_lum_shift);
        }

        if has_cg_sat {
            let s_str = ctx.cg_shadow_sat * 0.22 * s_mask;
            let m_str = ctx.cg_mid_sat * 0.16 * m_mask;
            let h_str = ctx.cg_hi_sat * 0.20 * h_mask;
            if s_str > 0.0 || m_str > 0.0 || h_str > 0.0 {
                r = clamp01(
                    r + ctx.cg_shadow_rgb[0] * s_str
                        + ctx.cg_mid_rgb[0] * m_str
                        + ctx.cg_hi_rgb[0] * h_str,
                );
                g = clamp01(
                    g + ctx.cg_shadow_rgb[1] * s_str
                        + ctx.cg_mid_rgb[1] * m_str
                        + ctx.cg_hi_rgb[1] * h_str,
                );
                bl = clamp01(
                    bl + ctx.cg_shadow_rgb[2] * s_str
                        + ctx.cg_mid_rgb[2] * m_str
                        + ctx.cg_hi_rgb[2] * h_str,
                );
            }
        }
    }

    if (ctx.amount_factor - 1.0).abs() > 1e-5 {
        r = clamp01(orig_r + (r - orig_r) * ctx.amount_factor);
        g = clamp01(orig_g + (g - orig_g) * ctx.amount_factor);
        bl = clamp01(orig_b + (bl - orig_b) * ctx.amount_factor);
    }

    [r, g, bl]
}

/// Deterministic spatial hash in `[-1.0, 1.0]` so grain never flickers while dragging sliders.
#[inline]
fn deterministic_grain_hash(x: u32, y: u32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393))
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(0x9E37_79B9);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h as f32 / 2_147_483_648.0) - 1.0
}

#[inline]
fn apply_spatial_effects(
    rgb: [f32; 3],
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    ctx: &RenderContext,
) -> [f32; 3] {
    let mut r = rgb[0];
    let mut g = rgb[1];
    let mut b = rgb[2];

    if ctx.vignette_amount != 0.0 && ctx.amount_factor > 0.0 {
        let nx = ((x as f32 + 0.5) / (width as f32)) * 2.0 - 1.0;
        let ny = ((y as f32 + 0.5) / (height as f32)) * 2.0 - 1.0;
        let r2 = (nx * nx + ny * ny) * 0.5;
        let falloff = ((r2 - 0.25).max(0.0) / 0.75).powf(1.8);
        let vig_scale = (1.0
            + ctx.vignette_amount * 0.65 * falloff * ctx.amount_factor.min(1.5))
        .clamp(0.05, 1.85);
        r = clamp01(r * vig_scale);
        g = clamp01(g * vig_scale);
        b = clamp01(b * vig_scale);
    }

    if ctx.grain_amount > 0.0 && ctx.amount_factor > 0.0 {
        let cell = 1.0 + ctx.grain_size * 2.5;
        let cx = ((x as f32) / cell).floor() as u32;
        let cy = ((y as f32) / cell).floor() as u32;
        let coarse = deterministic_grain_hash(cx, cy);
        let fine = deterministic_grain_hash(x, y);
        let rough = ctx.grain_frequency;
        let noise = coarse * (1.0 - rough * 0.5) + fine * (rough * 0.5);
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let mid_w = 0.35 + 0.65 * (4.0 * lum * (1.0 - lum)).max(0.0);
        let delta = noise * ctx.grain_amount * 0.14 * mid_w * ctx.amount_factor.min(1.5);
        r = clamp01(r + delta);
        g = clamp01(g + delta);
        b = clamp01(b + delta);
    }

    [r, g, b]
}

/// Grades an RGB24 buffer in parallel; set `include_spatial = false` for LUT-equivalent output.
pub fn apply_recipe_to_rgb(
    rgb: &[u8],
    width: u32,
    height: u32,
    recipe: &PresetRecipe,
    include_spatial: bool,
) -> Result<Vec<u8>, CoreError> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "Image width and height must be greater than zero.".to_string(),
        ));
    }
    let row_bytes = (width as usize)
        .checked_mul(3)
        .ok_or_else(|| CoreError::InvalidInput("Row stride overflow.".to_string()))?;
    let total_bytes = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| CoreError::InvalidInput("Image byte size overflow.".to_string()))?;
    if rgb.len() < total_bytes {
        return Err(CoreError::InvalidInput(format!(
            "RGB buffer too small: got {} bytes, expected at least {} bytes.",
            rgb.len(),
            total_bytes
        )));
    }

    let ctx = RenderContext::new(recipe);
    let do_spatial = include_spatial && (ctx.vignette_amount != 0.0 || ctx.grain_amount > 0.0);
    let mut out = vec![0u8; total_bytes];

    out.par_chunks_mut(row_bytes)
        .enumerate()
        .for_each(|(y, out_row)| {
            let in_row = &rgb[y * row_bytes..(y + 1) * row_bytes];
            for x in 0..(width as usize) {
                let off = x * 3;
                let rn = f32::from(in_row[off]) / 255.0;
                let gn = f32::from(in_row[off + 1]) / 255.0;
                let bn = f32::from(in_row[off + 2]) / 255.0;

                let mut graded = transform_rgb_float(rn, gn, bn, &ctx);
                if do_spatial {
                    graded = apply_spatial_effects(graded, x as u32, y as u32, width, height, &ctx);
                }

                out_row[off] = (graded[0] * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;
                out_row[off + 1] = (graded[1] * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;
                out_row[off + 2] = (graded[2] * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;
            }
        });

    Ok(out)
}

// Heap-allocated 4x256 bins keep Rayon work-stealing stack frames small on Windows GNU.
#[inline]
fn new_hist_bins() -> Vec<u32> {
    vec![0u32; 1024]
}

#[inline]
fn merge_hist_bins(mut a: Vec<u32>, b: Vec<u32>) -> Vec<u32> {
    for (dst, src) in a.iter_mut().zip(b.iter()) {
        *dst += *src;
    }
    a
}

fn hist_bins_to_data(bins: Vec<u32>, total_pixels: usize) -> HistogramData {
    HistogramData {
        r: bins[0..256].to_vec(),
        g: bins[256..512].to_vec(),
        b: bins[512..768].to_vec(),
        luma: bins[768..1024].to_vec(),
        total_pixels: total_pixels.min(u32::MAX as usize) as u32,
    }
}

pub fn compute_histogram(rgb: &[u8]) -> HistogramData {
    let px_count = rgb.len() / 3;
    if px_count == 0 {
        return HistogramData::empty();
    }

    let usable = &rgb[..px_count * 3];
    let bins = usable
        .par_chunks(3 * 4096)
        .fold(new_hist_bins, |mut h, chunk| {
            for px in chunk.chunks_exact(3) {
                let r = px[0];
                let g = px[1];
                let b = px[2];
                h[usize::from(r)] += 1;
                h[256 + usize::from(g)] += 1;
                h[512 + usize::from(b)] += 1;
                let lum = (0.2126 * f32::from(r)
                    + 0.7152 * f32::from(g)
                    + 0.0722 * f32::from(b)
                    + 0.5)
                    .floor()
                    .clamp(0.0, 255.0) as usize;
                h[768 + lum] += 1;
            }
            h
        })
        .reduce(new_hist_bins, merge_hist_bins);

    hist_bins_to_data(bins, px_count)
}

pub fn apply_recipe_and_histogram(
    rgb: &[u8],
    width: u32,
    height: u32,
    recipe: &PresetRecipe,
) -> Result<(Vec<u8>, HistogramData), CoreError> {
    let graded = apply_recipe_to_rgb(rgb, width, height, recipe, true)?;
    let histogram = compute_histogram(&graded);
    Ok((graded, histogram))
}

/// Grades RGB24 into RGBA32 and accumulates the 256-bin histogram in a single parallel pass.
pub fn apply_recipe_to_rgba_and_histogram(
    rgb: &[u8],
    width: u32,
    height: u32,
    recipe: &PresetRecipe,
) -> Result<(Vec<u8>, HistogramData), CoreError> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput(
            "Image width and height must be greater than zero.".to_string(),
        ));
    }
    let px_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| CoreError::InvalidInput("Image dimensions overflow.".to_string()))?;
    let in_row_bytes = (width as usize)
        .checked_mul(3)
        .ok_or_else(|| CoreError::InvalidInput("Row stride overflow.".to_string()))?;
    let in_total_bytes = in_row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| CoreError::InvalidInput("Image byte size overflow.".to_string()))?;
    if rgb.len() < in_total_bytes {
        return Err(CoreError::InvalidInput(format!(
            "RGB buffer too small: got {} bytes, expected at least {} bytes.",
            rgb.len(),
            in_total_bytes
        )));
    }
    let out_row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| CoreError::InvalidInput("RGBA row stride overflow.".to_string()))?;
    let out_total_bytes = out_row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| CoreError::InvalidInput("RGBA buffer size overflow.".to_string()))?;

    let ctx = RenderContext::new(recipe);
    let do_spatial = ctx.vignette_amount != 0.0 || ctx.grain_amount > 0.0;
    let mut out_rgba = vec![0u8; out_total_bytes];

    let bins = out_rgba
        .par_chunks_mut(out_row_bytes)
        .enumerate()
        .fold(new_hist_bins, |mut h, (y, out_row)| {
            let in_row = &rgb[y * in_row_bytes..(y + 1) * in_row_bytes];
            for x in 0..(width as usize) {
                let in_off = x * 3;
                let out_off = x * 4;
                let rn = f32::from(in_row[in_off]) / 255.0;
                let gn = f32::from(in_row[in_off + 1]) / 255.0;
                let bn = f32::from(in_row[in_off + 2]) / 255.0;

                let mut graded = transform_rgb_float(rn, gn, bn, &ctx);
                if do_spatial {
                    graded =
                        apply_spatial_effects(graded, x as u32, y as u32, width, height, &ctx);
                }

                let r8 = (graded[0] * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;
                let g8 = (graded[1] * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;
                let b8 = (graded[2] * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8;

                out_row[out_off] = r8;
                out_row[out_off + 1] = g8;
                out_row[out_off + 2] = b8;
                out_row[out_off + 3] = 255;

                h[usize::from(r8)] += 1;
                h[256 + usize::from(g8)] += 1;
                h[512 + usize::from(b8)] += 1;
                let lum = (0.2126 * f32::from(r8)
                    + 0.7152 * f32::from(g8)
                    + 0.0722 * f32::from(b8)
                    + 0.5)
                    .floor()
                    .clamp(0.0, 255.0) as usize;
                h[768 + lum] += 1;
            }
            h
        })
        .reduce(new_hist_bins, merge_hist_bins);

    Ok((out_rgba, hist_bins_to_data(bins, px_count)))
}
