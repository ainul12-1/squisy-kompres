use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FileCategory {
    Image,
    Video,
    Pdf,
    Office,
    Archive,
    Unsupported,
}

impl FileCategory {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff" | "gif" => Self::Image,
            "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "flv" | "m4v" => Self::Video,
            "pdf" => Self::Pdf,
            "docx" | "pptx" | "xlsx" | "odt" | "odp" | "ods" => Self::Office,
            "zip" => Self::Archive,
            _ => Self::Unsupported,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: String,
    pub name: String,
    pub extension: String,
    pub category: FileCategory,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QualityPreset {
    Light,
    Balanced,
    Extreme,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionOptions {
    pub preset: QualityPreset,
    pub image_quality: u8,
    pub max_dimension: Option<u32>,
    pub convert_image_to: Option<String>,
    pub video_crf: u8,
    pub video_resolution: Option<String>,
    #[serde(default)]
    pub video_codec: Option<String>,
    #[serde(default)]
    pub video_format: Option<String>,
    #[serde(default)]
    pub video_fps: Option<String>,
    #[serde(default)]
    pub audio_bitrate: Option<String>,
    #[serde(default)]
    pub mute_audio: bool,
    #[serde(default)]
    pub strip_metadata: bool,
    #[serde(default)]
    pub trim_start: Option<String>,
    #[serde(default)]
    pub trim_end: Option<String>,
    pub output_dir: Option<String>,
    pub overwrite: bool,
}

impl CompressionOptions {
    pub fn effective_image_quality(&self) -> u8 {
        match self.preset {
            QualityPreset::Light => 86,
            QualityPreset::Balanced => 74,
            QualityPreset::Extreme => 55,
            QualityPreset::Custom => self.image_quality.clamp(15, 95),
        }
    }

    pub fn effective_max_dimension(&self) -> Option<u32> {
        match self.preset {
            QualityPreset::Light => None,
            QualityPreset::Balanced => self.max_dimension.or(Some(2560)),
            QualityPreset::Extreme => self.max_dimension.or(Some(1600)),
            QualityPreset::Custom => self.max_dimension,
        }
    }

    pub fn effective_video_crf(&self) -> u8 {
        match self.preset {
            QualityPreset::Light => 23,
            QualityPreset::Balanced => 27,
            QualityPreset::Extreme => 32,
            QualityPreset::Custom => self.video_crf.clamp(18, 38),
        }
    }

    pub fn effective_video_resolution(&self) -> Option<String> {
        match self.preset {
            QualityPreset::Light => None,
            QualityPreset::Balanced => self.video_resolution.clone(),
            QualityPreset::Extreme => self
                .video_resolution
                .clone()
                .or_else(|| Some("720".to_string())),
            QualityPreset::Custom => self.video_resolution.clone(),
        }
    }

    pub fn effective_pdf_max_dim(&self) -> u32 {
        match self.preset {
            QualityPreset::Light => 2400,
            QualityPreset::Balanced => 1800,
            QualityPreset::Extreme => 1200,
            QualityPreset::Custom => self.max_dimension.unwrap_or(1800),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressTask {
    pub id: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompressionResult {
    pub id: String,
    pub input_path: String,
    pub output_path: String,
    pub original_size: u64,
    pub compressed_size: u64,
    pub saved_bytes: i64,
    pub saved_percent: f64,
    pub status: String,
    pub error: Option<String>,
    pub duration_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileProgressEvent {
    pub id: String,
    pub percent: f64,
    pub stage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegStatus {
    pub installed: bool,
    pub path: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegDownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub stage: String,
}

pub fn build_output_path(
    input: &Path,
    new_ext: Option<&str>,
    options: &CompressionOptions,
) -> std::path::PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let orig_ext = input.extension().and_then(|s| s.to_str()).unwrap_or("");
    let ext = new_ext.unwrap_or(orig_ext);

    let parent = match &options.output_dir {
        Some(dir) if !dir.trim().is_empty() => std::path::PathBuf::from(dir),
        _ => input
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from(".")),
    };

    if options.overwrite && new_ext.is_none() && options.output_dir.is_none() {
        return input.to_path_buf();
    }

    let suffix = if options.output_dir.is_some() {
        ""
    } else {
        "_squished"
    };

    let filename = if ext.is_empty() {
        format!("{}{}", stem, suffix)
    } else {
        format!("{}{}.{}", stem, suffix, ext)
    };

    let candidate = parent.join(filename);
    if candidate == input && !options.overwrite {
        let fallback = if ext.is_empty() {
            format!("{}_squished", stem)
        } else {
            format!("{}_squished.{}", stem, ext)
        };
        return parent.join(fallback);
    }

    candidate
}
