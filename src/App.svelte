<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    UploadCloud,
    FolderOpen,
    Files,
    HardDriveDownload,
    Percent,
    CheckCircle2,
    Video,
    Image,
    FileText,
    Archive,
    Layers,
    ArrowUpRight,
    Film,
    Scissors,
    Minimize2,
    Trash2,
    AlertCircle,
    Loader2,
    X,
    Folder,
    Download,
    Sun,
    Moon,
    Sparkles,
  } from "lucide-svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import Topbar from "./lib/Topbar.svelte";
  import { formatBytes, categoryLabel, isTauriEnv } from "./lib/format";
  import { loadHistory, saveHistory, buildWeeklyBars } from "./lib/store";
  import type {
    ActivePage,
    CompressionOptions,
    CompressionResult,
    FfmpegDownloadProgress,
    FfmpegStatus,
    FileInfo,
    FileProgressEvent,
    HistoryEntry,
    QualityPreset,
    QueueItem,
  } from "./lib/types";

  // Navigation & UI state
  let activePage = $state<ActivePage>("dashboard");
  let sidebarCollapsed = $state(false);
  let isDark = $state(false);
  let searchQuery = $state("");
  let isDragging = $state(false);
  let isCompressing = $state(false);
  let globalError = $state<string | null>(null);

  // Queue & History
  let queue = $state<QueueItem[]>([]);
  let history = $state<HistoryEntry[]>([]);

  // FFmpeg status
  let ffmpegStatus = $state<FfmpegStatus>({
    installed: false,
    path: null,
    source: "none",
  });
  let isDownloadingFfmpeg = $state(false);
  let ffmpegProgress = $state<FfmpegDownloadProgress | null>(null);

  // Compression Options
  let preset = $state<QualityPreset>("balanced");
  let imageQuality = $state(74);
  let maxDimension = $state<string>("2560");
  let convertImageTo = $state<string>("keep");

  // Video-specific options (matching reference panel)
  let videoPresetMode = $state<"auto" | "max" | "recommended" | "high">("recommended");
  let videoCrf = $state(26);
  let videoResolution = $state<string>("1080");
  let videoCodec = $state<string>("h265");
  let videoFormat = $state<string>("mp4");
  let videoFps = $state<string>("30");
  let audioBitrate = $state<string>("128k");
  let muteAudio = $state(false);
  let stripMetadata = $state(true);
  let trimStart = $state("00:00:00");
  let trimEnd = $state("");

  // Output destination
  let outputDir = $state<string | null>(null);
  let overwrite = $state(false);

  // Derived stats
  const totalProcessed = $derived(history.length);
  const totalSuccess = $derived(history.filter((h) => h.status === "done").length);
  const totalSavedBytes = $derived(
    history.reduce((acc, h) => acc + Math.max(0, h.savedBytes), 0)
  );
  const avgCompressionPct = $derived.by(() => {
    const valid = history.filter((h) => h.status === "done" && h.originalSize > 0);
    if (valid.length === 0) return 0;
    const sum = valid.reduce((acc, h) => acc + h.savedPercent, 0);
    return sum / valid.length;
  });
  const successRatePct = $derived(
    totalProcessed > 0 ? (totalSuccess / totalProcessed) * 100 : 100
  );
  const weeklyBars = $derived(buildWeeklyBars(history));

  const filteredHistory = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return history;
    return history.filter(
      (h) =>
        h.name.toLowerCase().includes(q) ||
        categoryLabel(h.category).toLowerCase().includes(q)
    );
  });

  const videoQueue = $derived(queue.filter((q) => q.category === "video"));
  const activeVideoItem = $derived(videoQueue[0] ?? null);

  const pageQueue = $derived.by(() => {
    if (activePage === "video") return queue.filter((q) => q.category === "video");
    if (activePage === "photo") return queue.filter((q) => q.category === "image");
    if (activePage === "pdf") return queue.filter((q) => q.category === "pdf");
    if (activePage === "document")
      return queue.filter((q) => q.category === "office" || q.category === "archive");
    return queue;
  });

  // Video estimation ratio based on selected preset mode
  const videoEstimateRatio = $derived.by(() => {
    switch (videoPresetMode) {
      case "max":
        return 0.18;
      case "recommended":
        return 0.28;
      case "auto":
        return 0.34;
      case "high":
        return 0.52;
    }
  });

  const videoBaseSize = $derived(activeVideoItem ? activeVideoItem.sizeBytes : 149_317_222);
  const videoEstSize = $derived(
    activeVideoItem?.status === "done" && activeVideoItem.compressedSize !== undefined
      ? activeVideoItem.compressedSize
      : Math.round(videoBaseSize * videoEstimateRatio)
  );
  const videoEstSaved = $derived(Math.max(0, videoBaseSize - videoEstSize));
  const videoEstSavedPct = $derived(
    videoBaseSize > 0 ? (videoEstSaved / videoBaseSize) * 100 : 0
  );
  const videoBarWidth = $derived(
    Math.max(8, Math.min(100, Math.round((videoEstSize / Math.max(1, videoBaseSize)) * 100)))
  );

  const toolCards: {
    id: ActivePage;
    title: string;
    desc: string;
    icon: typeof Video;
    accent: "primary" | "secondary";
  }[] = [
    {
      id: "video",
      title: "Kompres Video",
      desc: "Perkecil MP4, MOV, MKV, WEBM dengan kontrol resolusi, FPS, dan codec H.264/H.265.",
      icon: Video,
      accent: "primary",
    },
    {
      id: "photo",
      title: "Kompres Foto",
      desc: "Optimalkan JPG, PNG, WebP, BMP secara instan di Rust dengan kualitas terjaga.",
      icon: Image,
      accent: "primary",
    },
    {
      id: "pdf",
      title: "Kompres PDF",
      desc: "Ringkas dokumen PDF, optimalkan gambar tertanam, dan pertahankan ketajaman teks.",
      icon: FileText,
      accent: "primary",
    },
    {
      id: "document",
      title: "Kompres Dokumen & ZIP",
      desc: "Kecilkan file DOCX, PPTX, XLSX, ODT, serta arsip ZIP dengan kompresi maksimal.",
      icon: Archive,
      accent: "secondary",
    },
    {
      id: "batch",
      title: "Pemrosesan Batch",
      desc: "Kompres puluhan foto, video, dan dokumen sekaligus dalam satu antrean cepat.",
      icon: Layers,
      accent: "secondary",
    },
  ];

  const filteredTools = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return toolCards;
    return toolCards.filter(
      (t) => t.title.toLowerCase().includes(q) || t.desc.toLowerCase().includes(q)
    );
  });

  let unlisteners: UnlistenFn[] = [];

  function syncThemeClass(dark: boolean) {
    if (typeof document !== "undefined") {
      document.documentElement.classList.toggle("dark", dark);
      try {
        localStorage.setItem("squish_theme", dark ? "dark" : "light");
      } catch {
        // ignore
      }
    }
  }

  function toggleTheme() {
    isDark = !isDark;
    syncThemeClass(isDark);
  }

  onMount(async () => {
    try {
      const savedTheme = localStorage.getItem("squish_theme");
      isDark = savedTheme === "dark";
      syncThemeClass(isDark);
    } catch {
      syncThemeClass(false);
    }

    history = loadHistory();

    if (!isTauriEnv()) return;

    try {
      ffmpegStatus = await invoke<FfmpegStatus>("get_ffmpeg_status");
    } catch (e) {
      console.error("FFmpeg status error:", e);
    }

    const unlistenDrag = await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type === "over") {
        isDragging = true;
      } else if (event.payload.type === "drop") {
        isDragging = false;
        addPaths(event.payload.paths);
      } else {
        isDragging = false;
      }
    });

    const unlistenProgress = await listen<FileProgressEvent>(
      "compression-progress",
      (event) => {
        const { id, percent, stage } = event.payload;
        queue = queue.map((item) =>
          item.id === id
            ? {
                ...item,
                status: percent >= 100 ? item.status : "processing",
                progress: percent,
                stage,
              }
            : item
        );
      }
    );

    const unlistenFfmpeg = await listen<FfmpegDownloadProgress>(
      "ffmpeg-download-progress",
      (event) => {
        isDownloadingFfmpeg = event.payload.percent < 100;
        ffmpegProgress = event.payload;
      }
    );

    unlisteners = [unlistenDrag, unlistenProgress, unlistenFfmpeg];
  });

  onDestroy(() => {
    for (const fn of unlisteners) fn();
  });

  async function addPaths(paths: string[]) {
    if (!paths.length || !isTauriEnv()) return;
    globalError = null;
    try {
      const infos = await invoke<FileInfo[]>("inspect_files", { paths });
      const existing = new Set(queue.map((q) => q.path));
      const newItems: QueueItem[] = infos
        .filter((info) => !existing.has(info.path))
        .map((info) => ({
          ...info,
          id: crypto.randomUUID(),
          status: "queued",
          progress: 0,
          stage: info.category === "unsupported" ? "Format tidak didukung" : "Siap",
        }));
      queue = [...queue, ...newItems];

      // Auto-route from dashboard to the matching workspace if user dropped files
      if (activePage === "dashboard" && newItems.length > 0) {
        const cats = new Set(newItems.map((i) => i.category));
        if (cats.size === 1) {
          const only = newItems[0].category;
          if (only === "video") activePage = "video";
          else if (only === "image") activePage = "photo";
          else if (only === "pdf") activePage = "pdf";
          else if (only === "office" || only === "archive") activePage = "document";
          else activePage = "batch";
        } else {
          activePage = "batch";
        }
      }
    } catch (e) {
      globalError = `Gagal membaca file: ${e}`;
    }
  }

  async function pickFiles(categoryFilter?: "video" | "photo" | "pdf" | "document") {
    if (!isTauriEnv()) {
      globalError =
        "Mode preview browser: jalankan lewat aplikasi desktop Tauri untuk memilih & mengompres file lokal.";
      return;
    }

    const filterMap = {
      video: [{ name: "Video", extensions: ["mp4", "mkv", "mov", "avi", "webm", "wmv", "flv", "m4v"] }],
      photo: [{ name: "Foto", extensions: ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif"] }],
      pdf: [{ name: "Dokumen PDF", extensions: ["pdf"] }],
      document: [{ name: "Dokumen & Arsip", extensions: ["docx", "pptx", "xlsx", "odt", "odp", "ods", "zip"] }],
    };

    const filters = categoryFilter
      ? filterMap[categoryFilter]
      : [
          {
            name: "Semua File Didukung",
            extensions: [
              "jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif",
              "mp4", "mkv", "mov", "avi", "webm", "wmv", "flv", "m4v",
              "pdf", "docx", "pptx", "xlsx", "odt", "odp", "ods", "zip",
            ],
          },
          { name: "Semua File", extensions: ["*"] },
        ];

    const selected = await open({
      multiple: true,
      title: "Pilih File untuk Dikompres",
      filters,
    });

    if (Array.isArray(selected)) {
      await addPaths(selected);
    } else if (typeof selected === "string") {
      await addPaths([selected]);
    }
  }

  async function pickOutputDir() {
    if (!isTauriEnv()) return;
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Pilih Folder Output",
    });
    if (typeof selected === "string") {
      outputDir = selected;
      overwrite = false;
    }
  }

  async function handleDownloadFfmpeg() {
    if (!isTauriEnv()) {
      globalError = "Auto-Download FFmpeg aktif saat aplikasi dijalankan di desktop Tauri.";
      return;
    }
    if (isDownloadingFfmpeg) return;
    globalError = null;
    isDownloadingFfmpeg = true;
    try {
      ffmpegStatus = await invoke<FfmpegStatus>("download_ffmpeg");
    } catch (e) {
      globalError = String(e);
    } finally {
      isDownloadingFfmpeg = false;
      setTimeout(() => {
        if (ffmpegStatus.installed) ffmpegProgress = null;
      }, 2000);
    }
  }

  function applyVideoPreset(mode: "auto" | "max" | "recommended" | "high") {
    videoPresetMode = mode;
    if (mode === "auto") {
      preset = "balanced";
      videoCrf = 27;
      videoResolution = "1080";
      videoCodec = "h264";
    } else if (mode === "max") {
      preset = "extreme";
      videoCrf = 32;
      videoResolution = "720";
      videoCodec = "h265";
    } else if (mode === "recommended") {
      preset = "custom";
      videoCrf = 26;
      videoResolution = "1080";
      videoCodec = "h265";
    } else if (mode === "high") {
      preset = "light";
      videoCrf = 21;
      videoResolution = "keep";
      videoCodec = "h264";
    }
  }

  function applyGeneralPreset(p: QualityPreset) {
    preset = p;
    if (p === "light") {
      imageQuality = 86;
      maxDimension = "none";
      videoCrf = 23;
      videoResolution = "keep";
    } else if (p === "balanced") {
      imageQuality = 74;
      maxDimension = "2560";
      videoCrf = 27;
      videoResolution = "1080";
    } else if (p === "extreme") {
      imageQuality = 55;
      maxDimension = "1600";
      videoCrf = 32;
      videoResolution = "720";
    }
  }

  function removeItem(id: string) {
    queue = queue.filter((item) => item.id !== id);
  }

  function clearQueue() {
    if (isCompressing) return;
    queue = [];
    globalError = null;
  }

  function clearHistory() {
    history = [];
    saveHistory([]);
  }

  async function openInFolder(path: string) {
    if (!isTauriEnv() || !path) return;
    try {
      await invoke("open_in_folder", { path });
    } catch (e) {
      globalError = String(e);
    }
  }

  async function compressItems(items: QueueItem[]) {
    const valid = items.filter((i) => i.category !== "unsupported");
    if (!isTauriEnv()) {
      globalError = "Kompresi file berjalan lokal melalui engine Rust saat aplikasi dijalankan di Tauri.";
      return;
    }
    if (isCompressing || valid.length === 0) return;

    globalError = null;
    isCompressing = true;

    const idSet = new Set(valid.map((v) => v.id));
    queue = queue.map((item) =>
      idSet.has(item.id)
        ? { ...item, status: "queued", progress: 0, stage: "Menunggu...", error: undefined }
        : item
    );

    const options: CompressionOptions = {
      preset,
      imageQuality,
      maxDimension: maxDimension === "none" ? null : Number(maxDimension),
      convertImageTo: convertImageTo === "keep" ? null : convertImageTo,
      videoCrf,
      videoResolution: videoResolution === "keep" ? null : videoResolution,
      videoCodec,
      videoFormat,
      videoFps: videoFps === "keep" ? null : videoFps,
      audioBitrate,
      muteAudio,
      stripMetadata,
      trimStart: trimStart.trim() || null,
      trimEnd: trimEnd.trim() || null,
      outputDir,
      overwrite,
    };

    try {
      const results = await invoke<CompressionResult[]>("compress_files", {
        files: valid.map((v) => ({ id: v.id, path: v.path })),
        options,
      });

      const resultMap = new Map(results.map((r) => [r.id, r]));
      const newHistory: HistoryEntry[] = [];

      queue = queue.map((item) => {
        const res = resultMap.get(item.id);
        if (!res) return item;

        newHistory.push({
          id: crypto.randomUUID(),
          name: item.name,
          category: item.category,
          originalSize: res.originalSize,
          compressedSize: res.compressedSize,
          savedBytes: res.savedBytes,
          savedPercent: res.savedPercent,
          outputPath: res.outputPath,
          status: res.status === "done" ? "done" : "error",
          timestamp: Date.now(),
        });

        return {
          ...item,
          status: res.status === "done" ? "done" : "error",
          progress: res.status === "done" ? 100 : 0,
          stage: res.status === "done" ? "Selesai" : "Gagal",
          outputPath: res.outputPath,
          compressedSize: res.compressedSize,
          savedBytes: res.savedBytes,
          savedPercent: res.savedPercent,
          error: res.error ?? undefined,
          durationMs: res.durationMs,
        };
      });

      if (newHistory.length > 0) {
        history = [...newHistory, ...history];
        saveHistory(history);
      }

      if (valid.some((v) => v.category === "video") && !ffmpegStatus.installed) {
        ffmpegStatus = await invoke<FfmpegStatus>("get_ffmpeg_status");
      }
    } catch (e) {
      globalError = String(e);
    } finally {
      isCompressing = false;
      isDownloadingFfmpeg = false;
    }
  }
