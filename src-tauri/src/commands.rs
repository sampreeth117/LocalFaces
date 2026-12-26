use crate::db::{
    AppSettings, Database, FolderDetail, FolderSummary, LibraryStats, PersonDetail, PersonSummary,
    PhotoDetail, PhotoSummary, RootEntry, ScanErrorEntry,
};
use crate::error::{AppError, AppResult};
use crate::image_io::dir_size_bytes;
use crate::models::{delete_pack_files, download_pack, get_pack_spec, list_pack_statuses, ModelPackStatus};
use crate::scanner::{
    list_fixed_drives, run_full_recluster, start_scan_job, ScanCoordinator, ScanProgress, SystemDrive,
};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub scanner: Arc<ScanCoordinator>,
    pub data_dir: PathBuf,
    pub models_dir: PathBuf,
    pub thumbs_dir: PathBuf,
    pub avatars_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub data_dir: String,
    pub thumbnails_bytes: u64,
    pub avatars_bytes: u64,
    pub models_bytes: u64,
    pub db_bytes: u64,
}

#[tauri::command]
pub fn get_system_drives() -> Vec<SystemDrive> {
    list_fixed_drives()
}

#[tauri::command]
pub fn get_roots(state: State<'_, AppState>) -> AppResult<Vec<RootEntry>> {
    state.db.list_roots()
}

#[tauri::command]
pub fn add_root(state: State<'_, AppState>, path: String, is_drive: bool) -> AppResult<RootEntry> {
    state.db.add_root(&path, is_drive)
}

#[tauri::command]
pub fn remove_root(app: AppHandle, state: State<'_, AppState>, root_id: i64) -> AppResult<()> {
    state.db.remove_root(root_id)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn start_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    root_ids: Option<Vec<i64>>,
) -> AppResult<()> {
    start_scan_job(
        app,
        state.db.clone(),
        state.scanner.clone(),
        state.models_dir.clone(),
        state.thumbs_dir.clone(),
        state.avatars_dir.clone(),
        root_ids,
    )
}

#[tauri::command]
pub fn start_scan_all_drives(
    app: AppHandle,
    state: State<'_, AppState>,
    drive_paths: Vec<String>,
) -> AppResult<()> {
    if drive_paths.is_empty() {
        return Err(AppError::Invalid("Select at least one drive to scan.".into()));
    }
    let mut ids = Vec::new();
    for p in drive_paths {
        let entry = state.db.add_root(&p, true)?;
        ids.push(entry.id);
    }
    start_scan_job(
        app,
        state.db.clone(),
        state.scanner.clone(),
        state.models_dir.clone(),
        state.thumbs_dir.clone(),
        state.avatars_dir.clone(),
        Some(ids),
    )
}

#[tauri::command]
pub fn pause_scan(state: State<'_, AppState>) {
    state.scanner.pause();
}

#[tauri::command]
pub fn resume_scan(state: State<'_, AppState>) {
    state.scanner.resume();
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) {
    state.scanner.cancel();
}

#[tauri::command]
pub fn get_scan_status(state: State<'_, AppState>) -> ScanProgress {
    state.scanner.snapshot()
}

#[tauri::command]
pub fn get_library_stats(state: State<'_, AppState>) -> AppResult<LibraryStats> {
    let settings = state.db.get_settings()?;
    state.db.get_library_stats(&settings.active_model_pack)
}

#[tauri::command]
pub fn list_people(state: State<'_, AppState>) -> AppResult<Vec<PersonSummary>> {
    let settings = state.db.get_settings()?;
    state.db.list_people(&settings.active_model_pack)
}

#[tauri::command]
pub fn get_person_detail(state: State<'_, AppState>, person_id: i64) -> AppResult<PersonDetail> {
    let settings = state.db.get_settings()?;
    state.db.get_person_detail(person_id, &settings.active_model_pack)
}

