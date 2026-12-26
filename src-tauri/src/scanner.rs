use crate::cluster::cluster_faces;
use crate::db::{normalize_dir_path, Database, NewFaceRecord, NewPhotoRecord};
use crate::error::{AppError, AppResult};
use crate::image_io::{is_supported_image, load_display_image, save_face_avatar, save_thumbnail};
use crate::models::get_pack_spec;
use crate::vision::FaceEngine;
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemDrive {
    pub path: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub running: bool,
    pub paused: bool,
    pub phase: String, // "idle" | "discovering" | "indexing" | "clustering" | "completed" | "cancelled" | "error"
    pub current_file: String,
    pub discovered: usize,
    pub processed: usize,
    pub skipped_unchanged: usize,
    pub faces_found: usize,
    pub errors: usize,
    pub active_backend: String,
    pub message: String,
}

impl Default for ScanProgress {
    fn default() -> Self {
        Self {
            running: false,
            paused: false,
            phase: "idle".to_string(),
            current_file: String::new(),
            discovered: 0,
            processed: 0,
            skipped_unchanged: 0,
            faces_found: 0,
            errors: 0,
            active_backend: "cpu".to_string(),
            message: String::new(),
        }
    }
}

pub struct ScanCoordinator {
    progress: Mutex<ScanProgress>,
    cancel_flag: Arc<AtomicBool>,
    pause_flag: Arc<AtomicBool>,
    running_flag: Arc<AtomicBool>,
}

