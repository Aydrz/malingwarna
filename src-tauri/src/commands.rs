use std::path::Path;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use malingwarna_core::{
    analyze_pixels, apply_recipe_and_histogram, apply_recipe_to_rgb,
    apply_recipe_to_rgba_and_histogram, compute_histogram, encode_fast_jpeg, export_preset_files,
    generate_xmp_uuid, install_xmp_to_lightroom, load_app_state_summary, load_image_from_bytes,
    load_image_from_path, load_recipe_json as core_load_recipe_json, load_settings,
    pack_preview_frame_rgba, push_history_entry, save_recipe_json as core_save_recipe_json,
    save_settings as core_save_settings, suggest_base_recipe, suggest_matched_recipe,
    utc_now_iso8601, AnalyzeOptions, AppSettings, AppStateSummary, ComparisonPanel, ExportRequest,
    ExportResult, HistogramData, HistoryEntry, InstallResult, LoadedImageMeta, PresetRecipe,
    DEFAULT_ANALYSIS_MAX_DIM, DEFAULT_PREVIEW_MAX_DIM,
};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::State;

use crate::state::{AppState, CachedHistogram, CachedImage};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PREVIEW_JPEG_QUALITY: u8 = 90;
const THUMB_JPEG_QUALITY: u8 = 82;

const IMAGE_ALL_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "tif", "tiff", "arw", "cr2", "cr3", "nef", "dng", "raf", "orf",
    "rw2", "pef", "srw",
];

const IMAGE_STD_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "tif", "tiff"];

const IMAGE_RAW_EXTS: &[&str] = &[
    "arw", "cr2", "cr3", "nef", "dng", "raf", "orf", "rw2", "pef", "srw",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageLoadResponse {
    pub meta: LoadedImageMeta,
    pub recipe: PresetRecipe,
    pub histogram: HistogramData,
    pub mode: String,
}

fn mime_to_ext(mime: &str) -> Option<&'static str> {
    let lower = mime.trim().to_ascii_lowercase();
    match lower.as_str() {
        "image/png" | "png" => Some("png"),
        "image/jpeg" | "image/jpg" | "jpg" | "jpeg" => Some("jpg"),
        "image/webp" | "webp" => Some("webp"),
        "image/tiff" | "tif" | "tiff" => Some("tiff"),
        "image/x-sony-arw" | "arw" => Some("arw"),
        "image/x-canon-cr2" | "cr2" => Some("cr2"),
        "image/x-canon-cr3" | "cr3" => Some("cr3"),
        "image/x-nikon-nef" | "nef" => Some("nef"),
        "image/x-adobe-dng" | "dng" => Some("dng"),
        "image/x-fuji-raf" | "raf" => Some("raf"),
        _ => None,
    }
}

fn percent_decode_header(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| raw.to_string())
}

pub fn extract_bytes_from_body(body: &InvokeBody) -> Result<Vec<u8>, String> {
    match body {
        InvokeBody::Raw(data) => Ok(data.clone()),
        InvokeBody::Json(serde_json::Value::Array(arr)) => {
            let mut out = Vec::with_capacity(arr.len());
            for val in arr {
                let Some(n) = val.as_u64().filter(|&v| v <= u8::MAX as u64) else {
                    return Err("Payload array byte tidak valid.".to_string());
                };
                out.push(n as u8);
            }
            Ok(out)
        }
        InvokeBody::Json(_) => {
            Err("Payload unggahan biner harus berupa raw ArrayBuffer/Uint8Array.".to_string())
        }
    }
}

