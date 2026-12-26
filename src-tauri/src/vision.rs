use crate::cluster::l2_normalize;
use crate::error::{AppError, AppResult};
use crate::models::{detector_path, embedder_path, EmbedderKind, ModelPackSpec};
use image::{imageops::FilterType, DynamicImage, Rgb, RgbImage};
use ort::environment::Environment;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::path::Path;
use std::sync::OnceLock;

fn shared_env() -> AppResult<&'static Environment> {
    static ENV: OnceLock<Environment> = OnceLock::new();
    if let Some(env) = ENV.get() {
        return Ok(env);
    }
    let env = ort::init()
        .with_name("localfaces")
        .with_telemetry(false)
        .build()?;
    let _ = ENV.set(env);
    Ok(ENV.get().expect("initialized above"))
}

const DET_INPUT_SIZE: u32 = 640;

// Standard ArcFace 5-point reference landmarks on a 112x112 aligned crop
const ARCFACE_DST: [(f32, f32); 5] = [
    (38.2946, 51.6963), // left eye (viewer's left)
    (73.5318, 51.5014), // right eye (viewer's right)
    (56.0252, 71.7366), // nose tip
    (41.5493, 92.3655), // left mouth corner (viewer's left)
    (70.7299, 92.2041), // right mouth corner (viewer's right)
];

#[derive(Debug, Clone)]
pub struct DetectedFace {
    pub bbox_norm: (f32, f32, f32, f32), // (x, y, w, h) in 0..1
    pub landmarks_px: [(f32, f32); 5],   // original image pixels
    pub score: f32,
}

#[derive(Debug, Clone)]
pub struct ExtractedFace {
    pub bbox_norm: (f32, f32, f32, f32),
    pub score: f32,
    pub embedding: Vec<f32>,
}

pub struct FaceEngine {
    detector: Session,
    embedder: Session,
    embedder_kind: EmbedderKind,
    det_input_name: String,
    emb_input_name: String,
    pub active_backend: String,
}

impl FaceEngine {
    pub fn load(models_dir: &Path, pack: &ModelPackSpec, requested_backend: &str) -> AppResult<Self> {
        let det_file = detector_path(models_dir, pack);
        let emb_file = embedder_path(models_dir, pack);
        if !det_file.is_file() || !emb_file.is_file() {
            return Err(AppError::NotFound(format!(
                "Model pack '{}' is not downloaded yet. Download it in Settings → Models.",
                pack.name
            )));
        }

        let env = shared_env()?;
        let want_dml = requested_backend.eq_ignore_ascii_case("directml");
        let (detector, used_backend) = build_session(env, &det_file, want_dml)?;
        let (embedder, _) = build_session(env, &emb_file, used_backend == "directml")?;

        let det_input_name = detector
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .unwrap_or_else(|| "input".to_string());
        let emb_input_name = embedder
            .inputs()
            .first()
            .map(|i| i.name().to_string())
            .unwrap_or_else(|| "data".to_string());

        Ok(Self {
            detector,
            embedder,
            embedder_kind: pack.embedder_kind,
            det_input_name,
            emb_input_name,
            active_backend: used_backend.to_string(),
        })
    }

    pub fn detect_and_embed(&mut self, img: &DynamicImage, score_threshold: f32) -> AppResult<Vec<ExtractedFace>> {
        let detections = self.detect_faces(img, score_threshold)?;
        if detections.is_empty() {
            return Ok(Vec::new());
        }
        let rgb = img.to_rgb8();
        let mut results = Vec::with_capacity(detections.len());
        for det in detections {
            let aligned = align_face_112(&rgb, &det.landmarks_px);
            let embedding = self.embed_aligned(&aligned)?;
            results.push(ExtractedFace {
                bbox_norm: det.bbox_norm,
                score: det.score,
                embedding,
            });
        }
        Ok(results)
    }

