export type FileCategory =
  | "image"
  | "video"
  | "pdf"
  | "office"
  | "archive"
  | "unsupported";

export type QualityPreset = "light" | "balanced" | "extreme" | "custom";

export type ActivePage =
  | "dashboard"
  | "video"
  | "photo"
  | "pdf"
  | "document"
  | "batch"
  | "history"
  | "settings";

export interface FileInfo {
  path: string;
  name: string;
  extension: string;
  category: FileCategory;
  sizeBytes: number;
}

export interface QueueItem extends FileInfo {
  id: string;
  status: "queued" | "processing" | "done" | "error";
  progress: number;
  stage: string;
  outputPath?: string;
  compressedSize?: number;
  savedBytes?: number;
  savedPercent?: number;
  error?: string;
  durationMs?: number;
}

export interface HistoryEntry {
  id: string;
  name: string;
  category: FileCategory;
  originalSize: number;
  compressedSize: number;
  savedBytes: number;
  savedPercent: number;
  outputPath: string;
  status: "done" | "error";
  timestamp: number;
}

export interface CompressionOptions {
  preset: QualityPreset;
  imageQuality: number;
  maxDimension: number | null;
  convertImageTo: string | null;
  videoCrf: number;
  videoResolution: string | null;
  videoCodec: string | null;
  videoFormat: string | null;
  videoFps: string | null;
  audioBitrate: string | null;
  muteAudio: boolean;
  stripMetadata: boolean;
  trimStart: string | null;
  trimEnd: string | null;
  outputDir: string | null;
  overwrite: boolean;
}

export interface CompressionResult {
  id: string;
  inputPath: string;
  outputPath: string;
  originalSize: number;
  compressedSize: number;
  savedBytes: number;
  savedPercent: number;
  status: string;
  error: string | null;
  durationMs: number;
}

export interface FileProgressEvent {
  id: string;
  percent: number;
  stage: string;
}

export interface FfmpegStatus {
  installed: boolean;
  path: string | null;
  source: "local" | "system" | "none" | string;
}

export interface FfmpegDownloadProgress {
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  stage: string;
}