#[tauri::command]
pub fn rename_person(app: AppHandle, state: State<'_, AppState>, person_id: i64, name: String) -> AppResult<()> {
    state.db.rename_person(person_id, &name)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn merge_people(
    app: AppHandle,
    state: State<'_, AppState>,
    target_id: i64,
    source_ids: Vec<i64>,
) -> AppResult<()> {
    state.db.merge_people(target_id, &source_ids)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn detach_face(app: AppHandle, state: State<'_, AppState>, face_id: i64) -> AppResult<()> {
    state.db.detach_face(face_id)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn assign_face_to_person(
    app: AppHandle,
    state: State<'_, AppState>,
    face_id: i64,
    person_id: i64,
) -> AppResult<()> {
    state.db.assign_face_to_person(face_id, person_id)?;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn recluster_faces(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    let settings = state.db.get_settings()?;
    let db = state.db.clone();
    let pack_id = settings.active_model_pack.clone();
    let thresh = settings.cluster_threshold;
    tokio::task::spawn_blocking(move || run_full_recluster(&db, &pack_id, thresh))
        .await
        .map_err(|e| AppError::Invalid(e.to_string()))??;
    let _ = app.emit("library-updated", ());
    Ok(())
}

#[tauri::command]
pub fn list_folders(state: State<'_, AppState>) -> AppResult<Vec<FolderSummary>> {
    let settings = state.db.get_settings()?;
    state.db.list_folders(&settings.active_model_pack)
}

#[tauri::command]
pub fn get_folder_detail(state: State<'_, AppState>, folder_id: i64) -> AppResult<FolderDetail> {
    let settings = state.db.get_settings()?;
    state.db.get_folder_detail(folder_id, &settings.active_model_pack)
}

#[tauri::command]
pub fn list_photos(
    state: State<'_, AppState>,
    search: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> AppResult<Vec<PhotoSummary>> {
    let settings = state.db.get_settings()?;
    state.db.list_photos(
        &settings.active_model_pack,
        search.as_deref(),
        limit.unwrap_or(20000).clamp(1, 50000),
        offset.unwrap_or(0).max(0),
    )
}

#[tauri::command]
pub fn get_photo_detail(state: State<'_, AppState>, photo_id: i64) -> AppResult<PhotoDetail> {
    let settings = state.db.get_settings()?;
    state.db.get_photo_detail(photo_id, &settings.active_model_pack)
}

#[tauri::command]
pub fn list_scan_errors(state: State<'_, AppState>) -> AppResult<Vec<ScanErrorEntry>> {
    state.db.list_scan_errors(500)
}

#[tauri::command]
pub fn get_model_packs(state: State<'_, AppState>) -> AppResult<Vec<ModelPackStatus>> {
    let settings = state.db.get_settings()?;
    Ok(list_pack_statuses(&state.models_dir, &settings.active_model_pack))
}

#[tauri::command]
pub async fn download_model_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_id: String,
) -> AppResult<()> {
    download_pack(&app, &state.models_dir, &pack_id).await
}

#[tauri::command]
pub fn delete_model_pack(state: State<'_, AppState>, pack_id: String) -> AppResult<()> {
    delete_pack_files(&state.models_dir, &pack_id)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    state.db.get_settings()
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> AppResult<AppSettings> {
    let prev = state.db.get_settings()?;
    if get_pack_spec(&settings.active_model_pack).is_none() {
        return Err(AppError::Invalid("Unknown model pack".into()));
    }
    if settings.active_model_pack != prev.active_model_pack {
        if let Some(spec) = get_pack_spec(&settings.active_model_pack) {
            settings.cluster_threshold = spec.default_threshold;
        }
    }
    state.db.save_settings(&settings)?;
    let _ = app.emit("library-updated", ());
    Ok(settings)
}

#[tauri::command]
pub fn get_cache_stats(state: State<'_, AppState>) -> CacheStats {
    let db_path = state.data_dir.join("localfaces.db");
    CacheStats {
        data_dir: state.data_dir.to_string_lossy().to_string(),
        thumbnails_bytes: dir_size_bytes(&state.thumbs_dir),
        avatars_bytes: dir_size_bytes(&state.avatars_dir),
        models_bytes: dir_size_bytes(&state.models_dir),
        db_bytes: std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0),
    }
}

#[tauri::command]
pub fn clear_thumbnail_cache(state: State<'_, AppState>) -> AppResult<()> {
    if state.thumbs_dir.exists() {
        std::fs::remove_dir_all(&state.thumbs_dir)?;
    }
    std::fs::create_dir_all(&state.thumbs_dir)?;
    state.db.clear_thumb_paths()?;
    Ok(())
}

#[tauri::command]
pub fn open_in_explorer(path: String) -> AppResult<()> {
    #[cfg(windows)]
    {
        let p = std::path::Path::new(&path);
        if p.is_file() {
            std::process::Command::new("explorer")
                .arg(format!("/select,{path}"))
                .spawn()?;
        } else {
            std::process::Command::new("explorer").arg(&path).spawn()?;
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(AppError::Invalid("Not supported on this platform".into()))
    }
}

#[tauri::command]
pub fn open_in_default_app(path: String) -> AppResult<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &path])
            .spawn()?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(AppError::Invalid("Not supported on this platform".into()))
    }
}

#[tauri::command]
pub fn open_app_data_dir(state: State<'_, AppState>) -> AppResult<()> {
    std::fs::create_dir_all(&state.data_dir)?;
    open_in_explorer(state.data_dir.to_string_lossy().to_string())
}
