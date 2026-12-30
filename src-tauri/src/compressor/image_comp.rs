use crate::models::{build_output_path, CompressionOptions};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

/// Compress an image file in pure Rust (JPEG, PNG, WebP, BMP, TIFF, GIF).
pub fn compress_image(
    input_path: &Path,
    options: &CompressionOptions,
) -> Result<(PathBuf, u64), String> {
    let orig_bytes = fs::read(input_path).map_err(|e| format!("Gagal membaca file: {}", e))?;
    let orig_ext = input_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("jpg")
        .to_lowercase();

    let target_ext = match options.convert_image_to.as_deref() {
        Some("jpg") | Some("jpeg") => "jpg".to_string(),
        Some("png") => "png".to_string(),
        Some("webp") => "webp".to_string(),
        _ => match orig_ext.as_str() {
            "bmp" | "tif" | "tiff" => "jpg".to_string(),
            other => other.to_string(),
        },
    };

    let quality = options.effective_image_quality();
    let max_dim = options.effective_max_dimension();

    let img = image::load_from_memory(&orig_bytes)
        .map_err(|e| format!("Format gambar tidak didukung atau rusak: {}", e))?;

    let resized = maybe_resize(img, max_dim);
    let encoded = encode_image(&resized, &target_ext, quality)?;

    let keeping_same_format =
        (orig_ext == target_ext) || (orig_ext == "jpeg" && target_ext == "jpg");

    let final_bytes = if keeping_same_format && encoded.len() >= orig_bytes.len() {
        orig_bytes
    } else {
        encoded
    };

    let new_ext = if keeping_same_format {
        None
    } else {
        Some(target_ext.as_str())
    };
    let output_path = build_output_path(input_path, new_ext, options);

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder output: {}", e))?;
    }

    fs::write(&output_path, &final_bytes)
        .map_err(|e| format!("Gagal menyimpan hasil kompresi: {}", e))?;

    Ok((output_path, final_bytes.len() as u64))
}

/// Compress raw image bytes (used by Office & PDF embedded image compressors).
pub fn compress_image_bytes(
    bytes: &[u8],
    ext: &str,
    quality: u8,
    max_dim: Option<u32>,
) -> Option<Vec<u8>> {
    let ext_lower = ext.to_lowercase();
    let img = image::load_from_memory(bytes).ok()?;
    let resized = maybe_resize(img, max_dim);
    let encoded = encode_image(&resized, &ext_lower, quality).ok()?;
    if encoded.len() < bytes.len() {
        Some(encoded)
    } else {
        None
    }
}

fn maybe_resize(img: DynamicImage, max_dim: Option<u32>) -> DynamicImage {
    if let Some(limit) = max_dim {
        if img.width() > limit || img.height() > limit {
            return img.resize(limit, limit, FilterType::Lanczos3);
        }
    }
    img
}

fn encode_image(img: &DynamicImage, ext: &str, quality: u8) -> Result<Vec<u8>, String> {
    match ext {
        "jpg" | "jpeg" => {
            let mut buf = Vec::new();
            let rgb = img.to_rgb8();
            let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality);
            encoder
                .encode_image(&rgb)
                .map_err(|e| format!("Gagal encode JPEG: {}", e))?;
            Ok(buf)
        }
        "png" => {
            let mut raw_png = Vec::new();
            img.write_to(&mut Cursor::new(&mut raw_png), ImageFormat::Png)
                .map_err(|e| format!("Gagal encode PNG: {}", e))?;

            let level = if quality <= 60 { 4 } else { 3 };
            let mut opts = oxipng::Options::from_preset(level);
            opts.strip = oxipng::StripChunks::Safe;
            match oxipng::optimize_from_memory(&raw_png, &opts) {
                Ok(optimized) if optimized.len() < raw_png.len() => Ok(optimized),
                _ => Ok(raw_png),
            }
        }
        "webp" => {
            let mut buf = Vec::new();
            img.write_to(&mut Cursor::new(&mut buf), ImageFormat::WebP)
                .map_err(|e| format!("Gagal encode WebP: {}", e))?;
            Ok(buf)
        }
        "gif" => {
            let mut buf = Vec::new();
            img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Gif)
                .map_err(|e| format!("Gagal encode GIF: {}", e))?;
            Ok(buf)
        }
        _ => {
            let mut buf = Vec::new();
            let rgb = img.to_rgb8();
            let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality);
            encoder
                .encode_image(&rgb)
                .map_err(|e| format!("Gagal encode gambar: {}", e))?;
            Ok(buf)
        }
    }
}