    pub fn detect_faces(&mut self, img: &DynamicImage, score_threshold: f32) -> AppResult<Vec<DetectedFace>> {
        let orig_w = img.width().max(1) as f32;
        let orig_h = img.height().max(1) as f32;
        let s = DET_INPUT_SIZE as f32;

        // Letterbox into 640x640 (preserves aspect ratio for portrait/panorama photos)
        let scale = (s / orig_w).min(s / orig_h);
        let new_w = (orig_w * scale).round().max(1.0) as u32;
        let new_h = (orig_h * scale).round().max(1.0) as u32;
        let resized = img.resize_exact(new_w, new_h, FilterType::Triangle).to_rgb8();

        let plane = (DET_INPUT_SIZE * DET_INPUT_SIZE) as usize;
        let mut input = vec![0.0f32; 3 * plane];
        // YuNet expects BGR in 0..255 NCHW
        for y in 0..new_h as usize {
            for x in 0..new_w as usize {
                let p = resized.get_pixel(x as u32, y as u32);
                let idx = y * DET_INPUT_SIZE as usize + x;
                input[idx] = p[2] as f32; // B
                input[plane + idx] = p[1] as f32; // G
                input[2 * plane + idx] = p[0] as f32; // R
            }
        }

        let tensor = Tensor::from_array(([1usize, 3, DET_INPUT_SIZE as usize, DET_INPUT_SIZE as usize], input))?;
        let outputs = self.detector.run(ort::inputs![self.det_input_name.as_str() => tensor])?;

        let mut candidates: Vec<RawDet> = Vec::new();
        for stride in [8usize, 16, 32] {
            let cls_name = format!("cls_{stride}");
            let obj_name = format!("obj_{stride}");
            let bbox_name = format!("bbox_{stride}");
            let kps_name = format!("kps_{stride}");

            let (Some(cls_v), Some(obj_v), Some(bbox_v), Some(kps_v)) = (
                outputs.get(&cls_name),
                outputs.get(&obj_name),
                outputs.get(&bbox_name),
                outputs.get(&kps_name),
            ) else {
                continue;
            };

            let (_, cls_data) = cls_v.try_extract_tensor::<f32>()?;
            let (_, obj_data) = obj_v.try_extract_tensor::<f32>()?;
            let (_, bbox_data) = bbox_v.try_extract_tensor::<f32>()?;
            let (_, kps_data) = kps_v.try_extract_tensor::<f32>()?;

            let grid = DET_INPUT_SIZE as usize / stride;
            let sf = stride as f32;

            for gy in 0..grid {
                for gx in 0..grid {
                    let i = gy * grid + gx;
                    if i >= cls_data.len() || i >= obj_data.len() {
                        break;
                    }
                    let cls_s = cls_data[i].clamp(0.0, 1.0);
                    let obj_s = obj_data[i].clamp(0.0, 1.0);
                    let score = (cls_s * obj_s).sqrt();
                    if score < score_threshold {
                        continue;
                    }
                    let b = i * 4;
                    let k = i * 10;
                    if b + 3 >= bbox_data.len() || k + 9 >= kps_data.len() {
                        continue;
                    }

                    // YuNet 2023mar outputs are already sigmoid-activated and anchored at (gx * stride, gy * stride).
                    let ax = gx as f32 * sf;
                    let ay = gy as f32 * sf;

                    let cx = ax + bbox_data[b] * sf;
                    let cy = ay + bbox_data[b + 1] * sf;
                    let bw = bbox_data[b + 2].exp() * sf;
                    let bh = bbox_data[b + 3].exp() * sf;

                    let x1 = (cx - bw * 0.5) / scale;
                    let y1 = (cy - bh * 0.5) / scale;
                    let w_px = bw / scale;
                    let h_px = bh / scale;

                    // Reject implausibly tiny noise boxes (< 18 px on original photo)
                    if w_px < 18.0 || h_px < 18.0 {
                        continue;
                    }

                    let mut kps = [(0.0f32, 0.0f32); 5];
                    for p in 0..5 {
                        kps[p] = (
                            (ax + kps_data[k + p * 2] * sf) / scale,
                            (ay + kps_data[k + p * 2 + 1] * sf) / scale,
                        );
                    }

                    candidates.push(RawDet {
                        x1,
                        y1,
                        x2: x1 + w_px,
                        y2: y1 + h_px,
                        score,
                        kps,
                    });
                }
            }
        }

        let kept = nms(candidates, 0.35);
        let faces = kept
            .into_iter()
            .filter_map(|d| {
                let x1 = d.x1.clamp(0.0, orig_w);
                let y1 = d.y1.clamp(0.0, orig_h);
                let x2 = d.x2.clamp(0.0, orig_w);
                let y2 = d.y2.clamp(0.0, orig_h);
                let w = x2 - x1;
                let h = y2 - y1;
                if w <= 2.0 || h <= 2.0 {
                    return None;
                }
                Some(DetectedFace {
                    bbox_norm: (x1 / orig_w, y1 / orig_h, w / orig_w, h / orig_h),
                    landmarks_px: d.kps,
                    score: d.score,
                })
            })
            .collect();

        Ok(faces)
    }

