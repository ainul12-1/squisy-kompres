use crate::models::{
    build_output_path, CompressionOptions, FfmpegDownloadProgress, FfmpegStatus, FileProgressEvent,
};
use futures_util::StreamExt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const FFMPEG_WIN_URL: &str =
    "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";

pub fn local_bin_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Tidak dapat menemukan AppData: {}", e))?
        .join("bin");
    Ok(dir)
}

pub fn ffmpeg_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

pub fn resolve_ffmpeg(app: &AppHandle) -> FfmpegStatus {
    // 1. Check app-local downloaded binary first
    if let Ok(bin_dir) = local_bin_dir(app) {
        let local_path = bin_dir.join(ffmpeg_binary_name());
        if local_path.exists() {
            return FfmpegStatus {
                installed: true,
                path: Some(local_path.to_string_lossy().to_string()),
                source: "local".to_string(),
            };
        }
    }

    // 2. Check system PATH
    let mut cmd = std::process::Command::new(ffmpeg_binary_name());
    cmd.arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    if let Ok(status) = cmd.status() {
        if status.success() {
            return FfmpegStatus {
                installed: true,
                path: Some(ffmpeg_binary_name().to_string()),
                source: "system".to_string(),
            };
        }
    }

    FfmpegStatus {
        installed: false,
        path: None,
        source: "none".to_string(),
    }
}

/// Download FFmpeg on-demand into `<app_data_dir>/bin/` with live progress events.
pub async fn download_ffmpeg(app: &AppHandle) -> Result<FfmpegStatus, String> {
    let existing = resolve_ffmpeg(app);
    if existing.installed {
        return Ok(existing);
    }

    let bin_dir = local_bin_dir(app)?;
    fs::create_dir_all(&bin_dir).map_err(|e| format!("Gagal membuat folder bin: {}", e))?;

    let _ = app.emit(
        "ffmpeg-download-progress",
        FfmpegDownloadProgress {
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0.0,
            stage: "Menghubungi server FFmpeg...".to_string(),
        },
    );

    let client = reqwest::Client::builder()
        .user_agent("Squish-Compressor/1.0")
        .build()
        .map_err(|e| format!("Gagal inisialisasi HTTP client: {}", e))?;

    let resp = client
        .get(FFMPEG_WIN_URL)
        .send()
        .await
        .map_err(|e| format!("Gagal mengunduh FFmpeg (cek koneksi internet): {}", e))?
        .error_for_status()
        .map_err(|e| format!("Server FFmpeg mengembalikan error: {}", e))?;

    let total_bytes = resp.content_length().unwrap_or(0);
    let zip_path = bin_dir.join("ffmpeg_download.zip");
    let mut file =
        File::create(&zip_path).map_err(|e| format!("Gagal membuat file sementara: {}", e))?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    let mut last_emit_pct: f64 = -1.0;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Unduhan terputus: {}", e))?;
        file.write_all(&chunk)
            .map_err(|e| format!("Gagal menulis file: {}", e))?;
        downloaded += chunk.len() as u64;

        let pct = if total_bytes > 0 {
            (downloaded as f64 / total_bytes as f64) * 85.0
        } else {
            0.0
        };

        if (pct - last_emit_pct).abs() >= 1.0 || downloaded == total_bytes {
            last_emit_pct = pct;
            let _ = app.emit(
                "ffmpeg-download-progress",
                FfmpegDownloadProgress {
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: pct,
                    stage: "Mengunduh mesin video (FFmpeg)...".to_string(),
                },
            );
        }
    }
    drop(file);

    let _ = app.emit(
        "ffmpeg-download-progress",
        FfmpegDownloadProgress {
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 90.0,
            stage: "Mengekstrak FFmpeg...".to_string(),
        },
    );

    // Extract only ffmpeg.exe (and ffprobe.exe if present) on a blocking thread
    let zip_path_clone = zip_path.clone();
    let bin_dir_clone = bin_dir.clone();
    tokio::task::spawn_blocking(move || extract_ffmpeg_binaries(&zip_path_clone, &bin_dir_clone))
        .await
        .map_err(|e| format!("Gagal mengekstrak FFmpeg: {}", e))??;

    let _ = fs::remove_file(&zip_path);

    let _ = app.emit(
        "ffmpeg-download-progress",
        FfmpegDownloadProgress {
            downloaded_bytes: total_bytes,
            total_bytes,
            percent: 100.0,
            stage: "FFmpeg siap digunakan!".to_string(),
        },
    );

    Ok(resolve_ffmpeg(app))
}

fn extract_ffmpeg_binaries(zip_path: &Path, bin_dir: &Path) -> Result<(), String> {
    let f = File::open(zip_path).map_err(|e| format!("Gagal membuka arsip FFmpeg: {}", e))?;
    let mut archive =
        zip::ZipArchive::new(f).map_err(|e| format!("Arsip FFmpeg rusak: {}", e))?;

    let mut extracted_ffmpeg = false;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Gagal membaca isi arsip: {}", e))?;
        let name = entry.name().to_string();

        if name.ends_with("/bin/ffmpeg.exe") || name.ends_with("/bin/ffprobe.exe") {
            let file_name = Path::new(&name)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("ffmpeg.exe");
            let dest = bin_dir.join(file_name);
            let mut out = File::create(&dest)
                .map_err(|e| format!("Gagal membuat {}: {}", file_name, e))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Gagal menyalin {}: {}", file_name, e))?;
            if file_name == "ffmpeg.exe" {
                extracted_ffmpeg = true;
            }
        }
    }

    if !extracted_ffmpeg {
        return Err("Binary ffmpeg.exe tidak ditemukan di dalam arsip.".to_string());
    }

    Ok(())
}

