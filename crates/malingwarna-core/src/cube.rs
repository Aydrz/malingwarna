use std::fmt::Write;

use rayon::prelude::*;

use crate::model::{CoreError, PresetRecipe};
use crate::processor::{transform_rgb_float, RenderContext};

pub const SUPPORTED_CUBE_SIZES: [u8; 3] = [17, 33, 65];

pub fn cube_row_count(size: u8) -> Result<usize, CoreError> {
    if !SUPPORTED_CUBE_SIZES.contains(&size) {
        return Err(CoreError::InvalidCubeSize(size));
    }
    let n = usize::from(size);
    Ok(n * n * n)
}

#[inline]
fn fmt_channel(v: f32) -> f32 {
    let c = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    if c == 0.0 {
        0.0
    } else {
        c
    }
}

/// Emits an Adobe/Iridas 3D LUT in B-outer, G-middle, R-fastest order (sizes 17, 33, 65).
/// Excludes spatial preview effects (vignette, grain); bakes Preset Amount (0..200%).
pub fn render_cube_lut(recipe: &PresetRecipe, size: u8) -> Result<String, CoreError> {
    let total_rows = cube_row_count(size)?;
    let n = usize::from(size);
    let denom = (n - 1) as f32;
    let ctx = RenderContext::new(recipe);

    let clean_title: String = recipe
        .name
        .chars()
        .filter(|&c| c != '"' && c != '\r' && c != '\n')
        .collect();
    let title = if clean_title.trim().is_empty() {
        "Malingwarna LUT"
    } else {
        clean_title.trim()
    };

    let slices: Vec<String> = (0..n)
        .into_par_iter()
        .map(|b| {
            let bn = (b as f32) / denom;
            let mut chunk = String::with_capacity(n * n * 28);
            for g in 0..n {
                let gn = (g as f32) / denom;
                for r in 0..n {
                    let rn = (r as f32) / denom;
                    let [ro, go, bo] = transform_rgb_float(rn, gn, bn, &ctx);
                    let _ = writeln!(
                        chunk,
                        "{:.6} {:.6} {:.6}",
                        fmt_channel(ro),
                        fmt_channel(go),
                        fmt_channel(bo)
                    );
                }
            }
            chunk
        })
        .collect();

    let mut out = String::with_capacity(128 + total_rows * 28);
    let _ = writeln!(out, "TITLE \"{title}\"");
    let _ = writeln!(out, "LUT_3D_SIZE {n}");
    out.push_str("DOMAIN_MIN 0.0 0.0 0.0\n");
    out.push_str("DOMAIN_MAX 1.0 1.0 1.0\n\n");
    for slice in slices {
        out.push_str(&slice);
    }
    Ok(out)
}