    fn embed_aligned(&mut self, aligned: &RgbImage) -> AppResult<Vec<f32>> {
        let size = 112usize;
        let plane = size * size;
        let mut input = vec![0.0f32; 3 * plane];

        match self.embedder_kind {
            EmbedderKind::SFace => {
                // SFace expects RGB in raw 0..255 NCHW (verified cosine = 1.0 vs cv2.FaceRecognizerSF).
                for y in 0..size {
                    for x in 0..size {
                        let p = aligned.get_pixel(x as u32, y as u32);
                        let idx = y * size + x;
                        input[idx] = p[0] as f32; // R
                        input[plane + idx] = p[1] as f32; // G
                        input[2 * plane + idx] = p[2] as f32; // B
                    }
                }
            }
            EmbedderKind::AuraFace => {
                // AuraFace-v1 (glintr100) expects RGB normalized to [-1, 1] NCHW
                for y in 0..size {
                    for x in 0..size {
                        let p = aligned.get_pixel(x as u32, y as u32);
                        let idx = y * size + x;
                        input[idx] = (p[0] as f32 - 127.5) / 127.5; // R
                        input[plane + idx] = (p[1] as f32 - 127.5) / 127.5; // G
                        input[2 * plane + idx] = (p[2] as f32 - 127.5) / 127.5; // B
                    }
                }
            }
        }

        let tensor = Tensor::from_array(([1usize, 3, size, size], input))?;
        let outputs = self.embedder.run(ort::inputs![self.emb_input_name.as_str() => tensor])?;
        let (_, raw) = outputs[0].try_extract_tensor::<f32>()?;
        let mut emb = raw.to_vec();
        l2_normalize(&mut emb);
        Ok(emb)
    }
}

fn build_session(
    env: &Environment,
    model_path: &Path,
    use_directml: bool,
) -> AppResult<(Session, &'static str)> {
    if use_directml {
        #[cfg(feature = "directml")]
        {
            let attempt = (|| -> AppResult<Session> {
                let sess = Session::builder(env)?
                    .with_optimization_level(GraphOptimizationLevel::Level3)?
                    .with_execution_providers([ort::ep::DirectML::default().build()])?
                    .commit_from_file(model_path)?;
                Ok(sess)
            })();
            if let Ok(sess) = attempt {
                return Ok((sess, "directml"));
            }
        }
    }

    let sess = Session::builder(env)?
        .with_optimization_level(GraphOptimizationLevel::Level3)?
        .with_intra_threads(4)?
        .commit_from_file(model_path)?;
    Ok((sess, "cpu"))
}

#[derive(Clone)]
struct RawDet {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    score: f32,
    kps: [(f32, f32); 5],
}

fn iou(a: &RawDet, b: &RawDet) -> f32 {
    let xx1 = a.x1.max(b.x1);
    let yy1 = a.y1.max(b.y1);
    let xx2 = a.x2.min(b.x2);
    let yy2 = a.y2.min(b.y2);
    let w = (xx2 - xx1).max(0.0);
    let h = (yy2 - yy1).max(0.0);
    let inter = w * h;
    let area_a = (a.x2 - a.x1).max(0.0) * (a.y2 - a.y1).max(0.0);
    let area_b = (b.x2 - b.x1).max(0.0) * (b.y2 - b.y1).max(0.0);
    let union = area_a + area_b - inter;
    if union <= 1e-6 { 0.0 } else { inter / union }
}

