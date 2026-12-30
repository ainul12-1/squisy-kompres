import type { FileCategory } from "./types";

export function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const val = bytes / Math.pow(1024, i);
  return `${val >= 100 ? val.toFixed(0) : val >= 10 ? val.toFixed(1) : val.toFixed(2)} ${units[i]}`;
}

export function categoryLabel(cat: FileCategory): string {
  switch (cat) {
    case "image":
      return "Foto";
    case "video":
      return "Video";
    case "pdf":
      return "PDF";
    case "office":
      return "Dokumen";
    case "archive":
      return "Arsip";
    default:
      return "Lainnya";
  }
}

export function categoryBadgeClass(cat: FileCategory): string {
  switch (cat) {
    case "image":
      return "bg-cyan-500/15 text-cyan-300 border-cyan-500/25";
    case "video":
      return "bg-violet-500/15 text-violet-300 border-violet-500/25";
    case "pdf":
      return "bg-rose-500/15 text-rose-300 border-rose-500/25";
    case "office":
      return "bg-blue-500/15 text-blue-300 border-blue-500/25";
    case "archive":
      return "bg-amber-500/15 text-amber-300 border-amber-500/25";
    default:
      return "bg-slate-500/15 text-slate-400 border-slate-500/25";
  }
}

export function isTauriEnv(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
