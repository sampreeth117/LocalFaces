use crate::error::{AppError, AppResult};
use crate::models::{get_pack_spec, PACK_STANDARD_OPEN};
use chrono::Utc;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub struct Database {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String, // "system" | "light" | "dark"
    pub active_model_pack: String,
    pub cluster_threshold: f32,
    pub detection_threshold: f32,
    pub compute_backend: String, // "cpu" | "directml"
    pub excluded_dir_names: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            active_model_pack: PACK_STANDARD_OPEN.to_string(),
            cluster_threshold: 0.363,
            detection_threshold: 0.65,
            compute_backend: "cpu".to_string(),
            excluded_dir_names: default_excluded_dir_names(),
        }
    }
}

pub fn default_excluded_dir_names() -> Vec<String> {
    vec![
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "appdata",
        "$recycle.bin",
        "system volume information",
        "recovery",
        "perflogs",
        "msocache",
        "node_modules",
        ".git",
        ".hg",
        ".svn",
        ".cargo",
        ".rustup",
        "__pycache__",
        ".venv",
        "venv",
        ".cache",
        "target",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootEntry {
    pub id: i64,
    pub path: String,
    pub label: String,
    pub is_drive: bool,
    pub last_scanned_at: Option<String>,
    pub photo_count: i64,
    pub total_size_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonSummary {
    pub id: i64,
    pub display_name: String,
    pub is_named: bool,
    pub cover_face_id: Option<i64>,
    pub face_count: i64,
    pub photo_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoSummary {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub folder_path: String,
    pub ext: String,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub taken_at: Option<String>,
    pub mtime_ns: i64,
    pub face_count: i64,
    pub scan_status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceOverlay {
    pub id: i64,
    pub photo_id: i64,
    pub person_id: Option<i64>,
    pub person_name: Option<String>,
    pub bbox_x: f32,
    pub bbox_y: f32,
    pub bbox_w: f32,
    pub bbox_h: f32,
    pub det_score: f32,
    pub is_ignored: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoDetail {
    pub photo: PhotoSummary,
    pub faces: Vec<FaceOverlay>,
    pub error_msg: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDetail {
    pub person: PersonSummary,
    pub photos: Vec<PersonPhotoItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonPhotoItem {
    pub photo: PhotoSummary,
    pub face_id: i64,
    pub det_score: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSummary {
    pub id: i64,
    pub root_id: i64,
    pub path: String,
    pub name: String,
    pub parent_path: Option<String>,
    pub direct_photo_count: i64,
    pub total_photo_count: i64,
    pub total_size_bytes: i64,
    pub faces_count: i64,
    pub no_face_photo_count: i64,
    pub earliest_date: Option<String>,
    pub latest_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderDetail {
    pub folder: FolderSummary,
    pub subfolders: Vec<FolderSummary>,
    pub people: Vec<PersonSummary>,
    pub photos: Vec<PhotoSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanErrorEntry {
    pub photo_id: i64,
    pub file_path: String,
    pub error_msg: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub total_photos: i64,
    pub indexed_photos: i64,
    pub error_photos: i64,
    pub total_faces: i64,
    pub total_people: i64,
    pub unassigned_faces: i64,
    pub total_folders: i64,
    pub total_size_bytes: i64,
}

#[derive(Debug, Clone)]
pub struct ExistingPhotoMeta {
    pub id: i64,
    pub size_bytes: i64,
    pub mtime_ns: i64,
    pub scan_status: String,
}

#[derive(Debug, Clone)]
pub struct NewPhotoRecord {
    pub root_id: i64,
    pub folder_path: String,
    pub file_path: String,
    pub file_name: String,
    pub ext: String,
    pub size_bytes: i64,
    pub mtime_ns: i64,
    pub content_hash: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub taken_at: Option<String>,
    pub thumb_path: Option<String>,
    pub scan_status: String,
    pub error_msg: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewFaceRecord {
    pub model_pack_id: String,
    pub bbox_x: f32,
    pub bbox_y: f32,
    pub bbox_w: f32,
    pub bbox_h: f32,
    pub det_score: f32,
    pub embedding: Vec<f32>,
    pub avatar_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ClusterFaceRow {
    pub face_id: i64,
    pub embedding: Vec<f32>,
    pub det_score: f32,
    pub current_person_id: Option<i64>,
    pub current_person_named: bool,
    pub is_ignored: bool,
}

pub fn normalize_dir_path(raw: &str) -> String {
    let trimmed = raw.trim().replace('/', "\\");
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        return format!("{trimmed}\\");
    }
    if trimmed.len() == 3 && trimmed.ends_with(":\\") {
        return trimmed;
    }
    trimmed.trim_end_matches('\\').to_string()
}

pub fn path_display_name(path: &str) -> String {
    if path.len() <= 3 && path.ends_with('\\') {
        return path.to_string();
    }
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string())
}

pub fn encode_embedding(vec: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vec.len() * 4);
    for &v in vec {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes
}

pub fn decode_embedding(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

impl Database {
    pub fn open(db_path: &Path) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            ",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> AppResult<()> {
        let conn = self.conn.lock();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS roots (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                path            TEXT NOT NULL UNIQUE,
                label           TEXT NOT NULL,
                is_drive        INTEGER NOT NULL DEFAULT 0,
                last_scanned_at TEXT
            );

            CREATE TABLE IF NOT EXISTS folders (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                root_id     INTEGER NOT NULL REFERENCES roots(id) ON DELETE CASCADE,
                path        TEXT NOT NULL UNIQUE,
                name        TEXT NOT NULL,
                parent_path TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_folders_root ON folders(root_id);
            CREATE INDEX IF NOT EXISTS idx_folders_parent ON folders(parent_path);

            CREATE TABLE IF NOT EXISTS photos (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                root_id      INTEGER NOT NULL REFERENCES roots(id) ON DELETE CASCADE,
                folder_id    INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
                file_path    TEXT NOT NULL UNIQUE,
                file_name    TEXT NOT NULL,
                ext          TEXT NOT NULL,
                size_bytes   INTEGER NOT NULL,
                mtime_ns     INTEGER NOT NULL,
                content_hash TEXT,
                width        INTEGER,
                height       INTEGER,
                taken_at     TEXT,
                thumb_path   TEXT,
                scan_status  TEXT NOT NULL,
                error_msg    TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_photos_folder ON photos(folder_id);
            CREATE INDEX IF NOT EXISTS idx_photos_root ON photos(root_id);
            CREATE INDEX IF NOT EXISTS idx_photos_taken ON photos(taken_at);

            CREATE TABLE IF NOT EXISTS people (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                display_name  TEXT NOT NULL,
                is_named      INTEGER NOT NULL DEFAULT 0,
                cover_face_id INTEGER,
                created_at    TEXT NOT NULL,
                updated_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS faces (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                photo_id       INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                model_pack_id  TEXT NOT NULL,
                bbox_x         REAL NOT NULL,
                bbox_y         REAL NOT NULL,
                bbox_w         REAL NOT NULL,
                bbox_h         REAL NOT NULL,
                det_score      REAL NOT NULL,
                embedding_blob BLOB NOT NULL,
                avatar_path    TEXT,
                person_id      INTEGER REFERENCES people(id) ON DELETE SET NULL,
                is_ignored     INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_faces_photo ON faces(photo_id);
            CREATE INDEX IF NOT EXISTS idx_faces_person ON faces(person_id);
            CREATE INDEX IF NOT EXISTS idx_faces_pack ON faces(model_pack_id);

            CREATE TABLE IF NOT EXISTS person_exclusions (
                face_id   INTEGER NOT NULL REFERENCES faces(id) ON DELETE CASCADE,
                person_id INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
                PRIMARY KEY (face_id, person_id)
            );

            CREATE TABLE IF NOT EXISTS photo_scans (
                photo_id      INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
                model_pack_id TEXT NOT NULL,
                scanned_at    TEXT NOT NULL,
                PRIMARY KEY (photo_id, model_pack_id)
            );
            ",
        )?;

        // Migration v2: v0.1.0 had a YuNet double-sigmoid bug that yielded 0 faces.
        // Clear photo_scans once so upgrading users re-analyze existing photos cleanly without losing roots/thumbnails.
        let dec_ver: i64 = conn
            .query_row(
                "SELECT CAST(value AS INTEGER) FROM settings WHERE key = 'detector_decoder_version'",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(1);
        if dec_ver < 2 {
            conn.execute("DELETE FROM photo_scans", [])?;
            conn.execute(
                "INSERT INTO settings (key, value) VALUES ('detector_decoder_version', '2')
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [],
            )?;
        }
        Ok(())
    }

    pub fn get_settings(&self) -> AppResult<AppSettings> {
        let conn = self.conn.lock();
        let mut settings = AppSettings::default();
        let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for row in rows {
            let (k, v) = row?;
            match k.as_str() {
                "theme" => settings.theme = v,
                "active_model_pack" => settings.active_model_pack = v,
                "cluster_threshold" => {
                    if let Ok(parsed) = v.parse::<f32>() {
                        settings.cluster_threshold = parsed.clamp(0.1, 0.95);
                    }
                }
                "detection_threshold" => {
                    if let Ok(parsed) = v.parse::<f32>() {
                        settings.detection_threshold = parsed.clamp(0.25, 0.98);
                    }
                }
                "compute_backend" => settings.compute_backend = v,
                "excluded_dir_names" => {
                    if let Ok(list) = serde_json::from_str::<Vec<String>>(&v) {
                        settings.excluded_dir_names = list;
                    }
                }
                _ => {}
            }
        }
        if get_pack_spec(&settings.active_model_pack).is_none() {
            settings.active_model_pack = PACK_STANDARD_OPEN.to_string();
        }
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> AppResult<()> {
        let conn = self.conn.lock();
        let excluded_json = serde_json::to_string(&settings.excluded_dir_names)?;
        let pairs = [
            ("theme", settings.theme.as_str()),
            ("active_model_pack", settings.active_model_pack.as_str()),
            ("compute_backend", settings.compute_backend.as_str()),
            ("excluded_dir_names", excluded_json.as_str()),
        ];
        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )?;
        }
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('cluster_threshold', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![format!("{:.4}", settings.cluster_threshold.clamp(0.1, 0.95))],
        )?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('detection_threshold', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![format!("{:.4}", settings.detection_threshold.clamp(0.25, 0.98))],
        )?;
        Ok(())
    }

    pub fn add_root(&self, raw_path: &str, is_drive: bool) -> AppResult<RootEntry> {
        let normalized = normalize_dir_path(raw_path);
        if normalized.is_empty() || !Path::new(&normalized).exists() {
            return Err(AppError::Invalid(format!("Directory does not exist: {raw_path}")));
        }
        let label = path_display_name(&normalized);
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO roots (path, label, is_drive) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET label = excluded.label, is_drive = excluded.is_drive",
            params![normalized, label, is_drive as i32],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM roots WHERE path = ?1",
            params![normalized],
            |r| r.get(0),
        )?;
        drop(conn);
        self.list_roots()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or_else(|| AppError::NotFound("Root missing after insert".into()))
    }

    pub fn remove_root(&self, root_id: i64) -> AppResult<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM roots WHERE id = ?1", params![root_id])?;
        Self::prune_empty_people_tx(&conn)?;
        Ok(())
    }

    pub fn mark_root_scanned(&self, root_id: i64) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE roots SET last_scanned_at = ?1 WHERE id = ?2",
            params![now, root_id],
        )?;
        Ok(())
    }

    pub fn list_roots(&self) -> AppResult<Vec<RootEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "
            SELECT r.id, r.path, r.label, r.is_drive, r.last_scanned_at,
                   COUNT(p.id) AS photo_count,
                   COALESCE(SUM(p.size_bytes), 0) AS total_size
            FROM roots r
            LEFT JOIN photos p ON p.root_id = r.id
            GROUP BY r.id
            ORDER BY r.path COLLATE NOCASE
            ",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(RootEntry {
                id: r.get(0)?,
                path: r.get(1)?,
                label: r.get(2)?,
                is_drive: r.get::<_, i32>(3)? != 0,
                last_scanned_at: r.get(4)?,
                photo_count: r.get(5)?,
                total_size_bytes: r.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn existing_photos_for_root(&self, root_id: i64) -> AppResult<HashMap<String, ExistingPhotoMeta>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, file_path, size_bytes, mtime_ns, scan_status FROM photos WHERE root_id = ?1",
        )?;
        let rows = stmt.query_map(params![root_id], |r| {
            Ok((
                r.get::<_, String>(1)?,
                ExistingPhotoMeta {
                    id: r.get(0)?,
                    size_bytes: r.get(2)?,
                    mtime_ns: r.get(3)?,
                    scan_status: r.get(4)?,
                },
            ))
        })?;
        let mut map = HashMap::new();
        for row in rows {
            let (p, m) = row?;
            map.insert(p, m);
        }
        Ok(map)
    }

    pub fn photo_scanned_for_pack(&self, photo_id: i64, pack_id: &str) -> AppResult<bool> {
        let conn = self.conn.lock();
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM photo_scans WHERE photo_id = ?1 AND model_pack_id = ?2",
            params![photo_id, pack_id],
            |r| r.get(0),
        )?;
        Ok(exists > 0)
    }

    fn ensure_folder_tx(conn: &Connection, root_id: i64, root_path: &str, folder_path: &str) -> AppResult<i64> {
        let norm_folder = normalize_dir_path(folder_path);
        let norm_root = normalize_dir_path(root_path);
        if let Some(id) = conn
            .query_row(
                "SELECT id FROM folders WHERE path = ?1",
                params![norm_folder],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
        {
            return Ok(id);
        }

        // Recursively ensure parent folder up to root so tree view stays connected
        let parent_path = if norm_folder.eq_ignore_ascii_case(&norm_root) {
            None
        } else {
            Path::new(&norm_folder)
                .parent()
                .map(|p| normalize_dir_path(&p.to_string_lossy()))
                .filter(|pp| {
                    pp.to_lowercase().starts_with(&norm_root.to_lowercase())
                        && !pp.eq_ignore_ascii_case(&norm_folder)
                })
        };

        if let Some(ref pp) = parent_path {
            Self::ensure_folder_tx(conn, root_id, &norm_root, pp)?;
        }

        let name = path_display_name(&norm_folder);
        conn.execute(
            "INSERT INTO folders (root_id, path, name, parent_path) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(path) DO NOTHING",
            params![root_id, norm_folder, name, parent_path],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM folders WHERE path = ?1",
            params![norm_folder],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn upsert_photo_and_faces(
        &self,
        root_path: &str,
        photo: &NewPhotoRecord,
        faces: &[NewFaceRecord],
        replace_faces_for_pack: Option<&str>,
    ) -> AppResult<(i64, Vec<i64>)> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;

        let folder_id = Self::ensure_folder_tx(&tx, photo.root_id, root_path, &photo.folder_path)?;
        tx.execute(
            "
            INSERT INTO photos (
                root_id, folder_id, file_path, file_name, ext, size_bytes, mtime_ns,
                content_hash, width, height, taken_at, thumb_path, scan_status, error_msg
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(file_path) DO UPDATE SET
                root_id = excluded.root_id,
                folder_id = excluded.folder_id,
                file_name = excluded.file_name,
                ext = excluded.ext,
                size_bytes = excluded.size_bytes,
                mtime_ns = excluded.mtime_ns,
                content_hash = excluded.content_hash,
                width = excluded.width,
                height = excluded.height,
                taken_at = excluded.taken_at,
                thumb_path = COALESCE(excluded.thumb_path, photos.thumb_path),
                scan_status = excluded.scan_status,
                error_msg = excluded.error_msg
            ",
            params![
                photo.root_id,
                folder_id,
                photo.file_path,
                photo.file_name,
                photo.ext,
                photo.size_bytes,
                photo.mtime_ns,
                photo.content_hash,
                photo.width,
                photo.height,
                photo.taken_at,
                photo.thumb_path,
                photo.scan_status,
                photo.error_msg
            ],
        )?;

        let photo_id: i64 = tx.query_row(
            "SELECT id FROM photos WHERE file_path = ?1",
            params![photo.file_path],
            |r| r.get(0),
        )?;

        if let Some(pack_id) = replace_faces_for_pack {
            tx.execute(
                "DELETE FROM faces WHERE photo_id = ?1 AND model_pack_id = ?2",
                params![photo_id, pack_id],
            )?;
            let now = Utc::now().to_rfc3339();
            tx.execute(
                "INSERT INTO photo_scans (photo_id, model_pack_id, scanned_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(photo_id, model_pack_id) DO UPDATE SET scanned_at = excluded.scanned_at",
                params![photo_id, pack_id, now],
            )?;
        }

        let mut inserted_face_ids = Vec::with_capacity(faces.len());
        for f in faces {
            let blob = encode_embedding(&f.embedding);
            tx.execute(
                "
                INSERT INTO faces (
                    photo_id, model_pack_id, bbox_x, bbox_y, bbox_w, bbox_h,
                    det_score, embedding_blob, avatar_path, person_id, is_ignored
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, 0)
                ",
                params![
                    photo_id,
                    f.model_pack_id,
                    f.bbox_x,
                    f.bbox_y,
                    f.bbox_w,
                    f.bbox_h,
                    f.det_score,
                    blob,
                    f.avatar_path
                ],
            )?;
            inserted_face_ids.push(tx.last_insert_rowid());
        }

        tx.commit()?;
        Ok((photo_id, inserted_face_ids))
    }

    pub fn update_face_avatar_path(&self, face_id: i64, avatar_path: &str) -> AppResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE faces SET avatar_path = ?1 WHERE id = ?2",
            params![avatar_path, face_id],
        )?;
        Ok(())
    }

    pub fn remove_missing_photos(&self, root_id: i64, keep_paths: &HashSet<String>) -> AppResult<usize> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let all: Vec<(i64, String)> = {
            let mut stmt = tx.prepare("SELECT id, file_path FROM photos WHERE root_id = ?1")?;
            let mapped = stmt.query_map(params![root_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };
        let mut removed = 0usize;
        for (id, path) in all {
            if !keep_paths.contains(&path) {
                tx.execute("DELETE FROM photos WHERE id = ?1", params![id])?;
                removed += 1;
            }
        }
        // Clean empty folders not equal to root path
        tx.execute(
            "
            DELETE FROM folders
            WHERE root_id = ?1
              AND id NOT IN (SELECT DISTINCT folder_id FROM photos WHERE root_id = ?1)
              AND parent_path IS NOT NULL
              AND path NOT IN (SELECT DISTINCT parent_path FROM folders WHERE parent_path IS NOT NULL)
            ",
            params![root_id],
        )?;
        Self::prune_empty_people_tx(&tx)?;
        tx.commit()?;
        Ok(removed)
    }

    pub fn get_photo_paths_for_protocol(&self, photo_id: i64) -> AppResult<Option<(String, Option<String>, String)>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT file_path, thumb_path, ext FROM photos WHERE id = ?1",
            params![photo_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn get_face_avatar_path(&self, face_id: i64) -> AppResult<Option<String>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT avatar_path FROM faces WHERE id = ?1",
            params![face_id],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()
        .map(|opt| opt.flatten())
        .map_err(Into::into)
    }

    pub fn get_faces_for_clustering(&self, model_pack_id: &str) -> AppResult<Vec<ClusterFaceRow>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "
            SELECT f.id, f.embedding_blob, f.det_score, f.person_id, COALESCE(p.is_named, 0), f.is_ignored
            FROM faces f
            LEFT JOIN people p ON p.id = f.person_id
            WHERE f.model_pack_id = ?1
            ORDER BY f.id ASC
            ",
        )?;
        let rows = stmt.query_map(params![model_pack_id], |r| {
            let blob: Vec<u8> = r.get(1)?;
            Ok(ClusterFaceRow {
                face_id: r.get(0)?,
                embedding: decode_embedding(&blob),
                det_score: r.get(2)?,
                current_person_id: r.get(3)?,
                current_person_named: r.get::<_, i32>(4)? != 0,
                is_ignored: r.get::<_, i32>(5)? != 0,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_exclusions(&self) -> AppResult<HashSet<(i64, i64)>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare("SELECT face_id, person_id FROM person_exclusions")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        let mut set = HashSet::new();
        for row in rows {
            set.insert(row?);
        }
        Ok(set)
    }

    pub fn apply_clustering_assignments(
        &self,
        existing_person_assignments: &[(i64, i64)],
        new_clusters: &[Vec<(i64, f32)>],
        clear_unnamed_for_pack: Option<&str>,
    ) -> AppResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();

        if let Some(pack_id) = clear_unnamed_for_pack {
            tx.execute(
                "
                UPDATE faces SET person_id = NULL
                WHERE model_pack_id = ?1
                  AND is_ignored = 0
                  AND (person_id IS NULL OR person_id IN (SELECT id FROM people WHERE is_named = 0))
                ",
                params![pack_id],
            )?;
            tx.execute("DELETE FROM people WHERE is_named = 0", [])?;
        }

        for &(face_id, person_id) in existing_person_assignments {
            tx.execute(
                "UPDATE faces SET person_id = ?1, is_ignored = 0 WHERE id = ?2",
                params![person_id, face_id],
            )?;
        }

        let mut next_num: i64 = tx
            .query_row("SELECT COALESCE(MAX(id), 0) + 1 FROM people", [], |r| r.get(0))
            .unwrap_or(1);

        for cluster in new_clusters {
            if cluster.is_empty() {
                continue;
            }
            let cover_face_id = cluster
                .iter()
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|x| x.0)
                .unwrap();

            let label = format!("Person {next_num}");
            next_num += 1;

            tx.execute(
                "INSERT INTO people (display_name, is_named, cover_face_id, created_at, updated_at)
                 VALUES (?1, 0, ?2, ?3, ?4)",
                params![label, cover_face_id, now, now],
            )?;
            let person_id = tx.last_insert_rowid();

            for &(face_id, _) in cluster {
                tx.execute(
                    "UPDATE faces SET person_id = ?1, is_ignored = 0 WHERE id = ?2",
                    params![person_id, face_id],
                )?;
            }
        }

        Self::prune_empty_people_tx(&tx)?;
        Self::refresh_cover_faces_tx(&tx)?;
        tx.commit()?;
        Ok(())
    }

    fn prune_empty_people_tx(conn: &Connection) -> AppResult<()> {
        conn.execute(
            "DELETE FROM people WHERE id NOT IN (SELECT DISTINCT person_id FROM faces WHERE person_id IS NOT NULL)",
            [],
        )?;
        Ok(())
    }

    fn refresh_cover_faces_tx(conn: &Connection) -> AppResult<()> {
        conn.execute(
            "
            UPDATE people
            SET cover_face_id = (
                SELECT f.id FROM faces f
                WHERE f.person_id = people.id
                ORDER BY f.det_score DESC, f.id ASC
                LIMIT 1
            )
            WHERE cover_face_id IS NULL
               OR cover_face_id NOT IN (SELECT id FROM faces WHERE person_id = people.id)
            ",
            [],
        )?;
        Ok(())
    }

    pub fn list_people(&self, model_pack_id: &str) -> AppResult<Vec<PersonSummary>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "
            SELECT p.id, p.display_name, p.is_named, p.cover_face_id,
                   COUNT(f.id) AS face_count,
                   COUNT(DISTINCT f.photo_id) AS photo_count
            FROM people p
            INNER JOIN faces f ON f.person_id = p.id
            WHERE f.model_pack_id = ?1
            GROUP BY p.id
            ORDER BY p.is_named DESC, photo_count DESC, p.display_name COLLATE NOCASE
            ",
        )?;
        let rows = stmt.query_map(params![model_pack_id], |r| {
            Ok(PersonSummary {
                id: r.get(0)?,
                display_name: r.get(1)?,
                is_named: r.get::<_, i32>(2)? != 0,
                cover_face_id: r.get(3)?,
                face_count: r.get(4)?,
                photo_count: r.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_person_detail(&self, person_id: i64, model_pack_id: &str) -> AppResult<PersonDetail> {
        let people = self.list_people(model_pack_id)?;
        let person = people
            .into_iter()
            .find(|p| p.id == person_id)
            .ok_or_else(|| AppError::NotFound(format!("Person {person_id} not found")))?;

        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "
            SELECT p.id, p.file_path, p.file_name, fo.path, p.ext, p.size_bytes,
                   p.width, p.height, p.taken_at, p.mtime_ns,
                   (SELECT COUNT(*) FROM faces fx WHERE fx.photo_id = p.id AND fx.model_pack_id = ?2),
                   p.scan_status,
                   f.id, f.det_score
            FROM faces f
            INNER JOIN photos p ON p.id = f.photo_id
            INNER JOIN folders fo ON fo.id = p.folder_id
            WHERE f.person_id = ?1 AND f.model_pack_id = ?2
            GROUP BY p.id
            ORDER BY COALESCE(p.taken_at, '') DESC, p.mtime_ns DESC, p.file_name COLLATE NOCASE
            ",
        )?;
        let rows = stmt.query_map(params![person_id, model_pack_id], |r| {
            Ok(PersonPhotoItem {
                photo: PhotoSummary {
                    id: r.get(0)?,
                    file_path: r.get(1)?,
                    file_name: r.get(2)?,
                    folder_path: r.get(3)?,
                    ext: r.get(4)?,
                    size_bytes: r.get(5)?,
                    width: r.get(6)?,
                    height: r.get(7)?,
                    taken_at: r.get(8)?,
                    mtime_ns: r.get(9)?,
                    face_count: r.get(10)?,
                    scan_status: r.get(11)?,
                },
                face_id: r.get(12)?,
                det_score: r.get(13)?,
            })
        })?;
        let photos = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(PersonDetail { person, photos })
    }

    pub fn rename_person(&self, person_id: i64, new_name: &str) -> AppResult<()> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(AppError::Invalid("Name cannot be empty".into()));
        }
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock();
        let changed = conn.execute(
            "UPDATE people SET display_name = ?1, is_named = 1, updated_at = ?2 WHERE id = ?3",
            params![trimmed, now, person_id],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound(format!("Person {person_id} not found")));
        }
        Ok(())
    }

    pub fn merge_people(&self, target_id: i64, source_ids: &[i64]) -> AppResult<()> {
        let filtered: Vec<i64> = source_ids
            .iter()
            .copied()
            .filter(|&id| id != target_id)
            .collect();
        if filtered.is_empty() {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;

        let exists: Option<i64> = tx
            .query_row("SELECT id FROM people WHERE id = ?1", params![target_id], |r| r.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(AppError::NotFound(format!("Target person {target_id} not found")));
        }

        for src in filtered {
            // Clear exclusions that would contradict the explicit user merge
            tx.execute(
                "DELETE FROM person_exclusions WHERE person_id = ?1 AND face_id IN (SELECT id FROM faces WHERE person_id = ?2)",
                params![target_id, src],
            )?;
            tx.execute(
                "UPDATE faces SET person_id = ?1, is_ignored = 0 WHERE person_id = ?2",
                params![target_id, src],
            )?;
            tx.execute("DELETE FROM people WHERE id = ?1", params![src])?;
        }
        tx.execute(
            "UPDATE people SET updated_at = ?1 WHERE id = ?2",
            params![now, target_id],
        )?;
        Self::refresh_cover_faces_tx(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn detach_face(&self, face_id: i64) -> AppResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        let current_person: Option<i64> = tx
            .query_row(
                "SELECT person_id FROM faces WHERE id = ?1",
                params![face_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();

        if let Some(pid) = current_person {
            tx.execute(
                "INSERT OR IGNORE INTO person_exclusions (face_id, person_id) VALUES (?1, ?2)",
                params![face_id, pid],
            )?;
        }
        tx.execute(
            "UPDATE faces SET person_id = NULL, is_ignored = 1 WHERE id = ?1",
            params![face_id],
        )?;
        Self::prune_empty_people_tx(&tx)?;
        Self::refresh_cover_faces_tx(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn assign_face_to_person(&self, face_id: i64, person_id: i64) -> AppResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM person_exclusions WHERE face_id = ?1 AND person_id = ?2",
            params![face_id, person_id],
        )?;
        tx.execute(
            "UPDATE faces SET person_id = ?1, is_ignored = 0 WHERE id = ?2",
            params![person_id, face_id],
        )?;
        Self::prune_empty_people_tx(&tx)?;
        Self::refresh_cover_faces_tx(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_folders(&self, model_pack_id: &str) -> AppResult<Vec<FolderSummary>> {
        let conn = self.conn.lock();
        let mut raw_folders: Vec<(i64, i64, String, String, Option<String>)> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, root_id, path, name, parent_path FROM folders ORDER BY path COLLATE NOCASE",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
            for row in rows {
                raw_folders.push(row?);
            }
        }

        // Direct stats per folder_id
        #[derive(Default)]
        struct DirectStat {
            photo_count: i64,
            size_bytes: i64,
            faces_count: i64,
            no_face_count: i64,
            earliest: Option<String>,
            latest: Option<String>,
        }
        let mut direct_map: HashMap<i64, DirectStat> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "
                SELECT p.folder_id, p.size_bytes, p.taken_at,
                       (SELECT COUNT(*) FROM faces f WHERE f.photo_id = p.id AND f.model_pack_id = ?1) AS fcnt
                FROM photos p
                WHERE p.scan_status = 'ok'
                ",
            )?;
            let rows = stmt.query_map(params![model_pack_id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?;
            for row in rows {
                let (fid, size, taken, fcnt) = row?;
                let st = direct_map.entry(fid).or_default();
                st.photo_count += 1;
                st.size_bytes += size;
                st.faces_count += fcnt;
                if fcnt == 0 {
                    st.no_face_count += 1;
                }
                if let Some(dt) = taken.filter(|s| !s.is_empty()) {
                    if st.earliest.as_ref().map(|e| &dt < e).unwrap_or(true) {
                        st.earliest = Some(dt.clone());
                    }
                    if st.latest.as_ref().map(|l| &dt > l).unwrap_or(true) {
                        st.latest = Some(dt);
                    }
                }
            }
        }

        // Roll up subtree stats by path prefix (case-insensitive on Windows)
        let lower_paths: Vec<String> = raw_folders
            .iter()
            .map(|(_, _, p, _, _)| {
                let s = p.to_lowercase();
                if s.ends_with('\\') { s } else { format!("{s}\\") }
            })
            .collect();

        let mut results = Vec::with_capacity(raw_folders.len());
        for (idx, (id, root_id, path, name, parent_path)) in raw_folders.iter().enumerate() {
            let direct = direct_map.get(id);
            let mut total_photos = direct.map(|d| d.photo_count).unwrap_or(0);
            let mut total_size = direct.map(|d| d.size_bytes).unwrap_or(0);
            let mut total_faces = direct.map(|d| d.faces_count).unwrap_or(0);
            let mut total_no_face = direct.map(|d| d.no_face_count).unwrap_or(0);
            let mut earliest = direct.and_then(|d| d.earliest.clone());
            let mut latest = direct.and_then(|d| d.latest.clone());

            let prefix = &lower_paths[idx];
            for (j, (other_id, _, other_path, _, _)) in raw_folders.iter().enumerate() {
                if j == idx {
                    continue;
                }
                if other_path.to_lowercase().starts_with(prefix) {
                    if let Some(st) = direct_map.get(other_id) {
                        total_photos += st.photo_count;
                        total_size += st.size_bytes;
                        total_faces += st.faces_count;
                        total_no_face += st.no_face_count;
                        if let Some(ref e) = st.earliest {
                            if earliest.as_ref().map(|x| e < x).unwrap_or(true) {
                                earliest = Some(e.clone());
                            }
                        }
                        if let Some(ref l) = st.latest {
                            if latest.as_ref().map(|x| l > x).unwrap_or(true) {
                                latest = Some(l.clone());
                            }
                        }
                    }
                }
            }

            results.push(FolderSummary {
                id: *id,
                root_id: *root_id,
                path: path.clone(),
                name: name.clone(),
                parent_path: parent_path.clone(),
                direct_photo_count: direct.map(|d| d.photo_count).unwrap_or(0),
                total_photo_count: total_photos,
                total_size_bytes: total_size,
                faces_count: total_faces,
                no_face_photo_count: total_no_face,
                earliest_date: earliest,
                latest_date: latest,
            });
        }
        Ok(results)
    }

    pub fn get_folder_detail(&self, folder_id: i64, model_pack_id: &str) -> AppResult<FolderDetail> {
        let all_folders = self.list_folders(model_pack_id)?;
        let folder = all_folders
            .iter()
            .find(|f| f.id == folder_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Folder {folder_id} not found")))?;

        let folder_path_lower = folder.path.to_lowercase();
        let prefix = if folder_path_lower.ends_with('\\') {
            folder_path_lower.clone()
        } else {
            format!("{folder_path_lower}\\")
        };

        let subfolders: Vec<FolderSummary> = all_folders
            .iter()
            .filter(|f| {
                f.parent_path
                    .as_ref()
                    .map(|p| p.eq_ignore_ascii_case(&folder.path))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();

        let conn = self.conn.lock();
        let mut people_stmt = conn.prepare(
            "
            SELECT pe.id, pe.display_name, pe.is_named, pe.cover_face_id,
                   COUNT(f.id) AS face_count,
                   COUNT(DISTINCT f.photo_id) AS photo_count
            FROM faces f
            INNER JOIN people pe ON pe.id = f.person_id
            INNER JOIN photos p ON p.id = f.photo_id
            INNER JOIN folders fo ON fo.id = p.folder_id
            WHERE f.model_pack_id = ?1
              AND (LOWER(fo.path) = ?2 OR LOWER(fo.path) LIKE ?3)
            GROUP BY pe.id
            ORDER BY pe.is_named DESC, photo_count DESC, pe.display_name COLLATE NOCASE
            ",
        )?;
        let like_pattern = format!("{}%", prefix.replace('%', "\\%").replace('_', "\\_"));
        let people_rows = people_stmt.query_map(params![model_pack_id, folder_path_lower, like_pattern], |r| {
            Ok(PersonSummary {
                id: r.get(0)?,
                display_name: r.get(1)?,
                is_named: r.get::<_, i32>(2)? != 0,
                cover_face_id: r.get(3)?,
                face_count: r.get(4)?,
                photo_count: r.get(5)?,
            })
        })?;
        let people = people_rows.collect::<Result<Vec<_>, _>>()?;

        let mut photo_stmt = conn.prepare(
            "
            SELECT p.id, p.file_path, p.file_name, fo.path, p.ext, p.size_bytes,
                   p.width, p.height, p.taken_at, p.mtime_ns,
                   (SELECT COUNT(*) FROM faces f WHERE f.photo_id = p.id AND f.model_pack_id = ?2),
                   p.scan_status
            FROM photos p
            INNER JOIN folders fo ON fo.id = p.folder_id
            WHERE p.folder_id = ?1 AND p.scan_status = 'ok'
            ORDER BY COALESCE(p.taken_at, '') DESC, p.mtime_ns DESC, p.file_name COLLATE NOCASE
            ",
        )?;
        let photo_rows = photo_stmt.query_map(params![folder_id, model_pack_id], |r| {
            Ok(PhotoSummary {
                id: r.get(0)?,
                file_path: r.get(1)?,
                file_name: r.get(2)?,
                folder_path: r.get(3)?,
                ext: r.get(4)?,
                size_bytes: r.get(5)?,
                width: r.get(6)?,
                height: r.get(7)?,
                taken_at: r.get(8)?,
                mtime_ns: r.get(9)?,
                face_count: r.get(10)?,
                scan_status: r.get(11)?,
            })
        })?;
        let photos = photo_rows.collect::<Result<Vec<_>, _>>()?;

        Ok(FolderDetail {
            folder,
            subfolders,
            people,
            photos,
        })
    }

    pub fn list_photos(&self, model_pack_id: &str, filter: Option<&str>, limit: i64, offset: i64) -> AppResult<Vec<PhotoSummary>> {
        let conn = self.conn.lock();
        let search = filter.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
        let sql = if search.is_some() {
            "
            SELECT p.id, p.file_path, p.file_name, fo.path, p.ext, p.size_bytes,
                   p.width, p.height, p.taken_at, p.mtime_ns,
                   (SELECT COUNT(*) FROM faces f WHERE f.photo_id = p.id AND f.model_pack_id = ?1),
                   p.scan_status
            FROM photos p
            INNER JOIN folders fo ON fo.id = p.folder_id
            WHERE p.scan_status = 'ok'
              AND (LOWER(p.file_name) LIKE ?2 OR LOWER(fo.path) LIKE ?2)
            ORDER BY COALESCE(p.taken_at, '') DESC, p.mtime_ns DESC, p.id DESC
            LIMIT ?3 OFFSET ?4
            "
        } else {
            "
            SELECT p.id, p.file_path, p.file_name, fo.path, p.ext, p.size_bytes,
                   p.width, p.height, p.taken_at, p.mtime_ns,
                   (SELECT COUNT(*) FROM faces f WHERE f.photo_id = p.id AND f.model_pack_id = ?1),
                   p.scan_status
            FROM photos p
            INNER JOIN folders fo ON fo.id = p.folder_id
            WHERE p.scan_status = 'ok'
            ORDER BY COALESCE(p.taken_at, '') DESC, p.mtime_ns DESC, p.id DESC
            LIMIT ?2 OFFSET ?3
            "
        };

        let mut stmt = conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| -> rusqlite::Result<PhotoSummary> {
            Ok(PhotoSummary {
                id: r.get(0)?,
                file_path: r.get(1)?,
                file_name: r.get(2)?,
                folder_path: r.get(3)?,
                ext: r.get(4)?,
                size_bytes: r.get(5)?,
                width: r.get(6)?,
                height: r.get(7)?,
                taken_at: r.get(8)?,
                mtime_ns: r.get(9)?,
                face_count: r.get(10)?,
                scan_status: r.get(11)?,
            })
        };

        if let Some(q) = search {
            let pattern = format!("%{q}%");
            let rows = stmt.query_map(params![model_pack_id, pattern, limit, offset], mapper)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        } else {
            let rows = stmt.query_map(params![model_pack_id, limit, offset], mapper)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        }
    }

    pub fn get_photo_detail(&self, photo_id: i64, model_pack_id: &str) -> AppResult<PhotoDetail> {
        let conn = self.conn.lock();
        let (photo, error_msg) = conn
            .query_row(
                "
                SELECT p.id, p.file_path, p.file_name, fo.path, p.ext, p.size_bytes,
                       p.width, p.height, p.taken_at, p.mtime_ns,
                       (SELECT COUNT(*) FROM faces f WHERE f.photo_id = p.id AND f.model_pack_id = ?2),
                       p.scan_status, p.error_msg
                FROM photos p
                INNER JOIN folders fo ON fo.id = p.folder_id
                WHERE p.id = ?1
                ",
                params![photo_id, model_pack_id],
                |r| {
                    Ok((
                        PhotoSummary {
                            id: r.get(0)?,
                            file_path: r.get(1)?,
                            file_name: r.get(2)?,
                            folder_path: r.get(3)?,
                            ext: r.get(4)?,
                            size_bytes: r.get(5)?,
                            width: r.get(6)?,
                            height: r.get(7)?,
                            taken_at: r.get(8)?,
                            mtime_ns: r.get(9)?,
                            face_count: r.get(10)?,
                            scan_status: r.get(11)?,
                        },
                        r.get::<_, Option<String>>(12)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound(format!("Photo {photo_id} not found")))?;

        let mut stmt = conn.prepare(
            "
            SELECT f.id, f.photo_id, f.person_id, pe.display_name,
                   f.bbox_x, f.bbox_y, f.bbox_w, f.bbox_h, f.det_score, f.is_ignored
            FROM faces f
            LEFT JOIN people pe ON pe.id = f.person_id
            WHERE f.photo_id = ?1 AND f.model_pack_id = ?2
            ORDER BY f.bbox_x ASC
            ",
        )?;
        let rows = stmt.query_map(params![photo_id, model_pack_id], |r| {
            Ok(FaceOverlay {
                id: r.get(0)?,
                photo_id: r.get(1)?,
                person_id: r.get(2)?,
                person_name: r.get(3)?,
                bbox_x: r.get(4)?,
                bbox_y: r.get(5)?,
                bbox_w: r.get(6)?,
                bbox_h: r.get(7)?,
                det_score: r.get(8)?,
                is_ignored: r.get::<_, i32>(9)? != 0,
            })
        })?;
        let faces = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(PhotoDetail {
            photo,
            faces,
            error_msg,
        })
    }

    pub fn list_scan_errors(&self, limit: i64) -> AppResult<Vec<ScanErrorEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, file_path, COALESCE(error_msg, 'Unknown error') FROM photos WHERE scan_status = 'error' ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(ScanErrorEntry {
                photo_id: r.get(0)?,
                file_path: r.get(1)?,
                error_msg: r.get(2)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_library_stats(&self, model_pack_id: &str) -> AppResult<LibraryStats> {
        let conn = self.conn.lock();
        let total_photos: i64 = conn.query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0))?;
        let indexed_photos: i64 = conn.query_row(
            "SELECT COUNT(*) FROM photos WHERE scan_status = 'ok'",
            [],
            |r| r.get(0),
        )?;
        let error_photos: i64 = conn.query_row(
            "SELECT COUNT(*) FROM photos WHERE scan_status = 'error'",
            [],
            |r| r.get(0),
        )?;
        let total_faces: i64 = conn.query_row(
            "SELECT COUNT(*) FROM faces WHERE model_pack_id = ?1",
            params![model_pack_id],
            |r| r.get(0),
        )?;
        let total_people: i64 = conn.query_row(
            "SELECT COUNT(DISTINCT person_id) FROM faces WHERE model_pack_id = ?1 AND person_id IS NOT NULL",
            params![model_pack_id],
            |r| r.get(0),
        )?;
        let unassigned_faces: i64 = conn.query_row(
            "SELECT COUNT(*) FROM faces WHERE model_pack_id = ?1 AND person_id IS NULL",
            params![model_pack_id],
            |r| r.get(0),
        )?;
        let total_folders: i64 = conn.query_row("SELECT COUNT(*) FROM folders", [], |r| r.get(0))?;
        let total_size_bytes: i64 = conn.query_row(
            "SELECT COALESCE(SUM(size_bytes), 0) FROM photos WHERE scan_status = 'ok'",
            [],
            |r| r.get(0),
        )?;

        Ok(LibraryStats {
            total_photos,
            indexed_photos,
            error_photos,
            total_faces,
            total_people,
            unassigned_faces,
            total_folders,
            total_size_bytes,
        })
    }

    pub fn clear_thumb_paths(&self) -> AppResult<()> {
        let conn = self.conn.lock();
        conn.execute("UPDATE photos SET thumb_path = NULL", [])?;
        Ok(())
    }

    pub fn set_photo_thumb_path(&self, photo_id: i64, thumb_path: &Path) -> AppResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE photos SET thumb_path = ?1 WHERE id = ?2",
            params![thumb_path.to_string_lossy().to_string(), photo_id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_crud_folder_rollup_merge_and_exclusion() {
        let dir = std::env::temp_dir().join(format!("localfaces_db_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo_dir = dir.join("Photos").join("Trip");
        std::fs::create_dir_all(&photo_dir).unwrap();
        let root_path = dir.join("Photos").to_string_lossy().to_string();
        let p1 = photo_dir.join("a.jpg").to_string_lossy().to_string();
        let p2 = photo_dir.join("b.jpg").to_string_lossy().to_string();
        std::fs::write(&p1, b"fake1").unwrap();
        std::fs::write(&p2, b"fake2").unwrap();

        let db = Database::open(&dir.join("test.db")).unwrap();
        let root = db.add_root(&root_path, false).unwrap();

        let (_, f1_ids) = db
            .upsert_photo_and_faces(
                &root.path,
                &NewPhotoRecord {
                    root_id: root.id,
                    folder_path: photo_dir.to_string_lossy().to_string(),
                    file_path: p1.clone(),
                    file_name: "a.jpg".into(),
                    ext: "jpg".into(),
                    size_bytes: 100,
                    mtime_ns: 1,
                    content_hash: Some("h1".into()),
                    width: Some(100),
                    height: Some(100),
                    taken_at: Some("2026-01-01T10:00:00".into()),
                    thumb_path: None,
                    scan_status: "ok".into(),
                    error_msg: None,
                },
                &[NewFaceRecord {
                    model_pack_id: PACK_STANDARD_OPEN.into(),
                    bbox_x: 0.1,
                    bbox_y: 0.1,
                    bbox_w: 0.3,
                    bbox_h: 0.3,
                    det_score: 0.95,
                    embedding: vec![1.0, 0.0, 0.0],
                    avatar_path: None,
                }],
                Some(PACK_STANDARD_OPEN),
            )
            .unwrap();

        let (photo2_id, f2_ids) = db
            .upsert_photo_and_faces(
                &root.path,
                &NewPhotoRecord {
                    root_id: root.id,
                    folder_path: photo_dir.to_string_lossy().to_string(),
                    file_path: p2.clone(),
                    file_name: "b.jpg".into(),
                    ext: "jpg".into(),
                    size_bytes: 200,
                    mtime_ns: 2,
                    content_hash: Some("h2".into()),
                    width: Some(100),
                    height: Some(100),
                    taken_at: Some("2026-02-01T10:00:00".into()),
                    thumb_path: None,
                    scan_status: "ok".into(),
                    error_msg: None,
                },
                &[NewFaceRecord {
                    model_pack_id: PACK_STANDARD_OPEN.into(),
                    bbox_x: 0.2,
                    bbox_y: 0.2,
                    bbox_w: 0.3,
                    bbox_h: 0.3,
                    det_score: 0.91,
                    embedding: vec![0.0, 1.0, 0.0],
                    avatar_path: None,
                }],
                Some(PACK_STANDARD_OPEN),
            )
            .unwrap();

        assert!(db.photo_scanned_for_pack(photo2_id, PACK_STANDARD_OPEN).unwrap());

        // Create two people clusters, rename first, merge second into first
        db.apply_clustering_assignments(
            &[],
            &[vec![(f1_ids[0], 0.95)], vec![(f2_ids[0], 0.91)]],
            None,
        )
        .unwrap();
        let people = db.list_people(PACK_STANDARD_OPEN).unwrap();
        assert_eq!(people.len(), 2);

        let p_a = people[0].id;
        let p_b = people[1].id;
        db.rename_person(p_a, "Sam").unwrap();
        db.merge_people(p_a, &[p_b]).unwrap();
        let after_merge = db.list_people(PACK_STANDARD_OPEN).unwrap();
        assert_eq!(after_merge.len(), 1);
        assert_eq!(after_merge[0].display_name, "Sam");
        assert_eq!(after_merge[0].photo_count, 2);

        // Detach f2 -> exclusion stored & Sam now has 1 photo
        db.detach_face(f2_ids[0]).unwrap();
        assert!(db.get_exclusions().unwrap().contains(&(f2_ids[0], p_a)));
        assert_eq!(db.list_people(PACK_STANDARD_OPEN).unwrap()[0].photo_count, 1);

        // Folder rollup check on parent Photos dir
        let folders = db.list_folders(PACK_STANDARD_OPEN).unwrap();
        let root_folder = folders.iter().find(|f| f.path.eq_ignore_ascii_case(&root.path)).unwrap();
        assert_eq!(root_folder.direct_photo_count, 0);
        assert_eq!(root_folder.total_photo_count, 2);
        assert_eq!(root_folder.total_size_bytes, 300);
        assert_eq!(root_folder.faces_count, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub fn app_paths(base_dir: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let db_path = base_dir.join("localfaces.db");
    let models_dir = base_dir.join("models");
    let thumbs_dir = base_dir.join("thumbnails");
    let avatars_dir = base_dir.join("avatars");
    (db_path, models_dir, thumbs_dir, avatars_dir)
}
