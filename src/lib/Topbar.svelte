<script lang="ts">
  import { Search, Moon, Sun, Plus, CheckCircle2, Download, Loader2 } from "lucide-svelte";
  import type { FfmpegDownloadProgress, FfmpegStatus } from "./types";

  interface Props {
    searchQuery: string;
    isDark: boolean;
    ffmpegStatus: FfmpegStatus;
    isDownloadingFfmpeg: boolean;
    ffmpegProgress: FfmpegDownloadProgress | null;
    onSearchChange: (q: string) => void;
    onToggleTheme: () => void;
    onPickFiles: () => void;
    onDownloadFfmpeg: () => void;
  }

  let {
    searchQuery,
    isDark,
    ffmpegStatus,
    isDownloadingFfmpeg,
    ffmpegProgress,
    onSearchChange,
    onToggleTheme,
    onPickFiles,
    onDownloadFfmpeg,
  }: Props = $props();
</script>

<header
  class="h-16 px-6 bg-surface-lowest border-b border-outline-variant flex items-center justify-between gap-4 sticky top-0 z-20"
>
  <!-- Global Search -->
  <div class="flex-1 max-w-md">
    <label class="block">
      <span class="sr-only">Cari alat kompresi atau riwayat</span>
      <div class="relative flex items-center">
        <span class="absolute left-3.5 text-on-surface-variant pointer-events-none flex items-center">
          <Search class="w-4 h-4" />
        </span>
        <input
          type="search"
          value={searchQuery}
          oninput={(e) => onSearchChange(e.currentTarget.value)}
          placeholder="Cari alat kompresi, format, atau riwayat..."
          class="w-full pl-10 pr-4 py-2 rounded-xl bg-surface-low border border-outline-variant text-sm text-on-surface placeholder:text-on-surface-variant focus:outline-none focus:ring-2 focus:ring-primary focus:bg-surface-lowest transition-colors"
        />
      </div>
    </label>
  </div>

  <!-- Right Controls (No subscription buttons) -->
  <div class="flex items-center gap-2.5">
    {#if isDownloadingFfmpeg && ffmpegProgress}
      <div
        class="hidden sm:inline-flex items-center gap-2 px-3 py-1.5 rounded-xl bg-primary-container text-on-primary-container text-xs font-medium"
      >
        <Loader2 class="w-3.5 h-3.5 animate-spin" />
        <span>FFmpeg {ffmpegProgress.percent.toFixed(0)}%</span>
      </div>
    {:else if ffmpegStatus.installed}
      <div
        class="hidden sm:inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-success-container text-on-success-container text-xs font-medium"
      >
        <CheckCircle2 class="w-3.5 h-3.5" />
        <span>FFmpeg Siap</span>
      </div>
    {:else}
      <button
        type="button"
        onclick={onDownloadFfmpeg}
        class="hidden sm:inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-surface-low border border-outline-variant text-xs font-medium text-on-surface hover:border-primary cursor-pointer transition-colors"
      >
        <Download class="w-3.5 h-3.5 text-primary" />
        <span>Auto-Download FFmpeg</span>
      </button>
    {/if}

    <!-- Light/Dark Mode Switcher -->
    <button
      type="button"
      onclick={onToggleTheme}
      aria-label="Ganti tema tampilan"
      class="inline-flex items-center justify-center w-10 h-10 rounded-xl bg-surface-lowest border border-outline-variant text-on-surface-variant hover:text-on-surface hover:bg-surface-low cursor-pointer transition-colors"
    >
      {#if isDark}
        <Sun class="w-4 h-4" />
      {:else}
        <Moon class="w-4 h-4" />
      {/if}
    </button>

    <!-- Quick Add File CTA -->
    <button
      type="button"
      onclick={onPickFiles}
      class="inline-flex items-center justify-center gap-2 px-4 py-2 rounded-xl bg-primary text-on-primary text-sm font-semibold shadow-sm hover:opacity-90 cursor-pointer transition-opacity"
    >
      <Plus class="w-4 h-4" />
      <span>Tambah File</span>
    </button>
  </div>
</header>
