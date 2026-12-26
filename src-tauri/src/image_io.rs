use crate::error::{AppError, AppResult};
use exif::{In, Tag};
use image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage};
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::{Path, PathBuf};

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff", "heic", "heif",
];

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

pub fn is_heic_ext(ext: &str) -> bool {
    let lower = ext.to_ascii_lowercase();
    lower == "heic" || lower == "heif"
}

pub struct ExifMeta {
    pub taken_at: Option<String>,
    pub orientation: u16,
}

pub fn read_exif_meta(path: &Path) -> ExifMeta {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(_) => {
            return ExifMeta {
                taken_at: None,
                orientation: 1,
            }
        }
    };
    let mut reader = BufReader::new(file);
    let exif = match exif::Reader::new().read_from_container(&mut reader) {
        Ok(e) => e,
        Err(_) => {
            return ExifMeta {
                taken_at: None,
                orientation: 1,
            }
        }
    };

    let orientation = exif
        .get_field(Tag::Orientation, In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .map(|v| v as u16)
        .unwrap_or(1);

    let taken_at = exif
        .get_field(Tag::DateTimeOriginal, In::PRIMARY)
        .or_else(|| exif.get_field(Tag::DateTimeDigitized, In::PRIMARY))
        .or_else(|| exif.get_field(Tag::DateTime, In::PRIMARY))
        .map(|f| normalize_exif_datetime(&f.display_value().to_string()));

    ExifMeta {
        taken_at,
        orientation,
    }
}

fn normalize_exif_datetime(raw: &str) -> String {
    // EXIF format is typically "YYYY-MM-DD HH:MM:SS" or "YYYY:MM:DD HH:MM:SS"
    let cleaned = raw.trim().trim_matches('"');
    if cleaned.len() >= 10 {
        let date = cleaned[..10].replace(':', "-");
        if cleaned.len() >= 19 {
            return format!("{date}T{}", &cleaned[11..19]);
        }
        return date;
    }
    cleaned.to_string()
}

pub fn apply_orientation(img: DynamicImage, orientation: u16) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

pub fn load_display_image(path: &Path) -> AppResult<(DynamicImage, ExifMeta)> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let meta = read_exif_meta(path);

    if is_heic_ext(&ext) {
        let bytes = std::fs::read(path)?;
        let mut limits = heif_oxide::Limits::default();
        limits.max_pixels = 64_000_000;
        let decoded = heif_oxide::decode_bytes_with(&bytes, &limits)
            .map_err(|e| AppError::Decode(format!("HEIC decode failed: {e}")))?;
        let rgba = decoded.to_rgba8();
        let img = RgbaImage::from_raw(decoded.width, decoded.height, rgba)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(|| AppError::Decode("HEIC pixel buffer size mismatch".into()))?;
        return Ok((img, meta));
    }

    let reader = image::ImageReader::open(path)?
        .with_guessed_format()
        .map_err(AppError::Io)?;
    let img = reader.decode()?;
    let oriented = apply_orientation(img, meta.orientation);
    Ok((oriented, meta))
}

pub fn encode_jpeg_bytes(img: &DynamicImage, quality: u8) -> AppResult<Vec<u8>> {
    let rgb = img.to_rgb8();
    let mut out = Cursor::new(Vec::new());
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    encoder.encode_image(&rgb)?;
    Ok(out.into_inner())
}

pub fn save_thumbnail(img: &DynamicImage, thumbs_dir: &Path, cache_key: &str) -> AppResult<PathBuf> {
    std::fs::create_dir_all(thumbs_dir)?;
    let bucket = &cache_key[..2.min(cache_key.len())];
    let dir = thumbs_dir.join(bucket);
    std::fs::create_dir_all(&dir)?;
    let out_path = dir.join(format!("{cache_key}.jpg"));

    let thumb = if img.width().max(img.height()) > 360 {
        img.resize(360, 360, FilterType::Triangle)
    } else {
        img.clone()
    };
    let bytes = encode_jpeg_bytes(&thumb, 82)?;
    std::fs::write(&out_path, bytes)?;
    Ok(out_path)
}

pub fn save_face_avatar(
    img: &DynamicImage,
    bbox_norm: (f32, f32, f32, f32),
    avatars_dir: &Path,
    face_id: i64,
) -> AppResult<PathBuf> {
    std::fs::create_dir_all(avatars_dir)?;
    let bucket = format!("{:02}", (face_id.unsigned_abs() % 100));
    let dir = avatars_dir.join(bucket);
    std::fs::create_dir_all(&dir)?;
    let out_path = dir.join(format!("{face_id}.jpg"));

    let iw = img.width() as f32;
    let ih = img.height() as f32;
    let (bx, by, bw, bh) = bbox_norm;
    let side = (bw * iw).max(bh * ih) * 1.45;
    let cx = (bx + bw * 0.5) * iw;
    let cy = (by + bh * 0.48) * ih;

    let x0 = (cx - side * 0.5).max(0.0).floor() as u32;
    let y0 = (cy - side * 0.5).max(0.0).floor() as u32;
    let x1 = (cx + side * 0.5).min(iw).ceil() as u32;
    let y1 = (cy + side * 0.5).min(ih).ceil() as u32;
    let cw = x1.saturating_sub(x0).max(1);
    let ch = y1.saturating_sub(y0).max(1);

    let cropped = img.crop_imm(x0, y0, cw, ch);
    let resized = cropped.resize_to_fill(160, 160, FilterType::Triangle);
    let bytes = encode_jpeg_bytes(&resized, 86)?;
    std::fs::write(&out_path, bytes)?;
    Ok(out_path)
}

pub fn read_image_bytes_for_lightbox(path: &Path, ext: &str) -> AppResult<(Vec<u8>, &'static str)> {
    let lower = ext.to_ascii_lowercase();
    if is_heic_ext(&lower) || lower == "tif" || lower == "tiff" {
        let (img, _) = load_display_image(path)?;
        let scaled = if img.width().max(img.height()) > 1920 {
            img.resize(1920, 1920, FilterType::Triangle)
        } else {
            img
        };
        return Ok((encode_jpeg_bytes(&scaled, 88)?, "image/jpeg"));
    }

    let bytes = std::fs::read(path)?;
    let mime = match lower.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => match image::guess_format(&bytes) {
            Ok(ImageFormat::Jpeg) => "image/jpeg",
            Ok(ImageFormat::Png) => "image/png",
            Ok(ImageFormat::WebP) => "image/webp",
            Ok(ImageFormat::Gif) => "image/gif",
            Ok(ImageFormat::Bmp) => "image/bmp",
            _ => "application/octet-stream",
        },
    };
    Ok((bytes, mime))
}

pub fn dir_size_bytes(dir: &Path) -> u64 {
    if !dir.exists() {
        return 0;
    }
    walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}