impl Default for ScanCoordinator {
    fn default() -> Self {
        Self {
            progress: Mutex::new(ScanProgress::default()),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            pause_flag: Arc::new(AtomicBool::new(false)),
            running_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl ScanCoordinator {
    pub fn snapshot(&self) -> ScanProgress {
        self.progress.lock().clone()
    }

    pub fn pause(&self) {
        self.pause_flag.store(true, Ordering::Relaxed);
        let mut p = self.progress.lock();
        if p.running {
            p.paused = true;
        }
    }

    pub fn resume(&self) {
        self.pause_flag.store(false, Ordering::Relaxed);
        let mut p = self.progress.lock();
        if p.running {
            p.paused = false;
        }
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.pause_flag.store(false, Ordering::Relaxed);
    }

    fn update_and_emit<F: FnOnce(&mut ScanProgress)>(&self, app: &AppHandle, f: F) {
        let snap = {
            let mut p = self.progress.lock();
            f(&mut p);
            p.clone()
        };
        let _ = app.emit("scan-progress", snap);
    }
}

#[cfg(windows)]
pub fn list_fixed_drives() -> Vec<SystemDrive> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOVABLE: u32 = 2;

    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for i in 0..26u8 {
        if (mask & (1 << i)) != 0 {
            let letter = (b'A' + i) as char;
            let root = format!("{letter}:\\");
            let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
            let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
            if dtype == DRIVE_FIXED || dtype == DRIVE_REMOVABLE {
                drives.push(SystemDrive {
                    path: root.clone(),
                    label: if dtype == DRIVE_FIXED {
                        format!("Local Disk ({letter}:)")
                    } else {
                        format!("Removable Drive ({letter}:)")
                    },
                });
            }
        }
    }
    drives
}

#[cfg(not(windows))]
pub fn list_fixed_drives() -> Vec<SystemDrive> {
    vec![SystemDrive {
        path: "/".to_string(),
        label: "Root".to_string(),
    }]
}

pub fn should_exclude_dir(name: &str, excluded_lower: &HashSet<String>) -> bool {
    let lower = name.to_ascii_lowercase();
    excluded_lower.contains(&lower)
}

pub fn start_scan_job(
    app: AppHandle,
    db: Arc<Database>,
    coordinator: Arc<ScanCoordinator>,
    models_dir: PathBuf,
    thumbs_dir: PathBuf,
    avatars_dir: PathBuf,
    target_root_ids: Option<Vec<i64>>,
) -> AppResult<()> {
    if coordinator
        .running_flag
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(AppError::Busy("A scan is already running".into()));
    }

    coordinator.cancel_flag.store(false, Ordering::SeqCst);
    coordinator.pause_flag.store(false, Ordering::SeqCst);
    coordinator.update_and_emit(&app, |p| {
        *p = ScanProgress {
            running: true,
            phase: "discovering".to_string(),
            message: "Preparing scan...".to_string(),
            ..Default::default()
        };
    });

    std::thread::spawn(move || {
        let res = run_scan_worker(
            &app,
            &db,
            &coordinator,
            &models_dir,
            &thumbs_dir,
            &avatars_dir,
            target_root_ids,
        );
        coordinator.running_flag.store(false, Ordering::SeqCst);
        match res {
            Ok(cancelled) => {
                coordinator.update_and_emit(&app, |p| {
                    p.running = false;
                    p.paused = false;
                    p.phase = if cancelled { "cancelled" } else { "completed" }.to_string();
                    p.current_file.clear();
                    if cancelled {
                        p.message = "Scan cancelled. Progress up to this point is saved.".to_string();
                    } else {
                        p.message = format!(
                            "Finished: {} scanned, {} unchanged, {} faces found{}",
                            p.processed,
                            p.skipped_unchanged,
                            p.faces_found,
                            if p.errors > 0 {
                                format!(", {} skipped due to errors", p.errors)
                            } else {
                                String::new()
                            }
                        );
                    }
                });
            }
            Err(err) => {
                coordinator.update_and_emit(&app, |p| {
                    p.running = false;
                    p.paused = false;
                    p.phase = "error".to_string();
                    p.current_file.clear();
                    p.message = err.to_string();
                });
            }
        }
    });

    Ok(())
}

fn wait_if_paused(coord: &ScanCoordinator) -> bool {
    while coord.pause_flag.load(Ordering::Relaxed) {
        if coord.cancel_flag.load(Ordering::Relaxed) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    coord.cancel_flag.load(Ordering::Relaxed)
}

fn run_scan_worker(
    app: &AppHandle,
    db: &Database,
    coord: &ScanCoordinator,
    models_dir: &Path,
    thumbs_dir: &Path,
    avatars_dir: &Path,
    target_root_ids: Option<Vec<i64>>,
) -> AppResult<bool> {
    let settings = db.get_settings()?;
    let pack = get_pack_spec(&settings.active_model_pack)
        .ok_or_else(|| AppError::NotFound("Configured model pack is unknown".into()))?;

    let mut engine = FaceEngine::load(models_dir, &pack, &settings.compute_backend)?;
    let backend = engine.active_backend.clone();
    coord.update_and_emit(app, |p| {
        p.active_backend = backend.clone();
        p.message = format!("Using {} ({})...", pack.name, backend.to_uppercase());
    });

    let all_roots = db.list_roots()?;
    let roots: Vec<_> = match target_root_ids {
        Some(ids) => all_roots.into_iter().filter(|r| ids.contains(&r.id)).collect(),
        None => all_roots,
    };

    if roots.is_empty() {
        return Err(AppError::Invalid("No folders added to scan yet.".into()));
    }

    let excluded_lower: HashSet<String> = settings
        .excluded_dir_names
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    // 1. Discover files across target roots
    let mut work_items: Vec<(i64, String, PathBuf, i64, i64)> = Vec::new(); // (root_id, root_path, path, size, mtime_ns)
    let mut seen_per_root: Vec<(i64, HashSet<String>)> = Vec::new();
    let mut total_skipped = 0usize;

    for root in &roots {
        if coord.cancel_flag.load(Ordering::Relaxed) {
            return Ok(true);
        }
        let existing = db.existing_photos_for_root(root.id)?;
        let mut seen = HashSet::new();

        let walker = WalkDir::new(&root.path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                if entry.file_type().is_dir() {
                    let name = entry.file_name().to_string_lossy();
                    return !should_exclude_dir(&name, &excluded_lower);
                }
                true
            });

        for entry in walker.filter_map(|e| e.ok()) {
            if coord.cancel_flag.load(Ordering::Relaxed) {
                return Ok(true);
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if !is_supported_image(path) {
                continue;
            }
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let size_bytes = meta.len() as i64;
            let mtime_ns = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as i64)
                .unwrap_or(0);

            let path_str = normalize_dir_path(&path.to_string_lossy());
            seen.insert(path_str.clone());

            if let Some(prev) = existing.get(&path_str) {
                let already_scanned_pack = db.photo_scanned_for_pack(prev.id, pack.id).unwrap_or(false);
                if prev.size_bytes == size_bytes
                    && prev.mtime_ns == mtime_ns
                    && prev.scan_status == "ok"
                    && already_scanned_pack
                {
                    total_skipped += 1;
                    continue;
                }
            }

            work_items.push((root.id, root.path.clone(), path.to_path_buf(), size_bytes, mtime_ns));
            if work_items.len() % 200 == 0 {
                let disc = work_items.len() + total_skipped;
                coord.update_and_emit(app, |p| {
                    p.discovered = disc;
                    p.skipped_unchanged = total_skipped;
                    p.message = format!("Scanning folders... {disc} images found");
                });
            }
        }
        seen_per_root.push((root.id, seen));
    }

    let total_discovered = work_items.len() + total_skipped;
    coord.update_and_emit(app, |p| {
        p.phase = "indexing".to_string();
        p.discovered = total_discovered;
        p.skipped_unchanged = total_skipped;
        p.message = if work_items.is_empty() {
            "All files are up to date.".to_string()
        } else {
            format!("Indexing {} new/changed photos...", work_items.len())
        };
    });

    // 2. Process files (read-only on originals, fault-isolated)
    let mut processed = 0usize;
    let mut faces_found = 0usize;
    let mut errors = 0usize;
    let mut since_last_cluster = 0usize;
    let mut last_emit = std::time::Instant::now();

    for (root_id, root_path, path, size_bytes, mtime_ns) in work_items {
        if wait_if_paused(coord) {
            return Ok(true);
        }

        let file_path_str = normalize_dir_path(&path.to_string_lossy());
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let folder_path = path
            .parent()
            .map(|p| normalize_dir_path(&p.to_string_lossy()))
            .unwrap_or_else(|| root_path.clone());
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let cache_key = blake3::hash(format!("{file_path_str}|{size_bytes}|{mtime_ns}").as_bytes())
            .to_hex()
            .to_string();

        match load_display_image(&path) {
            Ok((img, exif_meta)) => {
                // Reuse existing thumbnail on re-scans (e.g. after model/decoder upgrades) to save disk I/O
                let bucket = &cache_key[..2.min(cache_key.len())];
                let existing_thumb = thumbs_dir.join(bucket).join(format!("{cache_key}.jpg"));
                let thumb_path = if existing_thumb.is_file() {
                    Some(existing_thumb.to_string_lossy().to_string())
                } else {
                    save_thumbnail(&img, thumbs_dir, &cache_key)
                        .ok()
                        .map(|p| p.to_string_lossy().to_string())
                };

                match engine.detect_and_embed(&img, settings.detection_threshold) {
                    Ok(extracted) => {
                        let new_faces: Vec<NewFaceRecord> = extracted
                            .iter()
                            .map(|f| NewFaceRecord {
                                model_pack_id: pack.id.to_string(),
                                bbox_x: f.bbox_norm.0,
                                bbox_y: f.bbox_norm.1,
                                bbox_w: f.bbox_norm.2,
                                bbox_h: f.bbox_norm.3,
                                det_score: f.score,
                                embedding: f.embedding.clone(),
                                avatar_path: None,
                            })
                            .collect();

                        let rec = NewPhotoRecord {
                            root_id,
                            folder_path,
                            file_path: file_path_str,
                            file_name: file_name.clone(),
                            ext,
                            size_bytes,
                            mtime_ns,
                            content_hash: Some(cache_key),
                            width: Some(img.width() as i64),
                            height: Some(img.height() as i64),
                            taken_at: exif_meta.taken_at,
                            thumb_path,
                            scan_status: "ok".to_string(),
                            error_msg: None,
                        };

                        let (_photo_id, face_ids) =
                            db.upsert_photo_and_faces(&root_path, &rec, &new_faces, Some(pack.id))?;

                        for (face_id, det) in face_ids.iter().zip(extracted.iter()) {
                            if let Ok(av_path) = save_face_avatar(&img, det.bbox_norm, avatars_dir, *face_id) {
                                let _ = db.update_face_avatar_path(*face_id, &av_path.to_string_lossy());
                            }
                        }
                        faces_found += face_ids.len();
                        since_last_cluster += 1;
                    }
                    Err(e) => {
                        errors += 1;
                        let rec = NewPhotoRecord {
                            root_id,
                            folder_path,
                            file_path: file_path_str,
                            file_name: file_name.clone(),
                            ext,
                            size_bytes,
                            mtime_ns,
                            content_hash: Some(cache_key),
                            width: Some(img.width() as i64),
                            height: Some(img.height() as i64),
                            taken_at: exif_meta.taken_at,
                            thumb_path,
                            scan_status: "error".to_string(),
                            error_msg: Some(format!("Face analysis failed: {e}")),
                        };
                        let _ = db.upsert_photo_and_faces(&root_path, &rec, &[], None);
                    }
                }
            }
            Err(e) => {
                errors += 1;
                let rec = NewPhotoRecord {
                    root_id,
                    folder_path,
                    file_path: file_path_str,
                    file_name: file_name.clone(),
                    ext,
                    size_bytes,
                    mtime_ns,
                    content_hash: None,
                    width: None,
                    height: None,
                    taken_at: None,
                    thumb_path: None,
                    scan_status: "error".to_string(),
                    error_msg: Some(e.to_string()),
                };
                let _ = db.upsert_photo_and_faces(&root_path, &rec, &[], None);
            }
        }

        processed += 1;
        if last_emit.elapsed().as_millis() >= 100 || processed == total_discovered.saturating_sub(total_skipped) {
            last_emit = std::time::Instant::now();
            coord.update_and_emit(app, |p| {
                p.processed = processed;
                p.faces_found = faces_found;
                p.errors = errors;
                p.current_file = file_name.clone();
            });
        }

        // Incremental clustering checkpoints so Sam can browse People live during long scans
        if since_last_cluster >= 500 {
            since_last_cluster = 0;
            run_incremental_cluster(db, pack.id, settings.cluster_threshold)?;
            let _ = app.emit("library-updated", ());
        }
    }

    // 3. Prune files removed from disk and mark roots scanned
    for (root_id, seen) in &seen_per_root {
        let _ = db.remove_missing_photos(*root_id, seen);
        let _ = db.mark_root_scanned(*root_id);
    }

    // 4. Final clustering pass
    coord.update_and_emit(app, |p| {
        p.phase = "clustering".to_string();
        p.message = "Grouping matching faces...".to_string();
    });
    run_incremental_cluster(db, pack.id, settings.cluster_threshold)?;
    let _ = app.emit("library-updated", ());

    Ok(false)
}

pub fn run_incremental_cluster(db: &Database, pack_id: &str, threshold: f32) -> AppResult<()> {
    let faces = db.get_faces_for_clustering(pack_id)?;
    let exclusions = db.get_exclusions()?;
    let out = cluster_faces(&faces, &exclusions, threshold, false);
    db.apply_clustering_assignments(&out.assigned_to_existing, &out.new_clusters, None)
}

pub fn run_full_recluster(db: &Database, pack_id: &str, threshold: f32) -> AppResult<()> {
    let faces = db.get_faces_for_clustering(pack_id)?;
    let exclusions = db.get_exclusions()?;
    let out = cluster_faces(&faces, &exclusions, threshold, true);
    db.apply_clustering_assignments(&out.assigned_to_existing, &out.new_clusters, Some(pack_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_system_and_cache_dirs_case_insensitively() {
        let set: HashSet<String> = ["windows", "node_modules", "$recycle.bin"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(should_exclude_dir("Windows", &set));
        assert!(should_exclude_dir("NODE_MODULES", &set));
        assert!(should_exclude_dir("$Recycle.Bin", &set));
        assert!(!should_exclude_dir("Vacation 2026", &set));
    }
}
