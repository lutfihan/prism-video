<div align="center">

# Prism

**Ultra-fast, Apple-inspired GPU video resolution converter for Windows — built in Rust.**

[![Download](https://img.shields.io/badge/Download-v1.0.0%20Windows%20x64-0A84FF?style=flat-square&logo=github)](https://github.com/lutfihan/prism-video/releases/latest)
[![Platform](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4?style=flat-square&logo=windows)](https://github.com/lutfihan/prism-video/releases/latest)
[![Language](https://img.shields.io/badge/Rust-Native%20~1.4MB-DEA584?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![GPU](https://img.shields.io/badge/GPU-NVENC%20%7C%20QSV%20%7C%20AMF%20%7C%20CPU-34C759?style=flat-square)](https://ffmpeg.org/)
[![License](https://img.shields.io/badge/License-MIT-blue?style=flat-square)](LICENSE)

*Downscale 4K / 2K videos to 1080p, 720p, 480p, or Discord-ready sizes in seconds with zero-copy GPU acceleration, parallel multi-video encoding, built-in QuickTime-style playback & visual trimming.*

</div>

---

## Preview

| Compact Apple Light Mode | Maximized 3-Pane Dark Pro Studio |
| :---: | :---: |
| <a href="https://raw.githubusercontent.com/lutfihan/prism-video/main/docs/preview-light.png" target="_blank"><img src="https://raw.githubusercontent.com/lutfihan/prism-video/main/docs/preview-light.png" alt="Prism Light Mode" /></a> | <a href="https://raw.githubusercontent.com/lutfihan/prism-video/main/docs/preview-studio-dark.png" target="_blank"><img src="https://raw.githubusercontent.com/lutfihan/prism-video/main/docs/preview-studio-dark.png" alt="Prism Dark Studio" /></a> |

---

## Key Features

- **Zero-Copy GPU Pipeline (`CUDA` + `NVENC` / `Intel QSV` / `AMD AMF` + CPU Fallback)**
  Automatically detects your GPU on launch. On NVIDIA GPUs, decodes on GPU (`-hwaccel cuda`), scales on GPU (`scale_cuda` Lanczos), encodes via `h264_nvenc` / `hevc_nvenc` / `av1_nvenc`, and stream-copies compatible audio losslessly (`-c:a copy`).
- **Parallel Multi-Video Encoding (`1x` / `2x` / `3x`)**
  Take full advantage of multi-NVENC GPUs (RTX 40/50 series) and hardware encoders to process 2 or 3 videos simultaneously across large 50–100+ clip folders.
- **Smart Skip Filter (`Auto-skip ≤ Target`)**
  Drop an entire folder of mixed 4K, 2K, 1080p, and 720p clips — Prism automatically skips videos already at or below your target resolution (or lets you prune them with one click).
- **Pre-Conversion MB/GB Drop Estimator**
  See projected output sizes right on every resolution card (`4K / 2K / 1080p / 720p / 480p`), on the live storage-savings bar (`-75%`), and across your entire multi-video queue before pressing Convert.
- **Built-in Apple QuickTime-Style Player & Visual Trim (`✂`)**
  Stream and scrub multi-gigabyte local videos instantly via a zero-bloat Rust HTTP Range (`206 Partial Content`) loopback server, expand smoothly into Cinema Theater (`F` / double-click), compare **Original vs Converted** inline, and visually trim start/end points per clip.
- **Target File Size Presets (Discord `10 MB` / `25 MB` / `50 MB`)**
  Automatically calculates exact video & audio bitrates for your clip's duration (and trim window) so outputs stay safely under upload limits.
- **Save Copy or Safe Atomic Replace**
  Keep originals untouched (`video_1080p.mp4`) or replace originals in-place using safe atomic backup-and-swap (zero risk of losing files on cancel or crash).
- **Windows Explorer Integration & Bilingual UI (`TR` / `EN`)**
  One-click toggles inside **Settings (⚙)** for **Desktop Shortcut**, **Windows Explorer Right-Click Menu (`Convert with Prism`)** on videos & folders (no Admin UAC required!), **TR / EN** language switching, and **1-Click FFmpeg WinGet Setup** if FFmpeg isn't installed yet.
- **Tiny Native Footprint**
  ~1.4 MB standalone Rust binary using native Windows WebView2 — zero Electron bloat.

---

## Speed Benchmark (NVIDIA RTX 5070 Ti Laptop GPU)

| Conversion (3s 2K `2560×1440 @ 60fps` Clip) | Pipeline | Time |
| :--- | :--- | :---: |
| **2K → 1080p** (H.264, Turbo) | `CUDA + scale_cuda + h264_nvenc` | **0.45s** |
| **2K → 720p** (H.265/HEVC, Balanced) | `CUDA + scale_cuda + hevc_nvenc` | **0.45s** |
| **2K → 1080p** (AV1, Balanced) | `CUDA + scale_cuda + av1_nvenc` | **0.74s** |

---

## Installation (Windows 10 / 11)

1. Download **`Prism-v1.0.0-Windows-x64.zip`** from the **[Latest Release](https://github.com/lutfihan/prism-video/releases/latest)** page.
2. Extract the folder (`Prism.exe` and `WebView2Loader.dll` must stay in the same folder).
3. Double-click **`Prism.exe`**.
   - If FFmpeg is not installed on your PC, Prism displays a **1-click "Install FFmpeg (WinGet)"** button right inside the app (or run `winget install Gyan.FFmpeg` in PowerShell).
4. Optional: Open the **⚙ Settings** icon in the top-right to enable **Desktop Shortcut** and **Windows Right-Click Menu** with one click.

---

## Building from Source

### Prerequisites
- [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc` or `stable-x86_64-pc-windows-gnu` with MSYS2)
- [FFmpeg](https://www.gyan.dev/ffmpeg/builds/) on `PATH` (`winget install Gyan.FFmpeg`)

### Build & Test

```bat
:: Run unit & live GPU pipeline tests
cargo test -- --nocapture

:: Build optimized release executable into dist\Prism.exe
build.bat
```

---

## Türkçe Özet

**Prism**, **Rust** ile geliştirilmiş, **Apple macOS** tasarım diline sahip, Windows için ultra hızlı GPU destekli video çözünürlük dönüştürücüsüdür.

- **4K / 2K → 1080p / 720p / 480p / Özel** dönüşümleri NVIDIA NVENC (CUDA), Intel QSV, AMD AMF veya CPU ile saniyeler içinde yapar.
- **Paralel `1x / 2x / 3x` GPU dönüştürme** ve **Akıllı Atla (`≤ hedef çözünürlük`)** filtresi ile 70+ videoluk büyük klasörleri zahmetsizce işler.
- **Dönüştürmeden önce canlı MB/GB düşüş tahmini**, **uygulama içi oynatıcı & görsel kırpma (`✂`)**, **Discord 10/25/50 MB hedef boyut**, **Kopya Kaydet / Güvenli Değiştir**, **Masaüstü Kısayolu** ve **Windows Sağ Tık Menüsü ("Prism ile Dönüştür")** dahildir.

---

## License

MIT License — see [LICENSE](LICENSE).
