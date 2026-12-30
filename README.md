# Squish — Local File Compressor (Rust + Tauri + Svelte)

Aplikasi desktop ringan dan cepat untuk mengecilkan ukuran **foto**, **video**, **PDF**, **dokumen Office (DOCX, PPTX, XLSX)**, dan **arsip ZIP** secara **100% lokal** di perangkatmu.

## Fitur Utama

- **Foto (100% Pure Rust)**: Mendukung `JPG`, `PNG`, `WebP`, `BMP`, `TIFF`, `GIF` — atur kualitas, batas resolusi, konversi format, dan optimasi PNG dengan `oxipng`.
- **Dokumen & Arsip (100% Pure Rust)**:
  - **PDF**: Kompresi ulang gambar tertanam di dalam PDF, hapus objek tak terpakai, dan kompresi stream (tanpa perlu Ghostscript).
  - **Office (`DOCX`, `PPTX`, `XLSX`, `ODT`, `ODP`, `ODS`) & `ZIP`**: Otomatis mengompres gambar di dalam dokumen lalu mengemas ulang dengan kompresi deflate level 9.
- **Video (Auto-Download FFmpeg On-Demand)**:
  - Installer aplikasi tetap sangat kecil karena FFmpeg tidak ikut di-bundle.
  - Saat pertama kali mengompres video (atau lewat tombol **Unduh Mesin Video**), Squish otomatis mengunduh FFmpeg sekali saja ke folder AppData pengguna dengan progress bar real-time, lalu menggunakannya secara offline seterusnya.
- **Drag & Drop + Batch Processing**: Seret banyak file sekaligus, pilih preset (**Ringan**, **Seimbang**, **Ekstrem**, atau **Kustom**), lihat perbandingan ukuran sebelum & sesudah, dan buka folder hasil dengan 1 klik.

## Prasyarat Build (Windows)

1. **Node.js** (sudah terpasang)
2. **Rust (`rustup`)**: https://rustup.rs/
3. **Visual Studio C++ Build Tools** (workload *Desktop development with C++*): https://visualstudio.microsoft.com/visual-cpp-build-tools/

Atau instal cepat via `winget`:
```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

## Cara Menjalankan & Build Installer

```powershell
# 1. Jalankan mode development
npm run tauri dev

# 2. Build installer siap share (.exe NSIS & .msi)
npm run tauri build
```

Hasil installer akan muncul di:
`src-tauri/target/release/bundle/nsis/` dan `src-tauri/target/release/bundle/msi/`.

## Mengganti Logo / Icon Aplikasi

Jika kamu ingin mengganti logo (misalnya dengan gambar PNG hasil AI):
```powershell
npx tauri icon path\ke\logo-1024x1024.png
```