fn extract_raw_upload(
    request: &Request<'_>,
) -> Result<(Vec<u8>, String, Option<String>, Option<AnalyzeOptions>), String> {
    let bytes = extract_bytes_from_body(request.body())?;
    let headers = request.headers();
    let mime = headers
        .get("x-mw-mime")
        .or_else(|| headers.get("x-mime"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/png")
        .to_string();
    let file_name = headers
        .get("x-mw-filename")
        .or_else(|| headers.get("x-file-name"))
        .and_then(|v| v.to_str().ok())
        .map(percent_decode_header)
        .filter(|s| !s.trim().is_empty());
    let options = headers
        .get("x-mw-options")
        .or_else(|| headers.get("x-options"))
        .and_then(|v| v.to_str().ok())
        .map(percent_decode_header)
        .and_then(|s| serde_json::from_str::<AnalyzeOptions>(&s).ok());
    Ok((bytes, mime, file_name, options))
}

fn build_cached_image(bundle: malingwarna_core::LoadedImageBundle) -> Result<CachedImage, String> {
    let stats = analyze_pixels(
        &bundle.analysis.rgb,
        bundle.analysis.width,
        bundle.analysis.height,
    )
    .map_err(|e| e.to_string())?;
    let original_jpeg = encode_fast_jpeg(
        &bundle.preview.rgb,
        bundle.preview.width,
        bundle.preview.height,
        PREVIEW_JPEG_QUALITY,
    )
    .map_err(|e| e.to_string())?;
    let thumb_jpeg = encode_fast_jpeg(
        &bundle.thumb.rgb,
        bundle.thumb.width,
        bundle.thumb.height,
        THUMB_JPEG_QUALITY,
    )
    .map_err(|e| e.to_string())?;
    Ok(CachedImage {
        bundle,
        stats,
        original_jpeg,
        thumb_jpeg,
    })
}

fn decode_path_to_cached(path: &Path) -> Result<CachedImage, String> {
    let bundle = load_image_from_path(path, DEFAULT_PREVIEW_MAX_DIM, DEFAULT_ANALYSIS_MAX_DIM)
        .map_err(|e| e.to_string())?;
    build_cached_image(bundle)
}

fn decode_bytes_to_cached(
    bytes: &[u8],
    mime: &str,
    file_name: Option<String>,
) -> Result<CachedImage, String> {
    let ext_hint = mime_to_ext(mime);
    let resolved_name = file_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("clipboard.{}", ext_hint.unwrap_or("png")));
    let bundle = load_image_from_bytes(
        bytes,
        &resolved_name,
        None,
        ext_hint,
        DEFAULT_PREVIEW_MAX_DIM,
        DEFAULT_ANALYSIS_MAX_DIM,
    )
    .map_err(|e| e.to_string())?;
    build_cached_image(bundle)
}

fn compute_recipe_and_active_histogram(
    reference: Option<&CachedImage>,
    target: Option<&CachedImage>,
    options: &AnalyzeOptions,
) -> Result<(PresetRecipe, HistogramData, String), String> {
    match (reference, target) {
        (Some(ref_img), Some(tgt_img)) => {
            let recipe = suggest_matched_recipe(&ref_img.stats, &tgt_img.stats, options);
            let (_, histogram) = apply_recipe_and_histogram(
                &tgt_img.bundle.fast_preview.rgb,
                tgt_img.bundle.fast_preview.width,
                tgt_img.bundle.fast_preview.height,
                &recipe,
            )
            .map_err(|e| e.to_string())?;
            Ok((recipe, histogram, "matched".to_string()))
        }
        (Some(ref_img), None) => {
            let recipe = suggest_base_recipe(&ref_img.stats, options);
            let (_, histogram) = apply_recipe_and_histogram(
                &ref_img.bundle.fast_preview.rgb,
                ref_img.bundle.fast_preview.width,
                ref_img.bundle.fast_preview.height,
                &recipe,
            )
            .map_err(|e| e.to_string())?;
            Ok((recipe, histogram, "single".to_string()))
        }
        (None, Some(tgt_img)) => {
            let mut recipe = PresetRecipe::identity();
            recipe.name = options.name.clone();
            recipe.group = options.group.clone();
            recipe.skin_guard = options.skin_guard;
            recipe.raw_safe_wb = options.raw_safe_wb;
            recipe.lock_exposure = options.lock_exposure;
            let histogram = compute_histogram(&tgt_img.bundle.fast_preview.rgb);
            Ok((recipe, histogram, "single".to_string()))
        }
        (None, None) => Ok((
            PresetRecipe::identity(),
            HistogramData::empty(),
            "single".to_string(),
        )),
    }
}

fn cache_histogram(state: &AppState, gen: u64, recipe: PresetRecipe, histogram: HistogramData) {
    if state.current_source_gen() == gen {
        let mut guard = state
            .last_histogram
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = Some(CachedHistogram {
            source_gen: gen,
            recipe,
            histogram,
        });
    }
}

fn record_history_entry(
    state: &AppState,
    recipe: &PresetRecipe,
    exported_xmp_path: Option<String>,
    exported_cube_path: Option<String>,
) {
    let ref_img = state.get_reference();
    let tgt_img = state.get_target();
    let mode = if ref_img.is_some() && tgt_img.is_some() {
        "matched"
    } else {
        "single"
    };
    let entry = HistoryEntry {
        id: generate_xmp_uuid(),
        saved_at: utc_now_iso8601(),
        preset_name: recipe.name.clone(),
        group: recipe.group.clone(),
        mode: mode.to_string(),
        reference_name: ref_img.map(|img| img.bundle.meta.file_name.clone()),
        target_name: tgt_img.map(|img| img.bundle.meta.file_name.clone()),
        exported_xmp_path,
        exported_cube_path,
        recipe: recipe.clone(),
    };
    let _guard = state.storage_lock.lock().unwrap_or_else(|e| e.into_inner());
    let _ = push_history_entry(entry);
}

#[tauri::command]
pub async fn load_reference_image(
    path: String,
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    let opts = state.resolve_options(options);
    let existing_target = state.get_target();

    let (cached_ref, recipe, histogram, mode) = tauri::async_runtime::spawn_blocking(move || {
        let cached = Arc::new(decode_path_to_cached(Path::new(&path))?);
        let (recipe, histogram, mode) = compute_recipe_and_active_histogram(
            Some(cached.as_ref()),
            existing_target.as_deref(),
            &opts,
        )?;
        Ok::<_, String>((cached, recipe, histogram, mode))
    })
    .await
    .map_err(|e| format!("Gagal memproses foto referensi: {e}"))??;

    let meta = cached_ref.bundle.meta.clone();
    {
        let mut guard = state.reference.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(cached_ref);
    }
    let gen = state.bump_source_gen();
    cache_histogram(&state, gen, recipe.clone(), histogram.clone());

    Ok(ImageLoadResponse {
        meta,
        recipe,
        histogram,
        mode,
    })
}

async fn load_reference_bytes_inner(
    bytes: Vec<u8>,
    mime: String,
    file_name: Option<String>,
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    let opts = state.resolve_options(options);
    let existing_target = state.get_target();

    let (cached_ref, recipe, histogram, mode) = tauri::async_runtime::spawn_blocking(move || {
        let cached = Arc::new(decode_bytes_to_cached(&bytes, &mime, file_name)?);
        let (recipe, histogram, mode) = compute_recipe_and_active_histogram(
            Some(cached.as_ref()),
            existing_target.as_deref(),
            &opts,
        )?;
        Ok::<_, String>((cached, recipe, histogram, mode))
    })
    .await
    .map_err(|e| format!("Gagal memproses gambar clipboard: {e}"))??;

    let meta = cached_ref.bundle.meta.clone();
    {
        let mut guard = state.reference.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(cached_ref);
    }
    let gen = state.bump_source_gen();
    cache_histogram(&state, gen, recipe.clone(), histogram.clone());

    Ok(ImageLoadResponse {
        meta,
        recipe,
        histogram,
        mode,
    })
}

#[tauri::command]
pub async fn load_reference_bytes(
    bytes: Vec<u8>,
    mime: String,
    file_name: Option<String>,
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    load_reference_bytes_inner(bytes, mime, file_name, options, state).await
}

#[tauri::command]
pub async fn load_reference_raw_bytes(
    request: Request<'_>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    let (bytes, mime, file_name, options) = extract_raw_upload(&request)?;
    load_reference_bytes_inner(bytes, mime, file_name, options, state).await
}

#[tauri::command]
pub async fn load_target_image(
    path: String,
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    let opts = state.resolve_options(options);
    let existing_ref = state.get_reference();

    let (cached_target, recipe, histogram, mode) =
        tauri::async_runtime::spawn_blocking(move || {
            let cached = Arc::new(decode_path_to_cached(Path::new(&path))?);
            let (recipe, histogram, mode) = compute_recipe_and_active_histogram(
                existing_ref.as_deref(),
                Some(cached.as_ref()),
                &opts,
            )?;
            Ok::<_, String>((cached, recipe, histogram, mode))
        })
        .await
        .map_err(|e| format!("Gagal memproses foto target: {e}"))??;

    let meta = cached_target.bundle.meta.clone();
    {
        let mut guard = state.target.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(cached_target);
    }
    let gen = state.bump_source_gen();
    cache_histogram(&state, gen, recipe.clone(), histogram.clone());

    Ok(ImageLoadResponse {
        meta,
        recipe,
        histogram,
        mode,
    })
}

async fn load_target_bytes_inner(
    bytes: Vec<u8>,
    mime: String,
    file_name: Option<String>,
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    let opts = state.resolve_options(options);
    let existing_ref = state.get_reference();

    let (cached_target, recipe, histogram, mode) =
        tauri::async_runtime::spawn_blocking(move || {
            let cached = Arc::new(decode_bytes_to_cached(&bytes, &mime, file_name)?);
            let (recipe, histogram, mode) = compute_recipe_and_active_histogram(
                existing_ref.as_deref(),
                Some(cached.as_ref()),
                &opts,
            )?;
            Ok::<_, String>((cached, recipe, histogram, mode))
        })
        .await
        .map_err(|e| format!("Gagal memproses gambar target clipboard: {e}"))??;

    let meta = cached_target.bundle.meta.clone();
    {
        let mut guard = state.target.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(cached_target);
    }
    let gen = state.bump_source_gen();
    cache_histogram(&state, gen, recipe.clone(), histogram.clone());

    Ok(ImageLoadResponse {
        meta,
        recipe,
        histogram,
        mode,
    })
}

#[tauri::command]
pub async fn load_target_bytes(
    bytes: Vec<u8>,
    mime: String,
    file_name: Option<String>,
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    load_target_bytes_inner(bytes, mime, file_name, options, state).await
}

#[tauri::command]
pub async fn load_target_raw_bytes(
    request: Request<'_>,
    state: State<'_, AppState>,
) -> Result<ImageLoadResponse, String> {
    let (bytes, mime, file_name, options) = extract_raw_upload(&request)?;
    load_target_bytes_inner(bytes, mime, file_name, options, state).await
}

#[tauri::command]
pub async fn clear_target_image(
    options: Option<AnalyzeOptions>,
    state: State<'_, AppState>,
) -> Result<PresetRecipe, String> {
    let opts = state.resolve_options(options);
    {
        let mut guard = state.target.write().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
    let gen = state.bump_source_gen();
    let ref_img = state.get_reference();

    let (recipe, histogram) = tauri::async_runtime::spawn_blocking(move || {
        let (recipe, histogram, _) =
            compute_recipe_and_active_histogram(ref_img.as_deref(), None, &opts)?;
        Ok::<_, String>((recipe, histogram))
    })
    .await
    .map_err(|e| format!("Gagal kembali ke Mode 1: {e}"))??;

    cache_histogram(&state, gen, recipe.clone(), histogram);
    Ok(recipe)
}

#[tauri::command]
pub async fn reanalyze_recipe(
    options: AnalyzeOptions,
    state: State<'_, AppState>,
) -> Result<PresetRecipe, String> {
    let opts = state.resolve_options(Some(options));
    let ref_img = state
        .get_reference()
        .ok_or_else(|| "Muat foto referensi terlebih dahulu sebelum analisis ulang.".to_string())?;
    let tgt_img = state.get_target();
    let gen = state.current_source_gen();

    let (recipe, histogram) = tauri::async_runtime::spawn_blocking(move || {
        let (recipe, histogram, _) =
            compute_recipe_and_active_histogram(Some(ref_img.as_ref()), tgt_img.as_deref(), &opts)?;
        Ok::<_, String>((recipe, histogram))
    })
    .await
    .map_err(|e| format!("Gagal menganalisis ulang resep: {e}"))??;

    cache_histogram(&state, gen, recipe.clone(), histogram);
    Ok(recipe)
}

/// Returns an `MWF1` binary packet containing both the graded RGBA frame and 256-bin histogram,
/// or an empty response when a newer render ticket superseded this request before execution.
#[tauri::command]
pub async fn render_preview(
    recipe: PresetRecipe,
    quality: Option<String>,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    let active = state
        .get_active_image()
        .ok_or_else(|| "Belum ada foto yang dimuat untuk dirender.".to_string())?;
    let gen = state.current_source_gen();
    let ticket = state.next_render_ticket();
    let ticket_ref = state.render_ticket.clone();
    let use_fast = quality
        .as_deref()
        .is_some_and(|q| q.eq_ignore_ascii_case("fast"));
    let recipe_for_task = recipe.clone();

    let outcome = tauri::async_runtime::spawn_blocking(move || {
        if ticket_ref.load(Ordering::Acquire) != ticket {
            return Ok::<_, String>(None);
        }
        let img = if use_fast {
            &active.bundle.fast_preview
        } else {
            &active.bundle.preview
        };
        let (rgba, histogram) =
            apply_recipe_to_rgba_and_histogram(&img.rgb, img.width, img.height, &recipe_for_task)
                .map_err(|e| e.to_string())?;
        if ticket_ref.load(Ordering::Acquire) != ticket {
            return Ok(None);
        }
        let packet = pack_preview_frame_rgba(&rgba, img.width, img.height, &histogram);
        Ok(Some((packet, histogram)))
    })
    .await
    .map_err(|e| format!("Gagal merender pratinjau: {e}"))??;

    match outcome {
        Some((packet, histogram)) => {
            cache_histogram(&state, gen, recipe, histogram);
            Ok(Response::new(packet))
        }
        None => Ok(Response::new(Vec::new())),
    }
}

#[tauri::command]
pub fn get_original_preview(state: State<'_, AppState>) -> Result<Response, String> {
    let active = state
        .get_active_image()
        .ok_or_else(|| "Belum ada foto aktif yang dimuat.".to_string())?;
    Ok(Response::new(active.original_jpeg.clone()))
}

#[tauri::command]
pub fn get_reference_preview(state: State<'_, AppState>) -> Result<Response, String> {
    let ref_img = state
        .get_reference()
        .ok_or_else(|| "Foto referensi belum dimuat.".to_string())?;
    Ok(Response::new(ref_img.original_jpeg.clone()))
}

#[tauri::command]
pub fn get_target_preview(state: State<'_, AppState>) -> Result<Response, String> {
    let tgt_img = state
        .get_target()
        .ok_or_else(|| "Foto target belum dimuat.".to_string())?;
    Ok(Response::new(tgt_img.original_jpeg.clone()))
}

#[tauri::command]
pub fn get_reference_thumb(state: State<'_, AppState>) -> Result<Response, String> {
    let ref_img = state
        .get_reference()
        .ok_or_else(|| "Foto referensi belum dimuat.".to_string())?;
    Ok(Response::new(ref_img.thumb_jpeg.clone()))
}

#[tauri::command]
pub fn get_target_thumb(state: State<'_, AppState>) -> Result<Response, String> {
    let tgt_img = state
        .get_target()
        .ok_or_else(|| "Foto target belum dimuat.".to_string())?;
    Ok(Response::new(tgt_img.thumb_jpeg.clone()))
}

#[tauri::command]
pub async fn get_preview_histogram(
    recipe: PresetRecipe,
    state: State<'_, AppState>,
) -> Result<HistogramData, String> {
    let gen = state.current_source_gen();
    {
        let guard = state
            .last_histogram
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(cached) = guard.as_ref() {
            if cached.source_gen == gen && cached.recipe == recipe {
                return Ok(cached.histogram.clone());
            }
        }
    }

    let active = match state.get_active_image() {
        Some(img) => img,
        None => return Ok(HistogramData::empty()),
    };
    let recipe_for_task = recipe.clone();

    let histogram = tauri::async_runtime::spawn_blocking(move || {
        let (_, hist) = apply_recipe_and_histogram(
            &active.bundle.fast_preview.rgb,
            active.bundle.fast_preview.width,
            active.bundle.fast_preview.height,
            &recipe_for_task,
        )
        .map_err(|e| e.to_string())?;
        Ok::<_, String>(hist)
    })
    .await
    .map_err(|e| format!("Gagal menghitung histogram: {e}"))??;

    cache_histogram(&state, gen, recipe, histogram.clone());
    Ok(histogram)
}

#[tauri::command]
pub async fn export_preset(
    recipe: PresetRecipe,
    req: ExportRequest,
    state: State<'_, AppState>,
) -> Result<ExportResult, String> {
    let ref_img = state.get_reference();
    let tgt_img = state.get_target();
    let recipe_for_task = recipe.clone();
    let req_for_task = req.clone();

    let result = tauri::async_runtime::spawn_blocking(move || {
        if req_for_task.export_preview_strip {
            match (ref_img.as_deref(), tgt_img.as_deref()) {
                (Some(ref_c), Some(tgt_c)) => {
                    let graded = apply_recipe_to_rgb(
                        &tgt_c.bundle.preview.rgb,
                        tgt_c.bundle.preview.width,
                        tgt_c.bundle.preview.height,
                        &recipe_for_task,
                        true,
                    )
                    .map_err(|e| e.to_string())?;
                    let panels = [
                        ComparisonPanel {
                            label: "REFERENCE",
                            width: ref_c.bundle.preview.width,
                            height: ref_c.bundle.preview.height,
                            rgb: &ref_c.bundle.preview.rgb,
                        },
                        ComparisonPanel {
                            label: "BEFORE",
                            width: tgt_c.bundle.preview.width,
                            height: tgt_c.bundle.preview.height,
                            rgb: &tgt_c.bundle.preview.rgb,
                        },
                        ComparisonPanel {
                            label: "AFTER",
                            width: tgt_c.bundle.preview.width,
                            height: tgt_c.bundle.preview.height,
                            rgb: &graded,
                        },
                    ];
                    export_preset_files(&recipe_for_task, &req_for_task, Some(&panels))
                        .map_err(|e| e.to_string())
                }
                (Some(ref_c), None) => {
                    let graded = apply_recipe_to_rgb(
                        &ref_c.bundle.preview.rgb,
                        ref_c.bundle.preview.width,
                        ref_c.bundle.preview.height,
                        &recipe_for_task,
                        true,
                    )
                    .map_err(|e| e.to_string())?;
                    let panels = [
                        ComparisonPanel {
                            label: "BEFORE",
                            width: ref_c.bundle.preview.width,
                            height: ref_c.bundle.preview.height,
                            rgb: &ref_c.bundle.preview.rgb,
                        },
                        ComparisonPanel {
                            label: "AFTER",
                            width: ref_c.bundle.preview.width,
                            height: ref_c.bundle.preview.height,
                            rgb: &graded,
                        },
                    ];
                    export_preset_files(&recipe_for_task, &req_for_task, Some(&panels))
                        .map_err(|e| e.to_string())
                }
                (None, Some(tgt_c)) => {
                    let graded = apply_recipe_to_rgb(
                        &tgt_c.bundle.preview.rgb,
                        tgt_c.bundle.preview.width,
                        tgt_c.bundle.preview.height,
                        &recipe_for_task,
                        true,
                    )
                    .map_err(|e| e.to_string())?;
                    let panels = [
                        ComparisonPanel {
                            label: "BEFORE",
                            width: tgt_c.bundle.preview.width,
                            height: tgt_c.bundle.preview.height,
                            rgb: &tgt_c.bundle.preview.rgb,
                        },
                        ComparisonPanel {
                            label: "AFTER",
                            width: tgt_c.bundle.preview.width,
                            height: tgt_c.bundle.preview.height,
                            rgb: &graded,
                        },
                    ];
                    export_preset_files(&recipe_for_task, &req_for_task, Some(&panels))
                        .map_err(|e| e.to_string())
                }
                (None, None) => Err(
                    "Muat minimal satu foto sebelum mengekspor strip perbandingan PNG.".to_string(),
                ),
            }
        } else {
            export_preset_files(&recipe_for_task, &req_for_task, None).map_err(|e| e.to_string())
        }
    })
    .await
    .map_err(|e| format!("Gagal mengekspor preset: {e}"))??;

    let resolved_dir = if !req.output_dir.trim().is_empty() {
        Some(req.output_dir.trim().to_string())
    } else {
        result
            .xmp_path
            .as_deref()
            .or(result.cube_path.as_deref())
            .or(result.preview_strip_path.as_deref())
            .and_then(|p| Path::new(p).parent())
            .map(|p| p.display().to_string())
    };
    if let Some(dir) = resolved_dir {
        let _guard = state.storage_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(mut settings) = load_settings() {
            settings.last_export_dir = Some(dir);
            let _ = core_save_settings(&settings);
        }
    }

    record_history_entry(
        &state,
        &recipe,
        result.xmp_path.clone(),
        result.cube_path.clone(),
    );

    Ok(result)
}

#[tauri::command]
pub async fn install_to_lightroom(
    recipe: PresetRecipe,
    state: State<'_, AppState>,
) -> Result<InstallResult, String> {
    let recipe_for_task = recipe.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        install_xmp_to_lightroom(&recipe_for_task).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Gagal memasang preset ke Lightroom: {e}"))??;

    record_history_entry(&state, &recipe, Some(result.installed_path.clone()), None);
    Ok(result)
}

#[tauri::command]
pub async fn save_recipe_json(path: String, recipe: PresetRecipe) -> Result<String, String> {
    let target = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        core_save_recipe_json(Path::new(&target), &recipe).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Gagal menyimpan resep JSON: {e}"))??;
    Ok(path)
}

#[tauri::command]
pub async fn load_recipe_json(path: String) -> Result<PresetRecipe, String> {
    tauri::async_runtime::spawn_blocking(move || {
        core_load_recipe_json(Path::new(&path)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Gagal memuat resep JSON: {e}"))?
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>) -> Result<AppStateSummary, String> {
    let _guard = state.storage_lock.lock().unwrap_or_else(|e| e.into_inner());
    load_app_state_summary().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppStateSummary, String> {
    {
        let mut opts = state
            .analyze_options
            .write()
            .unwrap_or_else(|e| e.into_inner());
        opts.group = settings.default_group.clone();
        opts.skin_guard = settings.default_skin_guard;
        opts.raw_safe_wb = settings.default_raw_safe_wb;
        opts.lock_exposure = settings.default_lock_exposure;
    }
    let _guard = state.storage_lock.lock().unwrap_or_else(|e| e.into_inner());
    core_save_settings(&settings).map_err(|e| e.to_string())?;
    load_app_state_summary().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pick_image_file(title: Option<String>) -> Result<Option<String>, String> {
    let dialog_title = title.unwrap_or_else(|| "Pilih Foto".to_string());
    tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_title(&dialog_title)
            .add_filter("Semua Foto & RAW", IMAGE_ALL_EXTS)
            .add_filter("Foto Standar (JPG, PNG, WEBP, TIFF)", IMAGE_STD_EXTS)
            .add_filter("Kamera RAW (ARW, CR2, CR3, NEF, DNG, RAF)", IMAGE_RAW_EXTS)
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Gagal membuka dialog pilih foto: {e}"))
}

#[tauri::command]
pub async fn pick_recipe_file(title: Option<String>) -> Result<Option<String>, String> {
    let dialog_title = title.unwrap_or_else(|| "Buka Resep MalingWarna (.json)".to_string());
    tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_title(&dialog_title)
            .add_filter("Resep JSON", &["json"])
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Gagal membuka dialog resep: {e}"))
}

#[tauri::command]
pub async fn pick_save_path(
    default_name: Option<String>,
    extension: Option<String>,
    title: Option<String>,
    initial_dir: Option<String>,
) -> Result<Option<String>, String> {
    let dialog_title = title.unwrap_or_else(|| "Simpan Berkas".to_string());
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new().set_title(&dialog_title);
        if let Some(dir) = initial_dir.filter(|s| !s.trim().is_empty()) {
            let p = Path::new(&dir);
            if p.is_dir() {
                dialog = dialog.set_directory(p);
            }
        }
        if let Some(name) = default_name.filter(|s| !s.trim().is_empty()) {
            dialog = dialog.set_file_name(&name);
        }
        if let Some(ext) = extension.as_deref().map(|s| s.trim().trim_start_matches('.')) {
            match ext.to_ascii_lowercase().as_str() {
                "xmp" => {
                    dialog = dialog.add_filter("Adobe Lightroom Preset (*.xmp)", &["xmp"]);
                }
                "cube" => {
                    dialog = dialog.add_filter("3D LUT Cube (*.cube)", &["cube"]);
                }
                "png" => {
                    dialog = dialog.add_filter("PNG Image (*.png)", &["png"]);
                }
                "json" => {
                    dialog = dialog.add_filter("Resep MalingWarna (*.json)", &["json"]);
                }
                other if !other.is_empty() => {
                    dialog = dialog.add_filter("File", &[other]);
                }
                _ => {}
            }
        }
        dialog.save_file().map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Gagal membuka dialog simpan: {e}"))
}

#[tauri::command]
pub async fn pick_folder(
    title: Option<String>,
    initial_dir: Option<String>,
) -> Result<Option<String>, String> {
    let dialog_title = title.unwrap_or_else(|| "Pilih Folder Ekspor".to_string());
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = rfd::FileDialog::new().set_title(&dialog_title);
        if let Some(dir) = initial_dir.filter(|s| !s.trim().is_empty()) {
            let p = Path::new(&dir);
            if p.is_dir() {
                dialog = dialog.set_directory(p);
            }
        }
        dialog
            .pick_folder()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Gagal membuka dialog folder: {e}"))
}

#[tauri::command]
pub fn open_folder_in_explorer(path: String) -> Result<(), String> {
    let target = Path::new(&path);
    if !target.exists() {
        return Err(format!("Lokasi tidak ditemukan: {path}"));
    }
    let mut cmd = Command::new("explorer.exe");
    if target.is_file() {
        cmd.arg(format!("/select,{}", target.display()));
    } else {
        cmd.arg(target);
    }
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
        .map_err(|e| format!("Gagal membuka Windows Explorer: {e}"))?;
    Ok(())
}
