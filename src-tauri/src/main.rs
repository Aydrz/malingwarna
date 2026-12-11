#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    malingwarna_lib::run();
}

#[cfg(test)]
mod tests {
    use malingwarna_core::{
        apply_recipe_to_rgba_and_histogram, pack_preview_frame_rgba, PresetRecipe,
        MWF1_HEADER_BYTES, MWF1_MAGIC,
    };
    use malingwarna_lib::commands::extract_bytes_from_body;
    use tauri::ipc::InvokeBody;

    #[test]
    fn test_recipe_json_roundtrip_and_mwf1_exposure_shift() {
        let json = r#"{
            "uuid": "0123456789ABCDEF0123456789ABCDEF",
            "name": "Test Preset",
            "group": "Malingwarna",
            "description": "IPC Test",
            "cameraProfile": "Adobe Color",
            "convertToGrayscale": false,
            "rawSafeWb": true,
            "skinGuard": true,
            "lockExposure": false,
            "amount": 99.0,
            "basic": {
                "exposure": 5.0,
                "tempDelta": 0,
                "tintDelta": 0,
                "contrast": 80,
                "highlights": 0,
                "shadows": 0,
                "whites": 0,
                "blacks": 0
            },
            "presence": {
                "texture": 0,
                "clarity": 0,
                "dehaze": 0,
                "vibrance": 0,
                "saturation": 0
            },
            "toneCurve": {
                "luma": [[0, 0], [255, 255]],
                "red": [[0, 0], [255, 255]],
                "green": [[0, 0], [255, 255]],
                "blue": [[0, 0], [255, 255]]
            },
            "hsl": {
                "red": {"hue": 0, "sat": 0, "lum": 0},
                "orange": {"hue": 0, "sat": 0, "lum": 0},
                "yellow": {"hue": 0, "sat": 0, "lum": 0},
                "green": {"hue": 0, "sat": 0, "lum": 0},
                "aqua": {"hue": 0, "sat": 0, "lum": 0},
                "blue": {"hue": 0, "sat": 0, "lum": 0},
                "purple": {"hue": 0, "sat": 0, "lum": 0},
                "magenta": {"hue": 0, "sat": 0, "lum": 0}
            },
            "colorGrading": {
                "shadowHue": 0, "shadowSat": 0, "shadowLum": 0,
                "midtoneHue": 0, "midtoneSat": 0, "midtoneLum": 0,
                "highlightHue": 0, "highlightSat": 0, "highlightLum": 0,
                "blending": 50, "balance": 0
            },
            "calibration": {
                "shadowTint": 0, "redHue": 0, "redSat": 0,
                "greenHue": 0, "greenSat": 0, "blueHue": 0, "blueSat": 0
            },
            "effects": {
                "grainAmount": 0, "grainSize": 25, "grainFrequency": 50,
                "vignetteAmount": 0, "sharpness": 35
            }
        }"#;

        let recipe: PresetRecipe =
            serde_json::from_str(json).expect("valid camelCase PresetRecipe");
        assert!((recipe.basic.exposure - 5.0).abs() < 1e-5);
        assert_eq!(recipe.basic.contrast, 80);
        assert!((recipe.amount - 99.0).abs() < 1e-5);

        let width = 32u32;
        let height = 32u32;
        let pixel_count = (width * height) as usize;
        let mut src_rgb = Vec::with_capacity(pixel_count * 3);
        for y in 0..height {
            for x in 0..width {
                let v = (40 + ((x + y) % 80)) as u8;
                src_rgb.extend_from_slice(&[v, v.saturating_add(5), v.saturating_sub(5)]);
            }
        }

        let baseline = PresetRecipe::identity();
        let (base_rgba, base_hist) =
            apply_recipe_to_rgba_and_histogram(&src_rgb, width, height, &baseline).unwrap();
        let (graded_rgba, graded_hist) =
            apply_recipe_to_rgba_and_histogram(&src_rgb, width, height, &recipe).unwrap();

        let packet = pack_preview_frame_rgba(&graded_rgba, width, height, &graded_hist);
        assert_eq!(&packet[0..4], MWF1_MAGIC);
        assert_eq!(packet.len(), MWF1_HEADER_BYTES + pixel_count * 4);
        assert_eq!(u32::from_le_bytes(packet[4..8].try_into().unwrap()), width);
        assert_eq!(u32::from_le_bytes(packet[8..12].try_into().unwrap()), height);

        let mean_luma = |rgba: &[u8]| -> f64 {
            let sum: f64 = rgba
                .chunks_exact(4)
                .map(|px| 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64)
                .sum();
            sum / pixel_count as f64
        };
        assert!(mean_luma(&graded_rgba) > mean_luma(&base_rgba) + 120.0);

        let base_bright: u32 = base_hist.luma[250..=255].iter().sum();
        let graded_bright: u32 = graded_hist.luma[250..=255].iter().sum();
        assert_eq!(base_bright, 0);
        assert!(graded_bright > (pixel_count as u32) / 2);
    }

    #[test]
    fn test_extract_bytes_from_body_raw_and_json_fallback() {
        let raw = InvokeBody::Raw(vec![10, 20, 255]);
        assert_eq!(extract_bytes_from_body(&raw).unwrap(), vec![10, 20, 255]);

        let json_arr = InvokeBody::Json(serde_json::json!([10, 20, 255]));
        assert_eq!(
            extract_bytes_from_body(&json_arr).unwrap(),
            vec![10, 20, 255]
        );

        let bad_val = InvokeBody::Json(serde_json::json!([300]));
        assert!(extract_bytes_from_body(&bad_val).is_err());
    }
}