</script>

<div class="min-h-screen flex bg-surface text-on-surface transition-colors duration-150">
  <!-- Collapsible Sidebar -->
  <Sidebar
    {activePage}
    collapsed={sidebarCollapsed}
    queueCount={queue.length}
    {ffmpegStatus}
    {isDownloadingFfmpeg}
    {ffmpegProgress}
    onNavigate={(p) => (activePage = p)}
    onToggleCollapse={() => (sidebarCollapsed = !sidebarCollapsed)}
    onDownloadFfmpeg={handleDownloadFfmpeg}
  />

  <!-- Main Content Shell -->
  <div class="flex-1 min-w-0 flex flex-col">
    <Topbar
      {searchQuery}
      {isDark}
      {ffmpegStatus}
      {isDownloadingFfmpeg}
      {ffmpegProgress}
      onSearchChange={(q) => (searchQuery = q)}
      onToggleTheme={toggleTheme}
      onPickFiles={() => pickFiles()}
      onDownloadFfmpeg={handleDownloadFfmpeg}
    />

    <main class="flex-1 p-6 max-w-[1360px] w-full mx-auto flex flex-col gap-7">
      {#if globalError}
        <div
          class="flex items-center justify-between gap-3 rounded-xl border border-error/30 bg-error-container px-4 py-3 text-sm text-on-error-container"
        >
          <div class="flex items-center gap-2.5">
            <AlertCircle class="w-4 h-4 shrink-0 text-error" />
            <span>{globalError}</span>
          </div>
          <button
            type="button"
            onclick={() => (globalError = null)}
            class="p-1 rounded-lg hover:bg-black/5 cursor-pointer"
          >
            <X class="w-4 h-4" />
          </button>
        </div>
      {/if}

      <!-- ==================== DASHBOARD VIEW ==================== -->
      {#if activePage === "dashboard"}
        <!-- Page Header -->
        <div class="flex flex-wrap items-end justify-between gap-4">
          <div class="flex flex-col gap-1">
            <h1 class="font-headline text-2xl font-bold tracking-tight text-on-surface">
              Ringkasan Optimasi File
            </h1>
            <p class="text-sm text-on-surface-variant">
              Kelola kompresi foto, video, PDF, dan dokumen secara lokal dan cepat tanpa batas.
            </p>
          </div>
          <button
            type="button"
            onclick={() => (activePage = "batch")}
            class="inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl bg-surface-lowest border border-outline-variant text-on-surface text-sm font-semibold hover:bg-surface-low cursor-pointer transition-colors"
          >
            <Layers class="w-4 h-4 text-primary" />
            <span>Buka Antrean Batch {queue.length > 0 ? `(${queue.length})` : ""}</span>
          </button>
        </div>

        <!-- KPI Summary Grid -->
        <section aria-label="Statistik kompresi" class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          <article class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col justify-between gap-3">
            <header class="flex items-center justify-between gap-2">
              <h2 class="text-xs font-medium text-on-surface-variant">Total File Diproses</h2>
              <span class="w-9 h-9 rounded-xl bg-primary-container text-primary inline-flex items-center justify-center shrink-0">
                <Files class="w-4 h-4" />
              </span>
            </header>
            <div class="flex items-baseline justify-between gap-2">
              <p class="font-headline text-2xl font-bold tabular-nums">{totalProcessed}</p>
              <span class="text-xs font-medium text-success">100% Lokal</span>
            </div>
          </article>

          <article class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col justify-between gap-3">
            <header class="flex items-center justify-between gap-2">
              <h2 class="text-xs font-medium text-on-surface-variant">Total Ukuran Dihemat</h2>
              <span class="w-9 h-9 rounded-xl bg-success-container text-success inline-flex items-center justify-center shrink-0">
                <HardDriveDownload class="w-4 h-4" />
              </span>
            </header>
            <div class="flex items-baseline justify-between gap-2">
              <p class="font-headline text-2xl font-bold tabular-nums">{formatBytes(totalSavedBytes)}</p>
              <span class="text-xs font-medium text-success">Ruang disk</span>
            </div>
          </article>

          <article class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col justify-between gap-3">
            <header class="flex items-center justify-between gap-2">
              <h2 class="text-xs font-medium text-on-surface-variant">Rata-rata Kompresi</h2>
              <span class="w-9 h-9 rounded-xl bg-secondary-container text-secondary inline-flex items-center justify-center shrink-0">
                <Percent class="w-4 h-4" />
              </span>
            </header>
            <div class="flex items-baseline justify-between gap-2">
              <p class="font-headline text-2xl font-bold tabular-nums">
                {avgCompressionPct.toFixed(1)}%
              </p>
              <span class="text-xs text-on-surface-variant">Kualitas terjaga</span>
            </div>
          </article>

          <article class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col justify-between gap-3">
            <header class="flex items-center justify-between gap-2">
              <h2 class="text-xs font-medium text-on-surface-variant">File Berhasil Dikompres</h2>
              <span class="w-9 h-9 rounded-xl bg-success-container text-success inline-flex items-center justify-center shrink-0">
                <CheckCircle2 class="w-4 h-4" />
              </span>
            </header>
            <div class="flex items-baseline justify-between gap-2">
              <p class="font-headline text-2xl font-bold tabular-nums">{totalSuccess}</p>
              <span class="text-xs font-medium text-success tabular-nums">
                {successRatePct.toFixed(1)}% sukses
              </span>
            </div>
          </article>
        </section>

        <!-- Prominent Drag-and-Drop Upload Area -->
        <section
          aria-label="Unggah file untuk kompresi"
          class="bg-surface-lowest border-2 border-dashed rounded-2xl p-8 shadow-xs flex flex-col items-center text-center gap-5 transition-colors {isDragging
            ? 'border-primary bg-primary-container/40'
            : 'border-primary/70'}"
        >
          <div class="w-14 h-14 rounded-2xl bg-primary-container text-primary flex items-center justify-center">
            <UploadCloud class="w-7 h-7" />
          </div>
          <div class="flex flex-col gap-1.5 max-w-lg">
            <h2 class="font-headline text-xl font-semibold text-on-surface">
              {isDragging ? "Lepaskan file di sini..." : "Seret dan lepas file Anda di sini"}
            </h2>
            <p class="text-sm text-on-surface-variant">
              Pilih satu atau beberapa file sekaligus — foto, video, PDF, dokumen Office, hingga arsip ZIP.
            </p>
          </div>
          <button
            type="button"
            onclick={() => pickFiles()}
            class="inline-flex items-center justify-center gap-2 px-6 py-3 rounded-xl bg-primary text-on-primary text-sm font-semibold shadow-sm hover:opacity-90 cursor-pointer transition-opacity"
          >
            <FolderOpen class="w-4 h-4" />
            <span>Pilih dari Perangkat</span>
          </button>

          <!-- Quick Format Chips (Replaces Cloud Import) -->
          <div class="pt-1 flex flex-wrap items-center justify-center gap-2">
            <span class="text-xs text-on-surface-variant mr-1">Format didukung:</span>
            <button
              type="button"
              onclick={() => (activePage = "photo")}
              class="px-3 py-1.5 rounded-lg bg-surface-low border border-outline-variant text-xs font-medium text-on-surface hover:border-primary cursor-pointer transition-colors"
            >
              JPG / PNG / WebP
            </button>
            <button
              type="button"
              onclick={() => (activePage = "video")}
              class="px-3 py-1.5 rounded-lg bg-surface-low border border-outline-variant text-xs font-medium text-on-surface hover:border-primary cursor-pointer transition-colors"
            >
              MP4 / MKV / MOV
            </button>
            <button
              type="button"
              onclick={() => (activePage = "pdf")}
              class="px-3 py-1.5 rounded-lg bg-surface-low border border-outline-variant text-xs font-medium text-on-surface hover:border-primary cursor-pointer transition-colors"
            >
              PDF
            </button>
            <button
              type="button"
              onclick={() => (activePage = "document")}
              class="px-3 py-1.5 rounded-lg bg-surface-low border border-outline-variant text-xs font-medium text-on-surface hover:border-primary cursor-pointer transition-colors"
            >
              DOCX / PPTX / XLSX / ZIP
            </button>
          </div>
        </section>

        <!-- Categorized Tool Cards -->
        <section aria-label="Alat kompresi" class="flex flex-col gap-4">
          <div class="flex items-center justify-between">
            <h2 class="font-headline text-lg font-semibold text-on-surface">
              Alat Kompresi Lokal
            </h2>
            <span class="text-xs text-on-surface-variant">
              Pilih kategori untuk pengaturan lanjutan
            </span>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {#each filteredTools as tool}
              {@const Icon = tool.icon}
              <button
                type="button"
                onclick={() => (activePage = tool.id)}
                class="group text-left bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs hover:border-primary cursor-pointer transition-colors flex flex-col justify-between gap-3"
              >
                <header class="flex items-center justify-between gap-3">
                  <span
                    class="w-10 h-10 rounded-xl inline-flex items-center justify-center {tool.accent ===
                    'primary'
                      ? 'bg-primary-container text-primary'
                      : 'bg-secondary-container text-secondary'}"
                  >
                    <Icon class="w-5 h-5" />
                  </span>
                  <ArrowUpRight
                    class="w-4 h-4 text-on-surface-variant group-hover:text-primary transition-colors"
                  />
                </header>
                <div class="flex flex-col gap-1">
                  <h3 class="font-headline text-base font-semibold text-on-surface">
                    {tool.title}
                  </h3>
                  <p class="text-xs leading-relaxed text-on-surface-variant">
                    {tool.desc}
                  </p>
                </div>
              </button>
            {/each}
          </div>
        </section>

        <!-- Bottom 12-Col Grid: Activity Chart + Recent History -->
        <section class="grid grid-cols-1 lg:grid-cols-12 gap-6 items-stretch">
          <!-- Activity Chart (5 cols) -->
          <article
            class="lg:col-span-5 bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col justify-between gap-4"
          >
            <header class="flex items-center justify-between gap-2">
              <div>
                <h2 class="font-headline text-base font-semibold text-on-surface">
                  Aktivitas Pemrosesan (7 Hari)
                </h2>
                <p class="text-xs text-on-surface-variant mt-0.5">
                  Total hemat tercatat:
                  <span class="font-mono tabular-nums text-success font-medium">
                    {formatBytes(totalSavedBytes)}
                  </span>
                </p>
              </div>
              <span
                class="px-2.5 py-1 rounded-full bg-surface-low text-xs font-medium text-on-surface-variant"
              >
                Mingguan
              </span>
            </header>

            <div class="flex items-end justify-between gap-3 h-44 pt-4 px-1">
              {#each weeklyBars as bar}
                <div class="flex-1 flex flex-col items-center gap-2 h-full justify-end">
                  <div
                    class="w-full max-w-[28px] rounded-lg bg-primary-container overflow-hidden flex items-end transition-all"
                    style="height: {bar.pct}%"
                  >
                    <div
                      class="w-full rounded-lg {bar.isToday ? 'bg-secondary' : 'bg-primary'}"
                      style="height: {bar.fill}%"
                    ></div>
                  </div>
                  <span
                    class="text-xs {bar.isToday
                      ? 'font-semibold text-on-surface'
                      : 'text-on-surface-variant'}"
                  >
                    {bar.label}
                  </span>
                </div>
              {/each}
            </div>

            <footer class="pt-3 border-t border-outline-variant flex items-center justify-between text-xs text-on-surface-variant">
              <span>Semua file diproses 100% di perangkat lokal</span>
              <button
                type="button"
                onclick={() => (activePage = "history")}
                class="text-primary font-semibold hover:underline cursor-pointer"
              >
                Detail
              </button>
            </footer>
          </article>

          <!-- Recent History Table (7 cols) -->
          <div class="lg:col-span-7 flex flex-col gap-3">
            <div class="flex items-center justify-between">
              <h2 class="font-headline text-base font-semibold text-on-surface">
                Riwayat File Terbaru
              </h2>
              <button
                type="button"
                onclick={() => (activePage = "history")}
                class="text-xs font-semibold text-primary hover:underline cursor-pointer"
              >
                Lihat Semua Riwayat
              </button>
            </div>

            <div class="flex-1 bg-surface-lowest border border-outline-variant rounded-2xl overflow-hidden shadow-xs">
              <div class="overflow-x-auto">
                <table class="w-full text-left border-collapse">
                  <thead>
                    <tr class="border-b border-outline-variant bg-surface-low text-xs font-medium text-on-surface-variant">
                      <th class="px-4 py-3">Nama File</th>
                      <th class="px-4 py-3">Asli</th>
                      <th class="px-4 py-3">Hasil</th>
                      <th class="px-4 py-3">Status</th>
                      <th class="px-4 py-3 text-right">Aksi</th>
                    </tr>
                  </thead>
                  <tbody class="divide-y divide-outline-variant text-sm">
                    {#if filteredHistory.length === 0}
                      <tr>
                        <td colspan="5" class="px-4 py-10 text-center text-xs text-on-surface-variant">
                          Belum ada riwayat kompresi. Mulai dengan memilih file di atas.
                        </td>
                      </tr>
                    {:else}
                      {#each filteredHistory.slice(0, 5) as row (row.id)}
                        <tr class="hover:bg-surface-low/70 transition-colors">
                          <td class="px-4 py-3">
                            <div class="flex items-center gap-2.5 max-w-[220px]">
                              {#if row.category === "video"}
                                <Video class="w-4 h-4 text-primary shrink-0" />
                              {:else if row.category === "image"}
                                <Image class="w-4 h-4 text-secondary shrink-0" />
                              {:else if row.category === "pdf"}
                                <FileText class="w-4 h-4 text-primary shrink-0" />
                              {:else}
                                <Archive class="w-4 h-4 text-secondary shrink-0" />
                              {/if}
                              <span class="font-medium truncate">{row.name}</span>
                            </div>
                          </td>
                          <td class="px-4 py-3 font-mono text-xs tabular-nums text-on-surface-variant">
                            {formatBytes(row.originalSize)}
                          </td>
                          <td class="px-4 py-3 font-mono text-xs tabular-nums font-medium text-success">
                            {formatBytes(row.compressedSize)} (-{row.savedPercent.toFixed(0)}%)
                          </td>
                          <td class="px-4 py-3">
                            <span
                              class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium {row.status ===
                              'done'
                                ? 'bg-success-container text-on-success-container'
                                : 'bg-error-container text-on-error-container'}"
                            >
                              <span
                                class="w-1.5 h-1.5 rounded-full {row.status === 'done'
                                  ? 'bg-brand-success'
                                  : 'bg-brand-error'}"
                              ></span>
                              {row.status === "done" ? "Selesai" : "Gagal"}
                            </span>
                          </td>
                          <td class="px-4 py-3 text-right">
                            <button
                              type="button"
                              disabled={!row.outputPath}
                              onclick={() => openInFolder(row.outputPath)}
                              title="Buka lokasi file"
                              class="p-1.5 rounded-lg text-on-surface-variant hover:text-primary hover:bg-surface-container disabled:opacity-35 cursor-pointer"
                            >
                              <FolderOpen class="w-4 h-4" />
                            </button>
                          </td>
                        </tr>
                      {/each}
                    {/if}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        </section>

      <!-- ==================== KOMPRES VIDEO VIEW (Reference Screen 2) ==================== -->
      {:else if activePage === "video"}
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="flex flex-col gap-1">
            <div class="flex flex-wrap items-center gap-2.5">
              <h1 class="font-headline text-2xl font-bold tracking-tight text-on-surface">
                Kompres Video
              </h1>
              <span
                class="px-2.5 py-0.5 rounded-full bg-primary-container text-on-primary-container text-xs font-medium"
              >
                MP4, MOV, AVI, MKV, WEBM, FLV
              </span>
            </div>
            <p class="text-sm text-on-surface-variant">
              Perkecil ukuran video secara presisi dengan kontrol codec, resolusi, FPS, dan perbandingan ukuran.
            </p>
          </div>
          <button
            type="button"
            onclick={() => pickFiles("video")}
            class="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-surface-lowest border border-outline-variant text-sm font-semibold text-on-surface hover:bg-surface-low cursor-pointer transition-colors"
          >
            <UploadCloud class="w-4 h-4 text-primary" />
            <span>{activeVideoItem ? "Tambah / Ganti Video" : "Pilih Video"}</span>
          </button>
        </div>

        <div class="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
          <!-- Left 7 cols: Preview, Comparison, Queue & Trim -->
          <div class="lg:col-span-7 flex flex-col gap-5">
            <!-- Video Drop / Active File Card -->
            <section class="bg-surface-lowest border border-outline-variant rounded-2xl overflow-hidden shadow-xs">
              <div class="px-4 py-3 border-b border-outline-variant flex items-center justify-between gap-3">
                <div class="flex items-center gap-2 min-w-0">
                  <Film class="w-4 h-4 text-primary shrink-0" />
                  <span class="text-sm font-semibold truncate">
                    {activeVideoItem ? activeVideoItem.name : "Belum ada video dipilih (Pratinjau)"}
                  </span>
                </div>
                <span class="font-mono text-xs px-2.5 py-1 rounded-lg bg-surface-low text-on-surface-variant">
                  {videoResolution === "keep" ? "Asli" : `${videoResolution}p`} · {videoCodec.toUpperCase()} · {videoFps === "keep" ? "FPS Asli" : `${videoFps} FPS`}
                </span>
              </div>

              <!-- Visual Drop / Preview Area -->
              <button
                type="button"
                onclick={() => pickFiles("video")}
                class="w-full aspect-video bg-surface-low/80 hover:bg-surface-low flex flex-col items-center justify-center gap-3 p-6 text-center cursor-pointer transition-colors relative"
              >
                <div class="w-14 h-14 rounded-2xl bg-primary-container text-primary flex items-center justify-center shadow-xs">
                  {#if activeVideoItem?.status === "processing"}
                    <Loader2 class="w-7 h-7 animate-spin" />
                  {:else}
                    <Video class="w-7 h-7" />
                  {/if}
                </div>
                {#if activeVideoItem}
                  <div>
                    <p class="font-headline text-base font-semibold text-on-surface">
                      {activeVideoItem.name}
                    </p>
                    <p class="text-xs text-on-surface-variant mt-1">
                      {formatBytes(activeVideoItem.sizeBytes)} · {activeVideoItem.stage}
                      {#if videoQueue.length > 1}
                        · +{videoQueue.length - 1} video lainnya di antrean
                      {/if}
                    </p>
                  </div>
                  {#if activeVideoItem.status === "processing"}
                    <div class="w-64 h-2 rounded-full bg-surface-container overflow-hidden">
                      <div
                        class="h-full bg-primary rounded-full transition-all duration-200"
                        style="width: {Math.max(8, activeVideoItem.progress)}%"
                      ></div>
                    </div>
                  {/if}
                {:else}
                  <div>
                    <p class="font-headline text-base font-semibold text-on-surface">
                      Seret &amp; lepas file video ke sini, atau klik untuk memilih
                    </p>
                    <p class="text-xs text-on-surface-variant mt-1">
                      FFmpeg otomatis diunduh sekali saja jika belum tersedia di komputer Anda
                    </p>
                  </div>
                {/if}
              </button>
            </section>

            <!-- Before/After Size Comparison Card -->
            <section class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col gap-4">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-sm font-semibold text-on-surface">
                  Perbandingan Ukuran Sebelum &amp; Sesudah
                </span>
                <span class="inline-flex items-center px-2.5 py-1 rounded-full bg-success-container text-on-success-container text-xs font-semibold tabular-nums">
                  {activeVideoItem?.status === "done" ? "Hemat" : "Estimasi Hemat"} {videoEstSavedPct.toFixed(1)}% ({formatBytes(videoEstSaved)})
                </span>
              </div>

              <div class="flex flex-col gap-2.5">
                <div class="flex items-center gap-3">
                  <span class="w-20 text-xs text-on-surface-variant shrink-0">Asli</span>
                  <div class="flex-1 h-2.5 rounded-full bg-surface-container overflow-hidden">
                    <div class="h-full w-full bg-outline rounded-full"></div>
                  </div>
                  <span class="w-24 text-right font-mono text-xs tabular-nums shrink-0">
                    {formatBytes(videoBaseSize)}
                  </span>
                </div>
                <div class="flex items-center gap-3">
                  <span class="w-20 text-xs font-medium text-on-surface shrink-0">
                    {activeVideoItem?.status === "done" ? "Hasil" : "Estimasi"}
                  </span>
                  <div class="flex-1 h-2.5 rounded-full bg-surface-container overflow-hidden">
                    <div
                      class="h-full bg-primary rounded-full transition-all duration-200"
                      style="width: {videoBarWidth}%"
                    ></div>
                  </div>
                  <span class="w-24 text-right font-mono text-xs tabular-nums font-medium text-success shrink-0">
                    {formatBytes(videoEstSize)}
                  </span>
                </div>
              </div>
            </section>

            <!-- Optional Trim Video Card -->
            <section class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col gap-4">
              <div class="flex items-center justify-between">
                <div class="flex items-center gap-2">
                  <Scissors class="w-4 h-4 text-primary" />
                  <h2 class="font-headline text-sm font-semibold text-on-surface">
                    Potong Video (Opsional)
                  </h2>
                </div>
                <span class="text-xs text-on-surface-variant">Kosongkan untuk durasi penuh</span>
              </div>
              <div class="grid grid-cols-2 gap-4">
                <label class="flex flex-col gap-1.5">
                  <span class="text-xs font-medium text-on-surface-variant">Waktu Mulai</span>
                  <input
                    type="text"
                    bind:value={trimStart}
                    placeholder="00:00:00"
                    class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant font-mono text-xs tabular-nums focus:outline-none focus:ring-2 focus:ring-primary"
                  />
                </label>
                <label class="flex flex-col gap-1.5">
                  <span class="text-xs font-medium text-on-surface-variant">Waktu Selesai</span>
                  <input
                    type="text"
                    bind:value={trimEnd}
                    placeholder="mis. 00:02:30"
                    class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant font-mono text-xs tabular-nums focus:outline-none focus:ring-2 focus:ring-primary"
                  />
                </label>
              </div>
            </section>
          </div>

          <!-- Right 5 cols: Compression Configuration Panel -->
          <aside class="lg:col-span-5 bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col gap-5">
            <div class="flex items-center justify-between border-b border-outline-variant pb-3">
              <h2 class="font-headline text-base font-semibold text-on-surface">
                Konfigurasi Kompresi
              </h2>
              <button
                type="button"
                onclick={() => {
                  applyVideoPreset("recommended");
                  videoFormat = "mp4";
                  videoFps = "30";
                  audioBitrate = "128k";
                  muteAudio = false;
                  stripMetadata = true;
                  trimStart = "00:00:00";
                  trimEnd = "";
                }}
                class="text-xs font-semibold text-primary hover:underline cursor-pointer"
              >
                Reset Default
              </button>
            </div>

            <!-- 2x2 Preset Mode Selector -->
            <div class="flex flex-col gap-2">
              <span class="text-xs font-semibold text-on-surface">Mode Kompresi</span>
              <div class="grid grid-cols-2 gap-2">
                {#each [
                  { id: "auto", title: "Otomatis", sub: "Seimbang & cepat" },
                  { id: "max", title: "Kompresi Maksimal", sub: "Ukuran terkecil" },
                  { id: "recommended", title: "Direkomendasikan", sub: "Optimal untuk web" },
                  { id: "high", title: "Kualitas Tinggi", sub: "Detail mendekati asli" },
                ] as opt}
                  {@const active = videoPresetMode === opt.id}
                  <button
                    type="button"
                    onclick={() => applyVideoPreset(opt.id as "auto" | "max" | "recommended" | "high")}
                    class="px-3 py-2.5 rounded-xl text-left cursor-pointer transition-colors {active
                      ? 'border-2 border-primary bg-primary-container text-on-primary-container'
                      : 'border border-outline-variant bg-surface-low text-on-surface hover:border-primary'}"
                  >
                    <span class="block text-xs font-semibold">{opt.title}</span>
                    <span
                      class="block text-[11px] {active
                        ? 'text-on-primary-container/80'
                        : 'text-on-surface-variant'}"
                    >
                      {opt.sub}
                    </span>
                  </button>
                {/each}
              </div>
            </div>

            <!-- Technical Parameters Grid -->
            <div class="grid grid-cols-2 gap-3 pt-2 border-t border-outline-variant">
              <label class="flex flex-col gap-1.5">
                <span class="text-xs font-medium text-on-surface">Resolusi</span>
                <select
                  bind:value={videoResolution}
                  class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs text-on-surface focus:outline-none focus:ring-2 focus:ring-primary"
                >
                  <option value="keep">Asli</option>
                  <option value="2160">2160p (4K)</option>
                  <option value="1440">1440p (2K)</option>
                  <option value="1080">1080p (Full HD)</option>
                  <option value="720">720p (HD)</option>
                  <option value="480">480p (SD)</option>
                </select>
              </label>

              <label class="flex flex-col gap-1.5">
                <span class="text-xs font-medium text-on-surface">Codec Video</span>
                <select
                  bind:value={videoCodec}
                  class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs text-on-surface focus:outline-none focus:ring-2 focus:ring-primary"
                >
                  <option value="h264">H.264 (AVC)</option>
                  <option value="h265">H.265 (HEVC)</option>
                  <option value="vp9">VP9</option>
                </select>
              </label>

              <label class="flex flex-col gap-1.5">
                <span class="text-xs font-medium text-on-surface">Format Output</span>
                <select
                  bind:value={videoFormat}
                  class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs text-on-surface focus:outline-none focus:ring-2 focus:ring-primary"
                >
                  <option value="mp4">MP4</option>
                  <option value="mov">MOV</option>
                  <option value="mkv">MKV</option>
                  <option value="webm">WEBM</option>
                </select>
              </label>

              <label class="flex flex-col gap-1.5">
                <span class="text-xs font-medium text-on-surface">Frame Rate</span>
                <select
                  bind:value={videoFps}
                  class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs text-on-surface focus:outline-none focus:ring-2 focus:ring-primary"
                >
                  <option value="keep">Asli</option>
                  <option value="24">24 FPS</option>
                  <option value="30">30 FPS</option>
                  <option value="60">60 FPS</option>
                </select>
              </label>

              <label class="flex flex-col gap-1.5">
                <span class="text-xs font-medium text-on-surface">CRF ({videoCrf})</span>
                <input
                  type="range"
                  min="18"
                  max="36"
                  bind:value={videoCrf}
                  class="w-full mt-2 accent-primary"
                />
              </label>

              <label class="flex flex-col gap-1.5">
                <span class="text-xs font-medium text-on-surface">Bitrate Audio</span>
                <select
                  bind:value={audioBitrate}
                  disabled={muteAudio}
                  class="w-full px-3 py-2 rounded-xl bg-surface-low border border-outline-variant font-mono text-xs text-on-surface disabled:opacity-45 focus:outline-none focus:ring-2 focus:ring-primary"
                >
                  <option value="96k">96 kbps</option>
                  <option value="128k">128 kbps</option>
                  <option value="192k">192 kbps</option>
                </select>
              </label>
            </div>

            <!-- Toggles -->
            <div class="flex flex-col gap-2.5 pt-2 border-t border-outline-variant text-xs">
              <label class="flex items-center justify-between gap-3 cursor-pointer">
                <span class="text-on-surface">Hapus metadata perangkat &amp; lokasi</span>
                <input type="checkbox" bind:checked={stripMetadata} class="w-4 h-4 rounded accent-primary" />
              </label>
              <label class="flex items-center justify-between gap-3 cursor-pointer">
                <span class="text-on-surface">Hapus trek audio (bisu)</span>
                <input type="checkbox" bind:checked={muteAudio} class="w-4 h-4 rounded accent-primary" />
              </label>
            </div>

            <!-- Primary CTA -->
            <button
              type="button"
              disabled={isCompressing || videoQueue.length === 0}
              onclick={() => compressItems(videoQueue)}
              class="w-full inline-flex items-center justify-center gap-2 px-5 py-3 rounded-xl bg-primary text-on-primary text-sm font-semibold shadow-sm hover:opacity-90 disabled:opacity-45 cursor-pointer transition-opacity"
            >
              {#if isCompressing}
                <Loader2 class="w-4 h-4 animate-spin" />
                <span>Mengompres Video...</span>
              {:else}
                <Minimize2 class="w-4 h-4" />
                <span>Kompres {videoQueue.length > 0 ? `${videoQueue.length} Video` : "Video"}</span>
              {/if}
            </button>
          </aside>
        </div>

      <!-- ==================== PHOTO / PDF / DOCUMENT / BATCH WORKSPACE ==================== -->
      {:else if activePage === "photo" || activePage === "pdf" || activePage === "document" || activePage === "batch"}
        {@const meta =
          activePage === "photo"
            ? {
                title: "Kompres Foto",
                badge: "JPG, PNG, WebP, BMP, TIFF",
                desc: "Optimalkan foto 100% di Rust dengan pengaturan kualitas, resolusi, dan konversi format.",
                filter: "photo" as const,
              }
            : activePage === "pdf"
              ? {
                  title: "Kompres PDF",
                  badge: "PDF (Pure Rust)",
                  desc: "Kompres gambar tertanam dan stream PDF secara lokal tanpa perlu Ghostscript.",
                  filter: "pdf" as const,
                }
              : activePage === "document"
                ? {
                    title: "Kompres Dokumen & ZIP",
                    badge: "DOCX, PPTX, XLSX, ODT, ZIP",
                    desc: "Optimalkan media di dalam dokumen Office dan kemas ulang dengan kompresi level 9.",
                    filter: "document" as const,
                  }
                : {
                    title: "Pemrosesan Batch",
                    badge: "Semua Format",
                    desc: "Kompres foto, video, PDF, dan dokumen secara bersamaan dalam satu antrean.",
                    filter: undefined,
                  }}

        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="flex flex-col gap-1">
            <div class="flex flex-wrap items-center gap-2.5">
              <h1 class="font-headline text-2xl font-bold tracking-tight text-on-surface">
                {meta.title}
              </h1>
              <span class="px-2.5 py-0.5 rounded-full bg-primary-container text-on-primary-container text-xs font-medium">
                {meta.badge}
              </span>
            </div>
            <p class="text-sm text-on-surface-variant">{meta.desc}</p>
          </div>
          <div class="flex items-center gap-2">
            {#if pageQueue.length > 0}
              <button
                type="button"
                onclick={clearQueue}
                disabled={isCompressing}
                class="inline-flex items-center gap-1.5 px-3.5 py-2.5 rounded-xl bg-surface-lowest border border-outline-variant text-xs font-semibold text-on-surface-variant hover:text-error cursor-pointer"
              >
                <Trash2 class="w-4 h-4" />
                <span>Bersihkan</span>
              </button>
            {/if}
            <button
              type="button"
              onclick={() => pickFiles(meta.filter)}
              class="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-primary text-on-primary text-sm font-semibold shadow-sm hover:opacity-90 cursor-pointer"
            >
              <UploadCloud class="w-4 h-4" />
              <span>Tambah File</span>
            </button>
          </div>
        </div>

        <div class="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
          <!-- Left 7 cols: Dropzone + Queue -->
          <div class="lg:col-span-7 flex flex-col gap-4">
            <button
              type="button"
              onclick={() => pickFiles(meta.filter)}
              class="w-full bg-surface-lowest border-2 border-dashed rounded-2xl p-6 text-center flex flex-col items-center gap-2.5 cursor-pointer transition-colors {isDragging
                ? 'border-primary bg-primary-container/40'
                : 'border-primary/60 hover:border-primary'}"
            >
              <UploadCloud class="w-6 h-6 text-primary" />
              <p class="text-sm font-semibold text-on-surface">
                Seret &amp; lepas file ke sini, atau klik untuk memilih
              </p>
              <p class="text-xs text-on-surface-variant">{meta.badge}</p>
            </button>

            <div class="bg-surface-lowest border border-outline-variant rounded-2xl overflow-hidden shadow-xs">
              <div class="px-4 py-3 border-b border-outline-variant bg-surface-low flex items-center justify-between text-xs font-semibold text-on-surface-variant">
                <span>Antrean ({pageQueue.length} file)</span>
                <span>Ukuran</span>
              </div>

              {#if pageQueue.length === 0}
                <div class="p-10 text-center text-xs text-on-surface-variant">
                  Belum ada file di antrean ini.
                </div>
              {:else}
                <div class="divide-y divide-outline-variant">
                  {#each pageQueue as item (item.id)}
                    <div class="p-4 flex flex-col gap-2">
                      <div class="flex items-center justify-between gap-3">
                        <div class="min-w-0">
                          <p class="text-sm font-medium text-on-surface truncate">{item.name}</p>
                          <div class="flex items-center gap-2 text-xs text-on-surface-variant mt-0.5">
                            <span class="font-mono tabular-nums">{formatBytes(item.sizeBytes)}</span>
                            {#if item.status === "done" && item.compressedSize !== undefined}
                              <span>→</span>
                              <span class="font-mono tabular-nums font-medium text-success">
                                {formatBytes(item.compressedSize)} (-{item.savedPercent?.toFixed(1)}%)
                              </span>
                            {:else if item.status === "error"}
                              <span class="text-error">· {item.error}</span>
                            {:else}
                              <span>· {item.stage}</span>
                            {/if}
                          </div>
                        </div>

                        <div class="flex items-center gap-1.5 shrink-0">
                          {#if item.status === "processing"}
                            <Loader2 class="w-4 h-4 animate-spin text-primary" />
                          {:else if item.status === "done" && item.outputPath}
                            <button
                              type="button"
                              onclick={() => openInFolder(item.outputPath!)}
                              class="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-surface-low border border-outline-variant text-xs font-medium hover:border-primary cursor-pointer"
                            >
                              <FolderOpen class="w-3.5 h-3.5 text-primary" />
                              <span>Buka</span>
                            </button>
                          {/if}
                          {#if !isCompressing}
                            <button
                              type="button"
                              onclick={() => removeItem(item.id)}
                              class="p-1.5 rounded-lg text-on-surface-variant hover:text-error hover:bg-surface-low cursor-pointer"
                            >
                              <X class="w-4 h-4" />
                            </button>
                          {/if}
                        </div>
                      </div>

                      {#if item.status === "processing"}
                        <div class="h-1.5 w-full rounded-full bg-surface-container overflow-hidden">
                          <div
                            class="h-full bg-primary rounded-full transition-all duration-150"
                            style="width: {Math.max(10, item.progress)}%"
                          ></div>
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </div>

          <!-- Right 5 cols: Settings -->
          <aside class="lg:col-span-5 bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col gap-5">
            <h2 class="font-headline text-base font-semibold text-on-surface border-b border-outline-variant pb-3">
              Pengaturan Kompresi
            </h2>

            <div class="grid grid-cols-2 gap-2">
              {#each [
                { id: "light", title: "Ringan", sub: "Kualitas tertinggi" },
                { id: "balanced", title: "Seimbang", sub: "Direkomendasikan" },
                { id: "extreme", title: "Ekstrem", sub: "Ukuran terkecil" },
                { id: "custom", title: "Kustom", sub: "Atur manual" },
              ] as opt}
                {@const active = preset === opt.id}
                <button
                  type="button"
                  onclick={() => applyGeneralPreset(opt.id as QualityPreset)}
                  class="px-3 py-2.5 rounded-xl text-left cursor-pointer transition-colors {active
                    ? 'border-2 border-primary bg-primary-container text-on-primary-container'
                    : 'border border-outline-variant bg-surface-low text-on-surface hover:border-primary'}"
                >
                  <span class="block text-xs font-semibold">{opt.title}</span>
                  <span class="block text-[11px] {active ? 'text-on-primary-container/80' : 'text-on-surface-variant'}">
                    {opt.sub}
                  </span>
                </button>
              {/each}
            </div>

            <div class="space-y-3.5 pt-2 border-t border-outline-variant text-xs">
              <div>
                <div class="flex justify-between mb-1">
                  <span class="font-medium text-on-surface">Kualitas Gambar / PDF</span>
                  <span class="font-mono text-primary font-medium">{imageQuality}%</span>
                </div>
                <input
                  type="range"
                  min="20"
                  max="95"
                  bind:value={imageQuality}
                  oninput={() => (preset = "custom")}
                  class="w-full accent-primary"
                />
              </div>

              {#if activePage === "photo" || activePage === "batch"}
                <div class="grid grid-cols-2 gap-3">
                  <label class="flex flex-col gap-1.5">
                    <span class="font-medium text-on-surface">Resolusi Maks</span>
                    <select
                      bind:value={maxDimension}
                      onchange={() => (preset = "custom")}
                      class="px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs text-on-surface"
                    >
                      <option value="none">Asli</option>
                      <option value="2560">2560 px (2K)</option>
                      <option value="1920">1920 px (FHD)</option>
                      <option value="1280">1280 px (HD)</option>
                    </select>
                  </label>
                  <label class="flex flex-col gap-1.5">
                    <span class="font-medium text-on-surface">Format Output</span>
                    <select
                      bind:value={convertImageTo}
                      class="px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs text-on-surface"
                    >
                      <option value="keep">Format Asli</option>
                      <option value="jpg">JPG</option>
                      <option value="webp">WebP</option>
                      <option value="png">PNG</option>
                    </select>
                  </label>
                </div>
              {/if}

              <div class="pt-2 border-t border-outline-variant space-y-2">
                <span class="block font-medium text-on-surface">Folder Output</span>
                <button
                  type="button"
                  onclick={pickOutputDir}
                  class="w-full flex items-center justify-between gap-2 px-3 py-2.5 rounded-xl bg-surface-low border border-outline-variant text-left hover:border-primary cursor-pointer"
                >
                  <span class="flex items-center gap-2 min-w-0">
                    <Folder class="w-4 h-4 text-primary shrink-0" />
                    <span class="truncate">{outputDir ?? "Folder asal (+ _squished)"}</span>
                  </span>
                  {#if outputDir}
                    <span
                      role="button"
                      tabindex="0"
                      onclick={(e) => {
                        e.stopPropagation();
                        outputDir = null;
                      }}
                      onkeydown={(e) => {
                        if (e.key === "Enter") {
                          e.stopPropagation();
                          outputDir = null;
                        }
                      }}
                      class="p-0.5 rounded hover:bg-surface-container"
                    >
                      <X class="w-3.5 h-3.5" />
                    </span>
                  {/if}
                </button>
              </div>
            </div>

            <button
              type="button"
              disabled={isCompressing || pageQueue.length === 0}
              onclick={() => compressItems(pageQueue)}
              class="w-full inline-flex items-center justify-center gap-2 px-5 py-3 rounded-xl bg-primary text-on-primary text-sm font-semibold shadow-sm hover:opacity-90 disabled:opacity-45 cursor-pointer transition-opacity"
            >
              {#if isCompressing}
                <Loader2 class="w-4 h-4 animate-spin" />
                <span>Sedang Mengompres...</span>
              {:else}
                <Sparkles class="w-4 h-4" />
                <span>Kompres {pageQueue.length > 0 ? `${pageQueue.length} File` : "File"}</span>
              {/if}
            </button>
          </aside>
        </div>

      <!-- ==================== RIWAYAT VIEW ==================== -->
      {:else if activePage === "history"}
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 class="font-headline text-2xl font-bold tracking-tight text-on-surface">
              Riwayat Kompresi
            </h1>
            <p class="text-sm text-on-surface-variant">
              Daftar file yang telah berhasil dioptimalkan di perangkat ini.
            </p>
          </div>
          {#if history.length > 0}
            <button
              type="button"
              onclick={clearHistory}
              class="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-surface-lowest border border-outline-variant text-xs font-semibold text-error hover:bg-error-container cursor-pointer"
            >
              <Trash2 class="w-4 h-4" />
              <span>Hapus Riwayat</span>
            </button>
          {/if}
        </div>

        <div class="bg-surface-lowest border border-outline-variant rounded-2xl overflow-hidden shadow-xs">
          <div class="overflow-x-auto">
            <table class="w-full text-left border-collapse">
              <thead>
                <tr class="border-b border-outline-variant bg-surface-low text-xs font-medium text-on-surface-variant">
                  <th class="px-5 py-3.5">Nama File</th>
                  <th class="px-5 py-3.5">Kategori</th>
                  <th class="px-5 py-3.5">Ukuran Asli</th>
                  <th class="px-5 py-3.5">Ukuran Hasil</th>
                  <th class="px-5 py-3.5">Status</th>
                  <th class="px-5 py-3.5 text-right">Buka</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-outline-variant text-sm">
                {#if filteredHistory.length === 0}
                  <tr>
                    <td colspan="6" class="px-5 py-12 text-center text-sm text-on-surface-variant">
                      Belum ada riwayat kompresi.
                    </td>
                  </tr>
                {:else}
                  {#each filteredHistory as row (row.id)}
                    <tr class="hover:bg-surface-low/60">
                      <td class="px-5 py-3.5 font-medium">{row.name}</td>
                      <td class="px-5 py-3.5 text-xs text-on-surface-variant">
                        {categoryLabel(row.category)}
                      </td>
                      <td class="px-5 py-3.5 font-mono text-xs tabular-nums text-on-surface-variant">
                        {formatBytes(row.originalSize)}
                      </td>
                      <td class="px-5 py-3.5 font-mono text-xs tabular-nums font-medium text-success">
                        {formatBytes(row.compressedSize)} (-{row.savedPercent.toFixed(1)}%)
                      </td>
                      <td class="px-5 py-3.5">
                        <span
                          class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium {row.status ===
                          'done'
                            ? 'bg-success-container text-on-success-container'
                            : 'bg-error-container text-on-error-container'}"
                        >
                          {row.status === "done" ? "Selesai" : "Gagal"}
                        </span>
                      </td>
                      <td class="px-5 py-3.5 text-right">
                        <button
                          type="button"
                          disabled={!row.outputPath}
                          onclick={() => openInFolder(row.outputPath)}
                          class="p-1.5 rounded-lg text-on-surface-variant hover:text-primary hover:bg-surface-container disabled:opacity-35 cursor-pointer"
                        >
                          <FolderOpen class="w-4 h-4" />
                        </button>
                      </td>
                    </tr>
                  {/each}
                {/if}
              </tbody>
            </table>
          </div>
        </div>

      <!-- ==================== PENGATURAN VIEW ==================== -->
      {:else if activePage === "settings"}
        <div>
          <h1 class="font-headline text-2xl font-bold tracking-tight text-on-surface">
            Pengaturan Aplikasi
          </h1>
          <p class="text-sm text-on-surface-variant">
            Atur tampilan, folder output default, dan mesin video FFmpeg lokal.
          </p>
        </div>

        <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <section class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col gap-4">
            <h2 class="font-headline text-base font-semibold text-on-surface">Tampilan &amp; Output</h2>

            <div class="flex items-center justify-between gap-4 py-2 border-b border-outline-variant">
              <div>
                <p class="text-sm font-medium text-on-surface">Tema Tampilan</p>
                <p class="text-xs text-on-surface-variant">Pilih mode terang atau gelap</p>
              </div>
              <button
                type="button"
                onclick={toggleTheme}
                class="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs font-semibold text-on-surface hover:border-primary cursor-pointer"
              >
                {#if isDark}
                  <Sun class="w-4 h-4 text-primary" />
                  <span>Mode Terang</span>
                {:else}
                  <Moon class="w-4 h-4 text-primary" />
                  <span>Mode Gelap</span>
                {/if}
              </button>
            </div>

            <div class="flex flex-col gap-2">
              <p class="text-sm font-medium text-on-surface">Folder Output Default</p>
              <button
                type="button"
                onclick={pickOutputDir}
                class="w-full flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-xl bg-surface-low border border-outline-variant text-xs hover:border-primary cursor-pointer"
              >
                <span class="flex items-center gap-2 min-w-0">
                  <Folder class="w-4 h-4 text-primary shrink-0" />
                  <span class="truncate">{outputDir ?? "Sama dengan folder asal (+ _squished)"}</span>
                </span>
                <span class="text-primary font-semibold shrink-0">Ubah</span>
              </button>
            </div>

            <label class="flex items-center justify-between gap-3 pt-1 cursor-pointer">
              <div>
                <p class="text-sm font-medium text-on-surface">Timpa file asli secara default</p>
                <p class="text-xs text-on-surface-variant">Langsung mengganti file lama dengan versi terkompresi</p>
              </div>
              <input type="checkbox" bind:checked={overwrite} class="w-4 h-4 rounded accent-primary" />
            </label>
          </section>

          <section class="bg-surface-lowest border border-outline-variant rounded-2xl p-5 shadow-xs flex flex-col gap-4">
            <h2 class="font-headline text-base font-semibold text-on-surface">
              Mesin Video (FFmpeg On-Demand)
            </h2>
            <p class="text-xs leading-relaxed text-on-surface-variant">
              Squish menjaga ukuran installer tetap super kecil. FFmpeg hanya diunduh sekali saat dibutuhkan untuk kompresi video, lalu disimpan secara lokal di AppData.
            </p>

            <div class="rounded-xl bg-surface-low border border-outline-variant p-4 flex items-center justify-between gap-4">
              <div>
                <p class="text-sm font-semibold text-on-surface">
                  Status: {ffmpegStatus.installed ? "Terpasang & Siap" : "Belum Diunduh"}
                </p>
                <p class="text-xs text-on-surface-variant font-mono mt-0.5 truncate max-w-xs">
                  {ffmpegStatus.path ?? "Otomatis diunduh saat kompresi video pertama"}
                </p>
              </div>
              {#if !ffmpegStatus.installed}
                <button
                  type="button"
                  disabled={isDownloadingFfmpeg}
                  onclick={handleDownloadFfmpeg}
                  class="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-primary text-on-primary text-xs font-semibold hover:opacity-90 disabled:opacity-45 cursor-pointer shrink-0"
                >
                  {#if isDownloadingFfmpeg}
                    <Loader2 class="w-3.5 h-3.5 animate-spin" />
                    <span>Mengunduh...</span>
                  {:else}
                    <Download class="w-3.5 h-3.5" />
                    <span>Unduh Sekarang</span>
                  {/if}
                </button>
              {/if}
            </div>
          </section>
        </div>
      {/if}
    </main>
  </div>
</div>
