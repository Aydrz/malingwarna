pub mod commands;
pub mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::init();

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::load_reference_image,
            commands::load_reference_bytes,
            commands::load_reference_raw_bytes,
            commands::load_target_image,
            commands::load_target_bytes,
            commands::load_target_raw_bytes,
            commands::clear_target_image,
            commands::reanalyze_recipe,
            commands::render_preview,
            commands::get_original_preview,
            commands::get_reference_preview,
            commands::get_target_preview,
            commands::get_reference_thumb,
            commands::get_target_thumb,
            commands::get_preview_histogram,
            commands::export_preset,
            commands::install_to_lightroom,
            commands::save_recipe_json,
            commands::load_recipe_json,
            commands::get_history,
            commands::save_settings,
            commands::pick_image_file,
            commands::pick_recipe_file,
            commands::pick_save_path,
            commands::pick_folder,
            commands::open_folder_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start MalingWarna desktop application");
}
