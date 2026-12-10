pub mod color_math;
pub mod cube;
pub mod curve;
pub mod image_io;
pub mod model;
pub mod processor;
pub mod raw_preview;
pub mod storage;
pub mod xmp;

pub use color_math::{
    analyze_pixels, apply_skin_guard, circular_delta, circular_dist, hsl_to_rgb, hsl_to_rgb_float,
    rgb_to_hsl, suggest_base_recipe, suggest_matched_recipe,
};
pub use cube::{cube_row_count, render_cube_lut, SUPPORTED_CUBE_SIZES};
pub use curve::{
    build_curve_lut_1024, build_curve_lut_256, eval_monotone_curve, normalize_curve,
    normalize_curve_f32, sample_lut, MonotoneCurve,
};
pub use image_io::{
    encode_fast_jpeg, encode_fast_png, fast_resize_rgb, load_image_from_bytes,
    load_image_from_path, pack_preview_frame_rgba, render_comparison_strip_png, resize_rgb,
    ComparisonPanel, DEFAULT_ANALYSIS_MAX_DIM, DEFAULT_FAST_PROXY_MAX_DIM,
    DEFAULT_PREVIEW_MAX_DIM, DEFAULT_THUMB_MAX_DIM, MWF1_HEADER_BYTES, MWF1_MAGIC,
};
pub use model::*;
pub use processor::{
    apply_recipe_and_histogram, apply_recipe_to_rgb, apply_recipe_to_rgba_and_histogram,
    compute_histogram, transform_rgb_float, RenderContext,
};
pub use raw_preview::{
    extract_raw_preview_bytes, extract_raw_preview_from_file, is_raw_extension,
    read_exif_orientation_from_jpeg, RawPreviewResult,
};
pub use storage::{
    app_data_dir, atomic_write_bytes, atomic_write_str, export_preset_files,
    install_xmp_to_dir, install_xmp_to_lightroom, lightroom_settings_root, load_app_state_summary,
    load_app_state_summary_in, load_history, load_history_in, load_recipe_json, load_settings,
    load_settings_in, push_history_entry, push_history_entry_in, sanitize_filename,
    save_recipe_json, save_settings, save_settings_in, utc_now_iso8601, MAX_HISTORY_ITEMS,
};
pub use xmp::{escape_xml, render_xmp};