/// Compress a video using FFmpeg (auto-downloads FFmpeg first if missing).
pub async fn compress_video(
    app: &AppHandle,
    task_id: &str,
    input_path: &Path,
    options: &CompressionOptions,
) -> Result<(PathBuf, u64), String> {
    let status = download_ffmpeg(app).await?;
    let ffmpeg_exe = status
        .path
        .ok_or_else(|| "FFmpeg tidak tersedia.".to_string())?;

    let target_fmt = match options.video_format.as_deref() {
        Some("mkv") => "mkv",
        Some("webm") => "webm",
        Some("mov") => "mov",
        _ => "mp4",
    };

    let output_path = build_output_path(input_path, Some(target_fmt), options);
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Gagal membuat folder output: {}", e))?;
    }

    let temp_output = if output_path == input_path {
        output_path.with_extension(format!("squish_tmp.{}", target_fmt))
    } else {
        output_path.clone()
    };

    let crf = options.effective_video_crf().to_string();
    let res = options.effective_video_resolution();
    let vcodec = match (target_fmt, options.video_codec.as_deref()) {
        ("webm", _) => "libvpx-vp9",
        (_, Some("h265")) => "libx265",
        (_, Some("vp9")) => "libvpx-vp9",
        _ => "libx264",
    };

    let mut cmd = Command::new(&ffmpeg_exe);
    cmd.arg("-y");

    if let Some(ref start) = options.trim_start {
        let s = start.trim();
        if !s.is_empty() && s != "00:00:00" {
            cmd.arg("-ss").arg(s);
        }
    }

    cmd.arg("-i").arg(input_path);

    if let Some(ref end) = options.trim_end {
        let e = end.trim();
        if !e.is_empty() {
            cmd.arg("-to").arg(e);
        }
    }

    cmd.arg("-c:v").arg(vcodec).arg("-crf").arg(&crf);

    if vcodec == "libx264" || vcodec == "libx265" {
        cmd.arg("-preset").arg("medium").arg("-pix_fmt").arg("yuv420p");
    } else if vcodec == "libvpx-vp9" {
        cmd.arg("-b:v").arg("0");
    }

    if target_fmt == "mp4" || target_fmt == "mov" {
        cmd.arg("-movflags").arg("+faststart");
    }

    if let Some(ref fps) = options.video_fps {
        if fps != "keep" && !fps.is_empty() {
            cmd.arg("-r").arg(fps);
        }
    }

    if options.strip_metadata {
        cmd.arg("-map_metadata").arg("-1");
    }

    if options.mute_audio {
        cmd.arg("-an");
    } else {
        let acodec = if target_fmt == "webm" { "libopus" } else { "aac" };
        let abitrate = options
            .audio_bitrate
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("128k");
        cmd.arg("-c:a").arg(acodec).arg("-b:a").arg(abitrate);
    }

    if let Some(height) = res {
        if height != "keep" && !height.is_empty() {
            cmd.arg("-vf")
                .arg(format!("scale=-2:'min({},ih)'", height));
        }
    }

    cmd.arg(&temp_output)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Gagal menjalankan FFmpeg: {}", e))?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "Gagal membaca output FFmpeg".to_string())?;

    let mut reader = BufReader::new(stderr).lines();
    let mut total_secs: Option<f64> = None;

    while let Ok(Some(line)) = reader.next_line().await {
        if total_secs.is_none() {
            if let Some(d) = parse_ffmpeg_duration(&line) {
                total_secs = Some(d);
            }
        }
        if let (Some(total), Some(cur)) = (total_secs, parse_ffmpeg_time(&line)) {
            if total > 0.0 {
                let pct = ((cur / total) * 100.0).clamp(1.0, 99.0);
                let _ = app.emit(
                    "compression-progress",
                    FileProgressEvent {
                        id: task_id.to_string(),
                        percent: pct,
                        stage: "Mengompres video...".to_string(),
                    },
                );
            }
        }
    }

    let exit = child
        .wait()
        .await
        .map_err(|e| format!("Error menunggu FFmpeg: {}", e))?;

    if !exit.success() {
        let _ = fs::remove_file(&temp_output);
        return Err("FFmpeg gagal mengompres video ini.".to_string());
    }

    if temp_output != output_path {
        let _ = fs::remove_file(&output_path);
        fs::rename(&temp_output, &output_path)
            .map_err(|e| format!("Gagal menyimpan hasil video: {}", e))?;
    }

    let final_size = fs::metadata(&output_path)
        .map_err(|e| format!("Gagal membaca ukuran hasil video: {}", e))?
        .len();

    Ok((output_path, final_size))
}

fn parse_ffmpeg_duration(line: &str) -> Option<f64> {
    let idx = line.find("Duration:")?;
    let rest = line[idx + 9..].trim_start();
    let time_str = rest.split(',').next()?.trim();
    parse_hms(time_str)
}

fn parse_ffmpeg_time(line: &str) -> Option<f64> {
    let idx = line.find("time=")?;
    let rest = &line[idx + 5..];
    let time_str = rest.split_whitespace().next()?.trim();
    parse_hms(time_str)
}

fn parse_hms(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let sec: f64 = parts[2].parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}
