use std::fmt::Write;

use crate::curve::normalize_curve;
use crate::model::{
    generate_xmp_uuid, is_valid_xmp_uuid, PresetRecipe, DEFAULT_CAMERA_PROFILE,
    DEFAULT_DESCRIPTION, DEFAULT_PRESET_GROUP, DEFAULT_PRESET_NAME,
};

const HSL_XML_NAMES: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Aqua", "Blue", "Purple", "Magenta",
];

pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fmt_signed(v: i32) -> String {
    let n = v.clamp(-100, 100);
    if n > 0 {
        format!("+{n}")
    } else {
        format!("{n}")
    }
}

fn fmt_float_signed(v: f32, lo: f32, hi: f32) -> String {
    let clamped = if v.is_finite() { v.clamp(lo, hi) } else { 0.0 };
    if clamped.abs() < 0.005 {
        return "0.00".to_string();
    }
    if clamped > 0.0 {
        format!("+{clamped:.2}")
    } else {
        format!("{clamped:.2}")
    }
}

fn render_curve_seq(out: &mut String, tag: &str, points: &[[u8; 2]]) {
    let norm = normalize_curve(points);
    let _ = writeln!(out, "   <{tag}>");
    let _ = writeln!(out, "    <rdf:Seq>");
    for [x, y] in norm {
        let _ = writeln!(out, "     <rdf:li>{x}, {y}</rdf:li>");
    }
    let _ = writeln!(out, "    </rdf:Seq>");
    let _ = writeln!(out, "   </{tag}>");
}

