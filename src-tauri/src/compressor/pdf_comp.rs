use crate::models::{build_output_path, CompressionOptions};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use lopdf::{Document, Object};
use std::fs;
use std::path::{Path, PathBuf};

/// Compress PDF files in pure Rust by:
/// 1. Re-encoding embedded JPEG (DCTDecode) image streams at lower quality / capped resolution.
/// 2. Pruning orphan objects.
/// 3. Flate-compressing uncompressed PDF streams.
pub fn compress_pdf(
    input_path: &Path,
    options: &CompressionOptions,
) -> Result<(PathBuf, u64), String> {
    let orig_size = fs::metadata(input_path)
        .map_err(|e| format!("Gagal membaca file PDF: {}", e))?
        .len();

    let output_path = build_output_path(input_path, None, options);
    let temp_path = output_path.with_extension("pdf_squish_tmp");

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder output: {}", e))?;
    }

    let mut doc =
        Document::load(input_path).map_err(|e| format!("Gagal memuat dokumen PDF: {}", e))?;

    let quality = options.effective_image_quality();
    let max_dim = options.effective_pdf_max_dim();

    for (_id, obj) in doc.objects.iter_mut() {
        if let Object::Stream(stream) = obj {
            let is_image = matches!(
                stream.dict.get(b"Subtype"),
                Ok(Object::Name(ref name)) if name == b"Image"
            );
            if !is_image {
                continue;
            }

            let is_jpeg = matches!(
                stream.dict.get(b"Filter"),
                Ok(Object::Name(ref filter)) if filter == b"DCTDecode"
            );
            if !is_jpeg || stream.content.len() < 4096 {
                continue;
            }

            if let Ok(img) = image::load_from_memory(&stream.content) {
                let processed = if img.width() > max_dim || img.height() > max_dim {
                    img.resize(max_dim, max_dim, FilterType::Lanczos3)
                } else {
                    img
                };

                let rgb = processed.to_rgb8();
                let mut reencoded = Vec::new();
                let mut encoder = JpegEncoder::new_with_quality(&mut reencoded, quality);
                if encoder.encode_image(&rgb).is_ok() && reencoded.len() < stream.content.len() {
                    stream.dict.set("Width", processed.width() as i64);
                    stream.dict.set("Height", processed.height() as i64);
                    stream.dict.set("Length", reencoded.len() as i64);
                    stream.content = reencoded;
                }
            }
        }
    }

    doc.prune_objects();
    doc.compress();
    doc.save(&temp_path)
        .map_err(|e| format!("Gagal menyimpan PDF hasil kompresi: {}", e))?;

    let new_size = fs::metadata(&temp_path).map(|m| m.len()).unwrap_or(orig_size);

    if new_size >= orig_size {
        let _ = fs::remove_file(&temp_path);
        if output_path != input_path {
            fs::copy(input_path, &output_path)
                .map_err(|e| format!("Gagal menyalin PDF: {}", e))?;
        }
        return Ok((output_path, orig_size));
    }

    if output_path.exists() {
        let _ = fs::remove_file(&output_path);
    }
    fs::rename(&temp_path, &output_path)
        .map_err(|e| format!("Gagal menyimpan file akhir: {}", e))?;

    Ok((output_path, new_size))
}
