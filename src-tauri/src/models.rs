use crate::error::{AppError, AppResult};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

pub const PACK_STANDARD_OPEN: &str = "standard_open";
pub const PACK_ENHANCED_OPEN: &str = "enhanced_open";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmbedderKind {
    SFace,
    AuraFace,
}

#[derive(Debug, Clone)]
pub struct ModelFileSpec {
    pub file_name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
    pub display_name: &'static str,
}

#[derive(Debug, Clone)]
pub struct ModelPackSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub detector: ModelFileSpec,
    pub embedder: ModelFileSpec,
    pub embedder_kind: EmbedderKind,
    pub embedding_dim: usize,
    pub default_threshold: f32,
    pub license_summary: &'static str,
}

const YUNET_DETECTOR: ModelFileSpec = ModelFileSpec {
    file_name: "face_detection_yunet_2023mar.onnx",
    url: "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx",
    sha256: "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
    size_bytes: 232_589,
    display_name: "OpenCV Zoo YuNet (2023mar)",
};

const SFACE_EMBEDDER: ModelFileSpec = ModelFileSpec {
    file_name: "face_recognition_sface_2021dec.onnx",
    url: "https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx",
    sha256: "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
    size_bytes: 38_696_353,
    display_name: "OpenCV Zoo SFace (2021dec)",
};

const AURAFACE_EMBEDDER: ModelFileSpec = ModelFileSpec {
    file_name: "auraface_v1_glintr100.onnx",
    url: "https://huggingface.co/fal/AuraFace-v1/resolve/main/glintr100.onnx",
    sha256: "a7933ea5330113b01c9b60351d8f4c33003f145d8470ac5f0e52ee2effe25c60",
    size_bytes: 260_694_151,
    display_name: "fal/AuraFace-v1 (glintr100)",
};

pub fn all_packs() -> Vec<ModelPackSpec> {
    vec![
        ModelPackSpec {
            id: PACK_STANDARD_OPEN,
            name: "Standard Open",
            description: "Fast CPU-friendly face detection and 128-D recognition. Best starting choice for 20k+ photos.",
            detector: YUNET_DETECTOR,
            embedder: SFACE_EMBEDDER,
            embedder_kind: EmbedderKind::SFace,
            embedding_dim: 128,
            default_threshold: 0.363,
            license_summary: "MIT (YuNet) + Apache-2.0 (SFace)",
        },
        ModelPackSpec {
            id: PACK_ENHANCED_OPEN,
            name: "Enhanced Open",
            description: "Higher-accuracy 512-D ResNet-100 embeddings (AuraFace-v1) paired with YuNet. Larger download and slower on CPU.",
            detector: YUNET_DETECTOR,
            embedder: AURAFACE_EMBEDDER,
            embedder_kind: EmbedderKind::AuraFace,
            embedding_dim: 512,
            default_threshold: 0.35,
            license_summary: "MIT (YuNet) + Apache-2.0 (AuraFace-v1)",
        },
    ]
}

