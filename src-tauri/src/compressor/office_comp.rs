use crate::compressor::image_comp::compress_image_bytes;
use crate::models::{build_output_path, CompressionOptions};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Compress Office documents (DOCX, PPTX, XLSX, ODT, ODP, ODS) and ZIP archives
/// by optimizing embedded media images and repacking with level-9 deflate compression.
pub fn compress_office_or_zip(
    input_path: &Path,
    options: &CompressionOptions,
) -> Result<(PathBuf, u64), String> {
    let orig_size = fs::metadata(input_path)
        .map_err(|e| format!("Gagal membaca metadata file: {}", e))?
        .len();

    let output_path = build_output_path(input_path, None, options);
    let temp_path = output_path.with_extension("squish_tmp");

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder output: {}", e))?;
    }

    let in_file = File::open(input_path).map_err(|e| format!("Gagal membuka arsip: {}", e))?;
    let mut archive =
        ZipArchive::new(in_file).map_err(|e| format!("File dokumen/arsip tidak valid: {}", e))?;

    let out_file =
        File::create(&temp_path).map_err(|e| format!("Gagal membuat file sementara: {}", e))?;
    let mut writer = ZipWriter::new(out_file);

    let quality = options.effective_image_quality();
    let max_dim = options.effective_max_dimension().or(Some(1920));

    let zip_opts = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(9));

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Gagal membaca isi dokumen: {}", e))?;
        let name = entry.name().to_string();

        if entry.is_dir() {
            writer
                .add_directory(name, zip_opts)
                .map_err(|e| format!("Gagal menulis direktori arsip: {}", e))?;
            continue;
        }

        let mut data = Vec::with_capacity(entry.size() as usize);
        entry
            .read_to_end(&mut data)
            .map_err(|e| format!("Gagal membaca entry {}: {}", name, e))?;

        let lower = name.to_lowercase();
        let final_data = if let Some(ext) = detect_compressible_image_ext(&lower) {
            compress_image_bytes(&data, ext, quality, max_dim).unwrap_or(data)
        } else {
            data
        };

        writer
            .start_file(name, zip_opts)
            .map_err(|e| format!("Gagal menulis entry arsip: {}", e))?;
        writer
            .write_all(&final_data)
            .map_err(|e| format!("Gagal menulis data arsip: {}", e))?;
    }

    writer
        .finish()
        .map_err(|e| format!("Gagal menyelesaikan arsip: {}", e))?;

    let new_size = fs::metadata(&temp_path).map(|m| m.len()).unwrap_or(orig_size);

    if new_size >= orig_size {
        let _ = fs::remove_file(&temp_path);
        if output_path != input_path {
            fs::copy(input_path, &output_path)
                .map_err(|e| format!("Gagal menyalin file: {}", e))?;
        }
        return Ok((output_path, orig_size));
    }

    if output_path.exists() {
        let _ = fs::remove_file(&output_path);
    }
    fs::rename(&temp_path, &output_path)
        .map_err(|e| format!("Gagal memindahkan hasil kompresi: {}", e))?;

    Ok((output_path, new_size))
}

fn detect_compressible_image_ext(path_lower: &str) -> Option<&'static str> {
    if path_lower.ends_with(".jpg") || path_lower.ends_with(".jpeg") {
        Some("jpg")
    } else if path_lower.ends_with(".png") {
        Some("png")
    } else {
        None
    }
}
