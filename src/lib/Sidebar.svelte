<script lang="ts">
  import {
    LayoutDashboard,
    Video,
    Image,
    FileText,
    Archive,
    Layers,
    History,
    Settings,
    PanelLeftClose,
    PanelLeftOpen,
    Cpu,
    Download,
    Loader2,
    CheckCircle2,
  } from "lucide-svelte";
  import Logo from "./Logo.svelte";
  import type { ActivePage, FfmpegDownloadProgress, FfmpegStatus } from "./types";

  interface Props {
    activePage: ActivePage;
    collapsed: boolean;
    queueCount: number;
    ffmpegStatus: FfmpegStatus;
    isDownloadingFfmpeg: boolean;
    ffmpegProgress: FfmpegDownloadProgress | null;
    onNavigate: (page: ActivePage) => void;
    onToggleCollapse: () => void;
    onDownloadFfmpeg: () => void;
  }

  let {
    activePage,
    collapsed,
    queueCount,
    ffmpegStatus,
    isDownloadingFfmpeg,
    ffmpegProgress,
    onNavigate,
    onToggleCollapse,
    onDownloadFfmpeg,
  }: Props = $props();

  const mainNav: { id: ActivePage; label: string; icon: typeof LayoutDashboard }[] = [
    { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
    { id: "video", label: "Kompres Video", icon: Video },
    { id: "photo", label: "Kompres Foto", icon: Image },
    { id: "pdf", label: "Kompres PDF", icon: FileText },
    { id: "document", label: "Dokumen & ZIP", icon: Archive },
    { id: "batch", label: "Pemrosesan Batch", icon: Layers },
  ];

  const utilNav: { id: ActivePage; label: string; icon: typeof History }[] = [
    { id: "history", label: "Riwayat", icon: History },
    { id: "settings", label: "Pengaturan", icon: Settings },
  ];
</script>

<aside
  aria-label="Navigasi utama"
  class="{collapsed
    ? 'w-[76px]'
    : 'w-64'} shrink-0 h-screen sticky top-0 bg-surface-lowest border-r border-outline-variant flex flex-col justify-between transition-all duration-150"