pub fn get_pack_spec(id: &str) -> Option<ModelPackSpec> {
    all_packs().into_iter().find(|p| p.id == id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPackStatus {
    pub id: String,
    pub name: String,
    pub description: String,
    pub detector_name: String,
    pub embedder_name: String,
    pub embedding_dim: usize,
    pub default_threshold: f32,
    pub license_summary: String,
    pub total_size_bytes: u64,
    pub installed: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownloadProgress {
    pub pack_id: String,
    pub file_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub done: bool,
    pub status: String,
}

pub fn detector_path(models_dir: &Path, pack: &ModelPackSpec) -> PathBuf {
    models_dir.join(pack.detector.file_name)
}

pub fn embedder_path(models_dir: &Path, pack: &ModelPackSpec) -> PathBuf {
    models_dir.join(pack.embedder.file_name)
}

pub fn is_pack_installed(models_dir: &Path, pack: &ModelPackSpec) -> bool {
    let det = detector_path(models_dir, pack);
    let emb = embedder_path(models_dir, pack);
    det.is_file()
        && emb.is_file()
        && std::fs::metadata(&det).map(|m| m.len()).unwrap_or(0) == pack.detector.size_bytes
        && std::fs::metadata(&emb).map(|m| m.len()).unwrap_or(0) == pack.embedder.size_bytes
}

pub fn list_pack_statuses(models_dir: &Path, active_pack_id: &str) -> Vec<ModelPackStatus> {
    all_packs()
        .into_iter()
        .map(|p| {
            let installed = is_pack_installed(models_dir, &p);
            ModelPackStatus {
                id: p.id.to_string(),
                name: p.name.to_string(),
                description: p.description.to_string(),
                detector_name: p.detector.display_name.to_string(),
                embedder_name: p.embedder.display_name.to_string(),
                embedding_dim: p.embedding_dim,
                default_threshold: p.default_threshold,
                license_summary: p.license_summary.to_string(),
                total_size_bytes: p.detector.size_bytes + p.embedder.size_bytes,
                installed,
                active: p.id == active_pack_id,
            }
        })
        .collect()
}

pub async fn download_pack(
    app: &AppHandle,
    models_dir: &Path,
    pack_id: &str,
) -> AppResult<()> {
    let pack = get_pack_spec(pack_id)
        .ok_or_else(|| AppError::NotFound(format!("Unknown model pack: {pack_id}")))?;

    tokio::fs::create_dir_all(models_dir).await?;
    let total_all = pack.detector.size_bytes + pack.embedder.size_bytes;

    let client = reqwest::Client::builder()
        .user_agent("LocalFaces/0.1.1 (+https://github.com/sampreeth117/LocalFaces)")
        .build()?;

    let mut completed_bytes: u64 = 0;

    for spec in [&pack.detector, &pack.embedder] {
        let dest = models_dir.join(spec.file_name);
        if dest.is_file() {
            if let Ok(hash) = compute_file_sha256(&dest).await {
                if hash == spec.sha256 {
                    completed_bytes += spec.size_bytes;
                    let _ = app.emit(
                        "model-download-progress",
                        ModelDownloadProgress {
                            pack_id: pack.id.to_string(),
                            file_name: spec.file_name.to_string(),
                            downloaded_bytes: completed_bytes,
                            total_bytes: total_all,
                            done: false,
                            status: format!("Verified existing {}", spec.file_name),
                        },
                    );
                    continue;
                }
            }
        }

        let tmp = models_dir.join(format!("{}.part", spec.file_name));
        let _ = app.emit(
            "model-download-progress",
            ModelDownloadProgress {
                pack_id: pack.id.to_string(),
                file_name: spec.file_name.to_string(),
                downloaded_bytes: completed_bytes,
                total_bytes: total_all,
                done: false,
                status: format!("Downloading {}", spec.display_name),
            },
        );

        let resp = client.get(spec.url).send().await?.error_for_status()?;
        let mut stream = resp.bytes_stream();
        let mut file = tokio::fs::File::create(&tmp).await?;
        let mut hasher = Sha256::new();
        let mut file_bytes: u64 = 0;
        let mut last_emit = std::time::Instant::now();

        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            file.write_all(&bytes).await?;
            hasher.update(&bytes);
            file_bytes += bytes.len() as u64;

            if last_emit.elapsed().as_millis() >= 120 {
                last_emit = std::time::Instant::now();
                let _ = app.emit(
                    "model-download-progress",
                    ModelDownloadProgress {
                        pack_id: pack.id.to_string(),
                        file_name: spec.file_name.to_string(),
                        downloaded_bytes: completed_bytes + file_bytes,
                        total_bytes: total_all,
                        done: false,
                        status: format!("Downloading {}", spec.display_name),
                    },
                );
            }
        }

        file.flush().await?;
        drop(file);

        let digest = hex::encode(hasher.finalize());
        if digest != spec.sha256 {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(AppError::Integrity(format!(
                "SHA-256 mismatch for {}: expected {}, got {}",
                spec.file_name, spec.sha256, digest
            )));
        }

        if dest.exists() {
            let _ = tokio::fs::remove_file(&dest).await;
        }
        tokio::fs::rename(&tmp, &dest).await?;
        completed_bytes += file_bytes;
    }

    let _ = app.emit(
        "model-download-progress",
        ModelDownloadProgress {
            pack_id: pack.id.to_string(),
            file_name: String::new(),
            downloaded_bytes: total_all,
            total_bytes: total_all,
            done: true,
            status: format!("{} installed and verified", pack.name),
        },
    );

    Ok(())
}

pub fn delete_pack_files(models_dir: &Path, pack_id: &str) -> AppResult<()> {
    let pack = get_pack_spec(pack_id)
        .ok_or_else(|| AppError::NotFound(format!("Unknown model pack: {pack_id}")))?;

    // Only delete detector if no other installed pack relies on it
    let emb = embedder_path(models_dir, &pack);
    if emb.exists() {
        std::fs::remove_file(emb)?;
    }

    let det = detector_path(models_dir, &pack);
    let detector_shared = all_packs().iter().any(|other| {
        other.id != pack.id
            && other.detector.file_name == pack.detector.file_name
            && embedder_path(models_dir, other).is_file()
    });
    if !detector_shared && det.exists() {
        std::fs::remove_file(det)?;
    }
    Ok(())
}

async fn compute_file_sha256(path: &Path) -> AppResult<String> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || -> AppResult<String> {
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        std::io::copy(&mut file, &mut hasher)?;
        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|e| AppError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?
}