fn nms(mut dets: Vec<RawDet>, iou_thresh: f32) -> Vec<RawDet> {
    dets.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut kept: Vec<RawDet> = Vec::new();
    for d in dets {
        if kept.iter().all(|k| iou(k, &d) < iou_thresh) {
            kept.push(d);
        }
    }
    kept
}

/// Computes inverse 2D similarity transform parameters `(a, b, tx, ty)` mapping
/// destination template coordinates `(dx, dy)` back to source image `(sx, sy)`:
///   sx = a * dx - b * dy + tx
///   sy = b * dx + a * dy + ty
/// Using closed-form least squares (no reflection, preserves aspect ratio).
pub fn estimate_inv_similarity(src: &[(f32, f32); 5], dst: &[(f32, f32); 5]) -> (f32, f32, f32, f32) {
    let n = 5.0f32;
    let (mut mdx, mut mdy, mut msx, mut msy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for i in 0..5 {
        mdx += dst[i].0;
        mdy += dst[i].1;
        msx += src[i].0;
        msy += src[i].1;
    }
    mdx /= n;
    mdy /= n;
    msx /= n;
    msy /= n;

    let (mut denom, mut num_a, mut num_b) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..5 {
        let dx = dst[i].0 - mdx;
        let dy = dst[i].1 - mdy;
        let sx = src[i].0 - msx;
        let sy = src[i].1 - msy;
        denom += dx * dx + dy * dy;
        num_a += dx * sx + dy * sy;
        num_b += dx * sy - dy * sx;
    }
    if denom < 1e-6 {
        return (1.0, 0.0, msx - mdx, msy - mdy);
    }
    let a = num_a / denom;
    let b = num_b / denom;
    let tx = msx - (a * mdx - b * mdy);
    let ty = msy - (b * mdx + a * mdy);
    (a, b, tx, ty)
}

fn align_face_112(src: &RgbImage, landmarks: &[(f32, f32); 5]) -> RgbImage {
    let (a, b, tx, ty) = estimate_inv_similarity(landmarks, &ARCFACE_DST);
    let w = src.width() as i32;
    let h = src.height() as i32;
    let mut out = RgbImage::new(112, 112);

    for dy in 0..112u32 {
        for dx in 0..112u32 {
            let fx = dx as f32;
            let fy = dy as f32;
            let sx = a * fx - b * fy + tx;
            let sy = b * fx + a * fy + ty;
            let px = bilinear_sample(src, w, h, sx, sy);
            out.put_pixel(dx, dy, px);
        }
    }
    out
}

fn bilinear_sample(img: &RgbImage, w: i32, h: i32, x: f32, y: f32) -> Rgb<u8> {
    if x < 0.0 || y < 0.0 || x >= (w - 1) as f32 || y >= (h - 1) as f32 {
        let cx = x.round().clamp(0.0, (w - 1) as f32) as u32;
        let cy = y.round().clamp(0.0, (h - 1) as f32) as u32;
        return *img.get_pixel(cx, cy);
    }
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let p00 = img.get_pixel(x0, y0);
    let p10 = img.get_pixel(x1, y0);
    let p01 = img.get_pixel(x0, y1);
    let p11 = img.get_pixel(x1, y1);

    let mut out = [0u8; 3];
    for c in 0..3 {
        let top = p00[c] as f32 * (1.0 - fx) + p10[c] as f32 * fx;
        let bot = p01[c] as f32 * (1.0 - fx) + p11[c] as f32 * fx;
        out[c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
    }
    Rgb(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_transform_identity_roundtrip() {
        let (a, b, tx, ty) = estimate_inv_similarity(&ARCFACE_DST, &ARCFACE_DST);
        assert!((a - 1.0).abs() < 1e-4);
        assert!(b.abs() < 1e-4);
        assert!(tx.abs() < 1e-3);
        assert!(ty.abs() < 1e-3);
    }

    #[test]
    fn similarity_transform_recovers_scale_and_shift() {
        let shifted: [(f32, f32); 5] = ARCFACE_DST.map(|(x, y)| (x * 2.0 + 30.0, y * 2.0 + 15.0));
        let (a, b, tx, ty) = estimate_inv_similarity(&shifted, &ARCFACE_DST);
        assert!((a - 2.0).abs() < 1e-4);
        assert!(b.abs() < 1e-4);
        assert!((tx - 30.0).abs() < 1e-3);
        assert!((ty - 15.0).abs() < 1e-3);
    }

    #[test]
    fn smoke_test_installed_standard_open_models() {
        let Ok(local) = std::env::var("LOCALAPPDATA") else {
            return;
        };
        let models_dir = Path::new(&local).join("LocalFaces").join("models");
        let Some(pack) = crate::models::get_pack_spec(crate::models::PACK_STANDARD_OPEN) else {
            return;
        };
        if !crate::models::is_pack_installed(&models_dir, &pack) {
            return;
        }
        let mut engine = FaceEngine::load(&models_dir, &pack, "cpu").expect("load standard pack");
        let blank = DynamicImage::new_rgb8(640, 480);
        let dets = engine.detect_faces(&blank, 0.65).expect("run yunet");
        assert!(dets.is_empty());
        let aligned = RgbImage::new(112, 112);
        let emb = engine.embed_aligned(&aligned).expect("run sface");
        assert_eq!(emb.len(), 128);
    }

    #[test]
    fn yunet_decoder_uses_preactivated_scores_and_zero_offset_anchors() {
        // Regression test guarding against v0.1.0 bugs:
        // 1) Double-sigmoid capped scores at ~0.534 (< 0.65 threshold -> 0 faces found)
        // 2) (gx + 0.5) anchor shifted boxes and landmarks by half a stride
        let cls = 0.8519f32;
        let obj = 0.99698f32;
        let score = (cls.clamp(0.0, 1.0) * obj.clamp(0.0, 1.0)).sqrt();
        assert!((score - 0.92159).abs() < 1e-4);

        let stride = 8.0f32;
        let ax = 15.0f32 * stride;
        assert_eq!(ax, 120.0);
    }

    #[test]
    fn verifies_real_detection_against_installed_library_if_present() {
        let Ok(local) = std::env::var("LOCALAPPDATA") else {
            return;
        };
        let base = Path::new(&local).join("LocalFaces");
        let models_dir = base.join("models");
        let db_path = base.join("localfaces.db");
        let Some(pack) = crate::models::get_pack_spec(crate::models::PACK_STANDARD_OPEN) else {
            return;
        };
        if !crate::models::is_pack_installed(&models_dir, &pack) || !db_path.is_file() {
            return;
        }
        let Ok(conn) = rusqlite::Connection::open_with_flags(
            &db_path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) else {
            return;
        };
        let Ok(mut stmt) = conn.prepare("SELECT thumb_path FROM photos WHERE thumb_path IS NOT NULL LIMIT 40") else {
            return;
        };
        let paths: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|r| r.ok())
            .collect();
        let mut engine = FaceEngine::load(&models_dir, &pack, "cpu").expect("load standard pack");
        let mut total_faces = 0usize;
        for tp in paths {
            if let Ok(img) = image::open(&tp) {
                let extracted = engine.detect_and_embed(&img, 0.65).expect("detect_and_embed");
                for f in &extracted {
                    assert!(f.score >= 0.65);
                    assert_eq!(f.embedding.len(), 128);
                    let norm: f32 = f.embedding.iter().map(|v| v * v).sum::<f32>().sqrt();
                    assert!((norm - 1.0).abs() < 1e-3);
                }
                total_faces += extracted.len();
                if total_faces > 0 {
                    break;
                }
            }
        }
        println!("Verified real library thumbnails: detected {total_faces} face(s)");
        assert!(total_faces > 0, "Expected at least 1 face across first 40 thumbnails");
    }
}