/// Emits Adobe Camera Raw XMP (`ProcessVersion="15.4"`, `Version="17.4"`, UTF-8 without BOM).
pub fn render_xmp(recipe: &PresetRecipe) -> String {
    let uuid = if is_valid_xmp_uuid(&recipe.uuid) {
        recipe.uuid.to_uppercase()
    } else {
        generate_xmp_uuid()
    };

    let preset_name = escape_xml(if recipe.name.trim().is_empty() {
        DEFAULT_PRESET_NAME
    } else {
        recipe.name.as_str()
    });
    let group_name = escape_xml(if recipe.group.trim().is_empty() {
        DEFAULT_PRESET_GROUP
    } else {
        recipe.group.as_str()
    });
    let description = escape_xml(if recipe.description.trim().is_empty() {
        DEFAULT_DESCRIPTION
    } else {
        recipe.description.as_str()
    });
    let camera_profile = escape_xml(if recipe.camera_profile.trim().is_empty() {
        DEFAULT_CAMERA_PROFILE
    } else {
        recipe.camera_profile.as_str()
    });
    let convert_gray = if recipe.convert_to_grayscale {
        "True"
    } else {
        "False"
    };

    let mut out = String::with_capacity(4096);
    out.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Adobe XMP Core 7.0-c000 1.000000, 0000/00/00-00:00:00        \">\n");
    out.push_str(" <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    out.push_str("  <rdf:Description rdf:about=\"\"\n");
    out.push_str("    xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n");
    out.push_str("   crs:PresetType=\"Normal\"\n");
    out.push_str("   crs:Cluster=\"\"\n");
    let _ = writeln!(out, "   crs:UUID=\"{uuid}\"");
    out.push_str("   crs:SupportsAmount2=\"True\"\n");
    out.push_str("   crs:SupportsAmount=\"True\"\n");
    out.push_str("   crs:SupportsColor=\"True\"\n");
    out.push_str("   crs:SupportsMonochrome=\"True\"\n");
    out.push_str("   crs:SupportsHighDynamicRange=\"True\"\n");
    out.push_str("   crs:SupportsNormalDynamicRange=\"True\"\n");
    out.push_str("   crs:SupportsSceneReferred=\"True\"\n");
    out.push_str("   crs:SupportsOutputReferred=\"True\"\n");
    out.push_str("   crs:RequiresRGBTables=\"False\"\n");
    out.push_str("   crs:ShowInPresets=\"True\"\n");
    out.push_str("   crs:ShowInQuickActions=\"False\"\n");
    out.push_str("   crs:CameraModelRestriction=\"\"\n");
    out.push_str("   crs:Copyright=\"Malingwarna\"\n");
    out.push_str("   crs:ContactInfo=\"\"\n");
    out.push_str("   crs:Version=\"17.4\"\n");
    out.push_str("   crs:ProcessVersion=\"15.4\"\n");

    // Omit crs:Exposure2012 at 0.0 so Lightroom preserves each photo's exposure.
    if recipe.basic.exposure.is_finite() && recipe.basic.exposure.abs() >= 0.01 {
        let _ = writeln!(
            out,
            "   crs:Exposure2012=\"{}\"",
            fmt_float_signed(recipe.basic.exposure, -5.0, 5.0)
        );
    }

    // Omit WhiteBalance tags when raw_safe_wb is enabled or deltas are zero to keep WB As Shot.
    let eff_temp = if recipe.raw_safe_wb {
        0
    } else {
        recipe.basic.temp_delta.clamp(-100, 100)
    };
    let eff_tint = if recipe.raw_safe_wb {
        0
    } else {
        recipe.basic.tint_delta.clamp(-100, 100)
    };
    if eff_temp != 0 || eff_tint != 0 {
        out.push_str("   crs:WhiteBalance=\"Custom\"\n");
        if eff_temp != 0 {
            let _ = writeln!(
                out,
                "   crs:IncrementalTemperature=\"{}\"",
                fmt_signed(eff_temp)
            );
        }
        if eff_tint != 0 {
            let _ = writeln!(out, "   crs:IncrementalTint=\"{}\"", fmt_signed(eff_tint));
        }
    }

    let _ = writeln!(
        out,
        "   crs:Contrast2012=\"{}\"",
        fmt_signed(recipe.basic.contrast)
    );
    let _ = writeln!(
        out,
        "   crs:Highlights2012=\"{}\"",
        fmt_signed(recipe.basic.highlights)
    );
    let _ = writeln!(
        out,
        "   crs:Shadows2012=\"{}\"",
        fmt_signed(recipe.basic.shadows)
    );
    let _ = writeln!(
        out,
        "   crs:Whites2012=\"{}\"",
        fmt_signed(recipe.basic.whites)
    );
    let _ = writeln!(
        out,
        "   crs:Blacks2012=\"{}\"",
        fmt_signed(recipe.basic.blacks)
    );
    let _ = writeln!(
        out,
        "   crs:Texture=\"{}\"",
        fmt_signed(recipe.presence.texture)
    );
    let _ = writeln!(
        out,
        "   crs:Clarity2012=\"{}\"",
        fmt_signed(recipe.presence.clarity)
    );
    let _ = writeln!(
        out,
        "   crs:Dehaze=\"{}\"",
        fmt_signed(recipe.presence.dehaze)
    );
    let _ = writeln!(
        out,
        "   crs:Vibrance=\"{}\"",
        fmt_signed(recipe.presence.vibrance)
    );
    let _ = writeln!(
        out,
        "   crs:Saturation=\"{}\"",
        fmt_signed(recipe.presence.saturation)
    );

    out.push_str("   crs:ParametricShadows=\"0\"\n");
    out.push_str("   crs:ParametricDarks=\"0\"\n");
    out.push_str("   crs:ParametricLights=\"0\"\n");
    out.push_str("   crs:ParametricHighlights=\"0\"\n");
    out.push_str("   crs:ParametricShadowSplit=\"25\"\n");
    out.push_str("   crs:ParametricMidtoneSplit=\"50\"\n");
    out.push_str("   crs:ParametricHighlightSplit=\"75\"\n");

    let _ = writeln!(
        out,
        "   crs:Sharpness=\"{}\"",
        recipe.effects.sharpness.clamp(0, 150)
    );
    out.push_str("   crs:SharpenRadius=\"+1.0\"\n");
    out.push_str("   crs:SharpenDetail=\"25\"\n");
    out.push_str("   crs:SharpenEdgeMasking=\"0\"\n");

    let hsl_arr = recipe.hsl.as_array();
    for (idx, xml_name) in HSL_XML_NAMES.iter().enumerate() {
        let _ = writeln!(
            out,
            "   crs:HueAdjustment{xml_name}=\"{}\"",
            fmt_signed(hsl_arr[idx].hue)
        );
    }
    for (idx, xml_name) in HSL_XML_NAMES.iter().enumerate() {
        let _ = writeln!(
            out,
            "   crs:SaturationAdjustment{xml_name}=\"{}\"",
            fmt_signed(hsl_arr[idx].sat)
        );
    }
    for (idx, xml_name) in HSL_XML_NAMES.iter().enumerate() {
        let _ = writeln!(
            out,
            "   crs:LuminanceAdjustment{xml_name}=\"{}\"",
            fmt_signed(hsl_arr[idx].lum)
        );
    }

    let cg = &recipe.color_grading;
    let _ = writeln!(
        out,
        "   crs:SplitToningShadowHue=\"{}\"",
        cg.shadow_hue.clamp(0, 360)
    );
    let _ = writeln!(
        out,
        "   crs:SplitToningShadowSaturation=\"{}\"",
        cg.shadow_sat.clamp(0, 100)
    );
    let _ = writeln!(
        out,
        "   crs:SplitToningHighlightHue=\"{}\"",
        cg.highlight_hue.clamp(0, 360)
    );
    let _ = writeln!(
        out,
        "   crs:SplitToningHighlightSaturation=\"{}\"",
        cg.highlight_sat.clamp(0, 100)
    );
    let _ = writeln!(
        out,
        "   crs:SplitToningBalance=\"{}\"",
        fmt_signed(cg.balance)
    );
    let _ = writeln!(
        out,
        "   crs:ColorGradeMidtoneHue=\"{}\"",
        cg.midtone_hue.clamp(0, 360)
    );
    let _ = writeln!(
        out,
        "   crs:ColorGradeMidtoneSat=\"{}\"",
        cg.midtone_sat.clamp(0, 100)
    );
    let _ = writeln!(
        out,
        "   crs:ColorGradeShadowLum=\"{}\"",
        fmt_signed(cg.shadow_lum)
    );
    let _ = writeln!(
        out,
        "   crs:ColorGradeMidtoneLum=\"{}\"",
        fmt_signed(cg.midtone_lum)
    );
    let _ = writeln!(
        out,
        "   crs:ColorGradeHighlightLum=\"{}\"",
        fmt_signed(cg.highlight_lum)
    );
    let _ = writeln!(
        out,
        "   crs:ColorGradeBlending=\"{}\"",
        cg.blending.clamp(0, 100)
    );
    out.push_str("   crs:ColorGradeGlobalHue=\"0\"\n");
    out.push_str("   crs:ColorGradeGlobalSat=\"0\"\n");
    out.push_str("   crs:ColorGradeGlobalLum=\"0\"\n");

    let fx = &recipe.effects;
    let _ = writeln!(out, "   crs:GrainAmount=\"{}\"", fx.grain_amount.clamp(0, 100));
    let _ = writeln!(out, "   crs:GrainSize=\"{}\"", fx.grain_size.clamp(0, 100));
    let _ = writeln!(
        out,
        "   crs:GrainFrequency=\"{}\"",
        fx.grain_frequency.clamp(0, 100)
    );
    let _ = writeln!(
        out,
        "   crs:PostCropVignetteAmount=\"{}\"",
        fmt_signed(fx.vignette_amount)
    );

    let cal = &recipe.calibration;
    let _ = writeln!(out, "   crs:ShadowTint=\"{}\"", fmt_signed(cal.shadow_tint));
    let _ = writeln!(out, "   crs:RedHue=\"{}\"", fmt_signed(cal.red_hue));
    let _ = writeln!(out, "   crs:RedSaturation=\"{}\"", fmt_signed(cal.red_sat));
    let _ = writeln!(out, "   crs:GreenHue=\"{}\"", fmt_signed(cal.green_hue));
    let _ = writeln!(
        out,
        "   crs:GreenSaturation=\"{}\"",
        fmt_signed(cal.green_sat)
    );
    let _ = writeln!(out, "   crs:BlueHue=\"{}\"", fmt_signed(cal.blue_hue));
    let _ = writeln!(out, "   crs:BlueSaturation=\"{}\"", fmt_signed(cal.blue_sat));

    let _ = writeln!(out, "   crs:ConvertToGrayscale=\"{convert_gray}\"");
    out.push_str("   crs:ToneCurveName2012=\"Custom\"\n");
    let _ = writeln!(out, "   crs:CameraProfile=\"{camera_profile}\"");
    out.push_str("   crs:HasSettings=\"True\">\n");

    out.push_str("   <crs:Name>\n");
    out.push_str("    <rdf:Alt>\n");
    let _ = writeln!(out, "     <rdf:li xml:lang=\"x-default\">{preset_name}</rdf:li>");
    out.push_str("    </rdf:Alt>\n");
    out.push_str("   </crs:Name>\n");

    out.push_str("   <crs:ShortName>\n");
    out.push_str("    <rdf:Alt>\n");
    out.push_str("     <rdf:li xml:lang=\"x-default\"/>\n");
    out.push_str("    </rdf:Alt>\n");
    out.push_str("   </crs:ShortName>\n");

    out.push_str("   <crs:SortName>\n");
    out.push_str("    <rdf:Alt>\n");
    out.push_str("     <rdf:li xml:lang=\"x-default\"/>\n");
    out.push_str("    </rdf:Alt>\n");
    out.push_str("   </crs:SortName>\n");

    out.push_str("   <crs:Group>\n");
    out.push_str("    <rdf:Alt>\n");
    let _ = writeln!(out, "     <rdf:li xml:lang=\"x-default\">{group_name}</rdf:li>");
    out.push_str("    </rdf:Alt>\n");
    out.push_str("   </crs:Group>\n");

    out.push_str("   <crs:Description>\n");
    out.push_str("    <rdf:Alt>\n");
    let _ = writeln!(out, "     <rdf:li xml:lang=\"x-default\">{description}</rdf:li>");
    out.push_str("    </rdf:Alt>\n");
    out.push_str("   </crs:Description>\n");

    render_curve_seq(&mut out, "crs:ToneCurvePV2012", &recipe.tone_curve.luma);
    render_curve_seq(&mut out, "crs:ToneCurvePV2012Red", &recipe.tone_curve.red);
    render_curve_seq(&mut out, "crs:ToneCurvePV2012Green", &recipe.tone_curve.green);
    render_curve_seq(&mut out, "crs:ToneCurvePV2012Blue", &recipe.tone_curve.blue);

    out.push_str("  </rdf:Description>\n");
    out.push_str(" </rdf:RDF>\n");
    out.push_str("</x:xmpmeta>\n");
    out
}