>
  <div class="flex flex-col min-h-0">
    <!-- Brand Header -->
    <div class="h-16 px-4 flex items-center justify-between border-b border-outline-variant">
      <button
        type="button"
        onclick={() => onNavigate("dashboard")}
        class="flex items-center gap-2.5 cursor-pointer rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
      >
        <Logo size={34} />
        {#if !collapsed}
          <span class="font-headline text-[19px] font-bold tracking-tight text-on-surface">
            Squish
          </span>
        {/if}
      </button>

      <button
        type="button"
        onclick={onToggleCollapse}
        aria-label={collapsed ? "Perluas sidebar" : "Ciutkan sidebar"}
        class="p-1.5 rounded-lg text-on-surface-variant hover:bg-surface-low hover:text-on-surface cursor-pointer transition-colors"
      >
        {#if collapsed}
          <PanelLeftOpen class="w-4 h-4" />
        {:else}
          <PanelLeftClose class="w-4 h-4" />
        {/if}
      </button>
    </div>

    <!-- Menu Navigasi -->
    <nav class="p-3 flex flex-col gap-1 overflow-y-auto">
      {#each mainNav as item}
        {@const Icon = item.icon}
        {@const isActive = activePage === item.id}
        <button
          type="button"
          onclick={() => onNavigate(item.id)}
          title={collapsed ? item.label : undefined}
          class="flex items-center {collapsed
            ? 'justify-center px-2'
            : 'justify-between px-3'} py-2.5 rounded-xl text-sm cursor-pointer transition-colors {isActive
            ? 'bg-primary-container text-on-primary-container font-semibold'
            : 'text-on-surface-variant hover:bg-surface-low hover:text-on-surface font-normal'}"
        >
          <span class="flex items-center gap-3 min-w-0">
            <Icon class="w-4 h-4 shrink-0" />
            {#if !collapsed}
              <span class="truncate">{item.label}</span>
            {/if}
          </span>
          {#if !collapsed && item.id === "batch" && queueCount > 0}
            <span
              class="px-2 py-0.5 rounded-full text-[11px] font-semibold tabular-nums bg-primary text-on-primary"
            >
              {queueCount}
            </span>
          {/if}
        </button>
      {/each}

      <div class="my-2 border-t border-outline-variant"></div>

      {#each utilNav as item}
        {@const Icon = item.icon}
        {@const isActive = activePage === item.id}
        <button
          type="button"
          onclick={() => onNavigate(item.id)}
          title={collapsed ? item.label : undefined}
          class="flex items-center {collapsed
            ? 'justify-center px-2'
            : 'gap-3 px-3'} py-2.5 rounded-xl text-sm cursor-pointer transition-colors {isActive
            ? 'bg-primary-container text-on-primary-container font-semibold'
            : 'text-on-surface-variant hover:bg-surface-low hover:text-on-surface font-normal'}"
        >
          <Icon class="w-4 h-4 shrink-0" />
          {#if !collapsed}
            <span class="truncate">{item.label}</span>
          {/if}
        </button>
      {/each}
    </nav>
  </div>

  <!-- Bottom Local Engine Status (No Subscription / No Cloud) -->
  <div class="p-3 border-t border-outline-variant">
    {#if !collapsed}
      <div class="bg-surface-low rounded-xl p-3 flex flex-col gap-2.5">
        <div class="flex items-center justify-between">
          <span class="flex items-center gap-1.5 text-xs font-semibold text-on-surface">
            <Cpu class="w-3.5 h-3.5 text-primary" />
            Mesin Lokal
          </span>
          <span
            class="text-[11px] font-mono font-medium px-2 py-0.5 rounded-full bg-success-container text-on-success-container"
          >
            100% Gratis
          </span>
        </div>

        <p class="text-[11px] leading-relaxed text-on-surface-variant">
          Foto, PDF &amp; Dokumen berjalan langsung dengan Rust tanpa internet.
        </p>

        {#if isDownloadingFfmpeg && ffmpegProgress}
          <div class="flex flex-col gap-1.5 pt-1 border-t border-outline-variant">
            <div class="flex items-center justify-between text-[11px]">
              <span class="flex items-center gap-1.5 text-primary font-medium truncate">
                <Loader2 class="w-3 h-3 animate-spin shrink-0" />
                Mengunduh FFmpeg...
              </span>
              <span class="font-mono tabular-nums text-primary">
                {ffmpegProgress.percent.toFixed(0)}%
              </span>
            </div>
            <div class="w-full h-1.5 rounded-full bg-surface-container overflow-hidden">
              <div
                class="h-full rounded-full bg-primary transition-all duration-150"
                style="width: {ffmpegProgress.percent}%"
              ></div>
            </div>
          </div>
        {:else if ffmpegStatus.installed}
          <div
            class="flex items-center gap-1.5 pt-1 border-t border-outline-variant text-[11px] font-medium text-success"
          >
            <CheckCircle2 class="w-3.5 h-3.5 shrink-0" />
            <span>FFmpeg Video Siap ({ffmpegStatus.source === "local" ? "Lokal" : "Sistem"})</span>
          </div>
        {:else}
          <button
            type="button"
            onclick={onDownloadFfmpeg}
            class="mt-0.5 w-full inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-surface-lowest border border-outline-variant text-xs font-medium text-on-surface hover:border-primary hover:text-primary cursor-pointer transition-colors"
          >
            <Download class="w-3.5 h-3.5 text-primary" />
            <span>Unduh FFmpeg Video</span>
          </button>
        {/if}
      </div>
    {:else}
      <button
        type="button"
        onclick={onDownloadFfmpeg}
        title={ffmpegStatus.installed ? "Mesin Lokal & FFmpeg Siap" : "Unduh Mesin Video (FFmpeg)"}
        class="w-full flex items-center justify-center p-2.5 rounded-xl bg-surface-low text-primary hover:bg-primary-container cursor-pointer transition-colors"
      >
        <Cpu class="w-4 h-4" />
      </button>
    {/if}
  </div>
</aside>
