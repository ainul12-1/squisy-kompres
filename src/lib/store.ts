import type { HistoryEntry } from "./types";
import { isTauriEnv } from "./format";

const HISTORY_KEY = "squish_history_v1";

const PREVIEW_HISTORY: HistoryEntry[] = [
  {
    id: "demo-1",
    name: "presentasi-q4-2026.mp4",
    category: "video",
    originalSize: 149_317_222,
    compressedSize: 32_715_571,
    savedBytes: 116_601_651,
    savedPercent: 78.1,
    outputPath: "",
    status: "done",
    timestamp: Date.now() - 1000 * 60 * 35,
  },
  {
    id: "demo-2",
    name: "katalog-produk-utama.pdf",
    category: "pdf",
    originalSize: 29_989_273,
    compressedSize: 6_710_886,
    savedBytes: 23_278_387,
    savedPercent: 77.6,
    outputPath: "",
    status: "done",
    timestamp: Date.now() - 1000 * 60 * 120,
  },
  {
    id: "demo-3",
    name: "foto-kampanye-utama.png",
    category: "image",
    originalSize: 13_421_772,
    compressedSize: 1_992_294,
    savedBytes: 11_429_478,
    savedPercent: 85.2,
    outputPath: "",
    status: "done",
    timestamp: Date.now() - 1000 * 60 * 340,
  },
  {
    id: "demo-4",
    name: "proposal-klien-2026.pptx",
    category: "office",
    originalSize: 48_234_496,
    compressedSize: 14_680_064,
    savedBytes: 33_554_432,
    savedPercent: 69.6,
    outputPath: "",
    status: "done",
    timestamp: Date.now() - 1000 * 60 * 60 * 26,
  },
];

export function loadHistory(): HistoryEntry[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) return parsed;
    }
  } catch {
    // ignore storage errors
  }
  return isTauriEnv() ? [] : PREVIEW_HISTORY;
}

export function saveHistory(entries: HistoryEntry[]): void {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(entries.slice(0, 100)));
  } catch {
    // ignore storage errors
  }
}

export function buildWeeklyBars(entries: HistoryEntry[]): { label: string; pct: number; fill: number; isToday: boolean }[] {
  const days = ["Min", "Sen", "Sel", "Rab", "Kam", "Jum", "Sab"];
  const now = new Date();

  if (!isTauriEnv() && entries.length <= 4) {
    return [
      { label: "Sen", pct: 48, fill: 75, isToday: false },
      { label: "Sel", pct: 72, fill: 82, isToday: false },
      { label: "Rab", pct: 58, fill: 68, isToday: false },
      { label: "Kam", pct: 90, fill: 88, isToday: false },
      { label: "Jum", pct: 64, fill: 70, isToday: false },
      { label: "Sab", pct: 38, fill: 60, isToday: false },
      { label: "Min", pct: 78, fill: 85, isToday: true },
    ];
  }

  const buckets = Array.from({ length: 7 }, (_, i) => {
    const d = new Date(now);
    d.setDate(now.getDate() - (6 - i));
    return {
      key: d.toDateString(),
      label: days[d.getDay()],
      saved: 0,
      orig: 0,
      isToday: i === 6,
    };
  });

  for (const e of entries) {
    const key = new Date(e.timestamp).toDateString();
    const b = buckets.find((x) => x.key === key);
    if (b) {
      b.saved += Math.max(0, e.savedBytes);
      b.orig += e.originalSize;
    }
  }

  const maxSaved = Math.max(1, ...buckets.map((b) => b.saved));
  return buckets.map((b) => ({
    label: b.label,
    pct: b.saved > 0 ? Math.max(18, Math.round((b.saved / maxSaved) * 92)) : 12,
    fill: b.orig > 0 ? Math.min(100, Math.max(25, Math.round((b.saved / b.orig) * 100))) : 0,
    isToday: b.isToday,
  }));
}
