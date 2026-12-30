mod compressor;
mod models;

use compressor::ffmpeg;
use compressor::image_comp::compress_image;
use compressor::office_comp::compress_office_or_zip;
use compressor::pdf_comp::compress_pdf;
use models::{
    CompressTask, CompressionOptions, CompressionResult, FfmpegStatus, FileCategory, FileInfo,
    FileProgressEvent,
};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

#[tauri::command]
fn inspect_files(paths: Vec<String>) -> Result<Vec<FileInfo>, String> {
    let mut results = Vec::new();
    for p in paths {
        let path = PathBuf::from(&p);
        if !path.is_file() {
            continue;
        }
        let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let category = FileCategory::from_extension(&extension);
        results.push(FileInfo {
            path: p,
            name,
            extension,
            category,
            size_bytes,
        });
    }
    Ok(results)
}

#[tauri::command]
fn get_ffmpeg_status(app: AppHandle) -> Result<FfmpegStatus, String> {
    Ok(ffmpeg::resolve_ffmpeg(&app))
}

#[tauri::command]
async fn download_ffmpeg(app: AppHandle) -> Result<FfmpegStatus, String> {
    ffmpeg::download_ffmpeg(&app).await
}

#[tauri::command]
async fn compress_files(
    app: AppHandle,
    files: Vec<CompressTask>,
    options: CompressionOptions,
) -> Result<Vec<CompressionResult>, String> {
    let mut results = Vec::with_capacity(files.len());

    for task in files {
        let start = Instant::now();
        let input_path = PathBuf::from(&task.path);
        let orig_size = fs::metadata(&input_path).map(|m| m.len()).unwrap_or(0);
        let ext = input_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let category = FileCategory::from_extension(&ext);

        let _ = app.emit(
            "compression-progress",
            FileProgressEvent {
                id: task.id.clone(),
                percent: 10.0,
                stage: "Memproses...".to_string(),
            },
        );

        let outcome: Result<(PathBuf, u64), String> = match category {
            FileCategory::Image => {
                let p = input_path.clone();
                let o = options.clone();
                tokio::task::spawn_blocking(move || compress_image(&p, &o))
                    .await
                    .map_err(|e| format!("Task gagal: {}", e))?
            }
            FileCategory::Pdf => {
                let p = input_path.clone();
                let o = options.clone();
                tokio::task::spawn_blocking(move || compress_pdf(&p, &o))
                    .await
                    .map_err(|e| format!("Task gagal: {}", e))?
            }
            FileCategory::Office | FileCategory::Archive => {
                let p = input_path.clone();
                let o = options.clone();
                tokio::task::spawn_blocking(move || compress_office_or_zip(&p, &o))
                    .await
                    .map_err(|e| format!("Task gagal: {}", e))?
            }
            FileCategory::Video => {
                ffmpeg::compress_video(&app, &task.id, &input_path, &options).await
            }
            FileCategory::Unsupported => Err(format!("Format .{} belum didukung.", ext)),
        };

        let duration_ms = start.elapsed().as_millis();

        match outcome {
            Ok((out_path, new_size)) => {
                let saved_bytes = orig_size as i64 - new_size as i64;
                let saved_percent = if orig_size > 0 {
                    (saved_bytes as f64 / orig_size as f64) * 100.0
                } else {
                    0.0
                };

                let _ = app.emit(
                    "compression-progress",
                    FileProgressEvent {
                        id: task.id.clone(),
                        percent: 100.0,
                        stage: "Selesai".to_string(),
                    },
                );

                results.push(CompressionResult {
                    id: task.id,
                    input_path: task.path,
                    output_path: out_path.to_string_lossy().to_string(),
                    original_size: orig_size,
                    compressed_size: new_size,
                    saved_bytes,
                    saved_percent,
                    status: "done".to_string(),
                    error: None,
                    duration_ms,
                });
            }
            Err(err) => {
                let _ = app.emit(
                    "compression-progress",
                    FileProgressEvent {
                        id: task.id.clone(),
                        percent: 0.0,
                        stage: "Gagal".to_string(),
                    },
                );

                results.push(CompressionResult {
                    id: task.id,
                    input_path: task.path,
                    output_path: String::new(),
                    original_size: orig_size,
                    compressed_size: orig_size,
                    saved_bytes: 0,
                    saved_percent: 0.0,
                    status: "error".to_string(),
                    error: Some(err),
                    duration_ms,
                });
            }
        }
    }

    Ok(results)
}

#[tauri::command]
fn open_in_folder(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", p.display()))
            .spawn()
            .map_err(|e| format!("Gagal membuka Explorer: {}", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(&p)
            .spawn()
            .map_err(|e| format!("Gagal membuka Finder: {}", e))?;
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(parent) = p.parent() {
            std::process::Command::new("xdg-open")
                .arg(parent)
                .spawn()
                .map_err(|e| format!("Gagal membuka folder: {}", e))?;
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            inspect_files,
            get_ffmpeg_status,
            download_ffmpeg,
            compress_files,
            open_in_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running Squish");
}
