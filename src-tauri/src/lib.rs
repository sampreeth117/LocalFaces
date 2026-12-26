mod cluster;
mod commands;
mod db;
mod error;
mod image_io;
mod models;
mod scanner;
mod vision;

use commands::AppState;
use db::{app_paths, Database};
use image_io::{load_display_image, read_image_bytes_for_lightbox, save_thumbnail};
use scanner::ScanCoordinator;
use std::path::Path;
use std::sync::Arc;
use tauri::http::{header::CONTENT_TYPE, Response, StatusCode};
use tauri::Manager;

fn empty_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn handle_media_request(
    db: &Database,
    thumbs_dir: &Path,
    uri: &str,
) -> Response<Vec<u8>> {
    let parsed = match url::Url::parse(uri) {
        Ok(u) => u,
        Err(_) => return empty_response(StatusCode::BAD_REQUEST),
    };

    // Accepts both localfaces://thumb/123 and http://localfaces.localhost/thumb/123
    let (kind, id_str) = match parsed.host_str() {
        Some(host) if host == "thumb" || host == "avatar" || host == "photo" => {
            (host.to_string(), parsed.path().trim_start_matches('/').to_string())
        }
        _ => {
            let mut segs = parsed.path().trim_start_matches('/').splitn(2, '/');
            let k = segs.next().unwrap_or("").to_string();
            let id = segs.next().unwrap_or("").to_string();
            (k, id)
        }
    };

    let Ok(id) = id_str.parse::<i64>() else {
        return empty_response(StatusCode::BAD_REQUEST);
    };

    match kind.as_str() {
        "thumb" => {
            let Ok(Some((file_path, thumb_path, _ext))) = db.get_photo_paths_for_protocol(id) else {
                return empty_response(StatusCode::NOT_FOUND);
            };
            if let Some(tp) = thumb_path {
                if let Ok(bytes) = std::fs::read(&tp) {
                    return Response::builder()
                        .status(StatusCode::OK)
                        .header(CONTENT_TYPE, "image/jpeg")
                        .header("Cache-Control", "max-age=86400")
                        .body(bytes)
                        .unwrap();
                }
            }
            // Lazy rebuild if user cleared thumbnail cache
            let key = blake3::hash(file_path.as_bytes()).to_hex().to_string();
            if let Ok((img, _)) = load_display_image(Path::new(&file_path)) {
                if let Ok(out) = save_thumbnail(&img, thumbs_dir, &key) {
                    let _ = db.set_photo_thumb_path(id, &out);
                    if let Ok(bytes) = std::fs::read(&out) {
                        return Response::builder()
                            .status(StatusCode::OK)
                            .header(CONTENT_TYPE, "image/jpeg")
                            .body(bytes)
                            .unwrap();
                    }
                }
            }
            empty_response(StatusCode::NOT_FOUND)
        }
        "avatar" => {
            let Ok(Some(av_path)) = db.get_face_avatar_path(id) else {
                return empty_response(StatusCode::NOT_FOUND);
            };
            match std::fs::read(&av_path) {
                Ok(bytes) => Response::builder()
                    .status(StatusCode::OK)
                    .header(CONTENT_TYPE, "image/jpeg")
                    .header("Cache-Control", "max-age=86400")
                    .body(bytes)
                    .unwrap(),
                Err(_) => empty_response(StatusCode::NOT_FOUND),
            }
        }
        "photo" => {
            let Ok(Some((file_path, _, ext))) = db.get_photo_paths_for_protocol(id) else {
                return empty_response(StatusCode::NOT_FOUND);
            };
            match read_image_bytes_for_lightbox(Path::new(&file_path), &ext) {
                Ok((bytes, mime)) => Response::builder()
                    .status(StatusCode::OK)
                    .header(CONTENT_TYPE, mime)
                    .body(bytes)
                    .unwrap(),
                Err(_) => empty_response(StatusCode::NOT_FOUND),
            }
        }
        _ => empty_response(StatusCode::NOT_FOUND),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());

    builder = builder.register_uri_scheme_protocol("localfaces", |ctx, request| {
        let state = ctx.app_handle().state::<AppState>();
        handle_media_request(&state.db, &state.thumbs_dir, &request.uri().to_string())
    });

    builder
        .setup(|app| {
            let data_dir = app
                .path()
                .local_data_dir()
                .map(|d| d.join("LocalFaces"))
                .unwrap_or_else(|_| std::env::current_dir().unwrap().join("local-data"));
            let (db_path, models_dir, thumbs_dir, avatars_dir) = app_paths(&data_dir);
            std::fs::create_dir_all(&models_dir)?;
            std::fs::create_dir_all(&thumbs_dir)?;
            std::fs::create_dir_all(&avatars_dir)?;

            let db = Arc::new(Database::open(&db_path)?);
            let scanner = Arc::new(ScanCoordinator::default());

            app.manage(AppState {
                db,
                scanner,
                data_dir,
                models_dir,
                thumbs_dir,
                avatars_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_drives,
            commands::get_roots,
            commands::add_root,
            commands::remove_root,
            commands::start_scan,
            commands::start_scan_all_drives,
            commands::pause_scan,
            commands::resume_scan,
            commands::cancel_scan,
            commands::get_scan_status,
            commands::get_library_stats,
            commands::list_people,
            commands::get_person_detail,
            commands::rename_person,
            commands::merge_people,
            commands::detach_face,
            commands::assign_face_to_person,
            commands::recluster_faces,
            commands::list_folders,
            commands::get_folder_detail,
            commands::list_photos,
            commands::get_photo_detail,
            commands::list_scan_errors,
            commands::get_model_packs,
            commands::download_model_pack,
            commands::delete_model_pack,
            commands::get_settings,
            commands::update_settings,
            commands::get_cache_stats,
            commands::clear_thumbnail_cache,
            commands::open_in_explorer,
            commands::open_in_default_app,
            commands::open_app_data_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LocalFaces");
}
