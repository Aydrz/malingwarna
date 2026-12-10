<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/svg/malingwarna-lockup-horizontal-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="brand/svg/malingwarna-lockup-horizontal-light.svg">
    <img alt="MalingWarna" src="brand/svg/malingwarna-lockup-horizontal-light.svg" width="320">
  </picture>
</p>

# MalingWarna Desktop

MalingWarna is an offline Windows color grading application built with Rust and Tauri v2. Load a reference photo and it extracts tone curves, 8-channel HSL, 3-way color grading, camera calibration, and grain into Adobe Lightroom presets (`.xmp`) and 3D LUTs (`.cube`).

All image decoding, RAW preview extraction, color analysis, and file export run locally on Windows. The binary makes no network calls and ships as one portable `MalingWarna.exe` executable.

## Interface preview

<p align="center">
  <img src="docs/screenshots/malingwarna-dark.png" alt="MalingWarna neutral darkroom interface with split Before/After view and live histogram" width="100%">
</p>

<p align="center">
  <img src="docs/screenshots/malingwarna-light.png" alt="MalingWarna archival light interface with interactive tone curve editor and histogram silhouette" width="100%">
</p>

## What it does

### Two grading modes

In single-reference mode (Mode 1), MalingWarna analyzes one reference photo to build a base preset and 3D LUT. Add a target photo to switch to matched mode (Mode 2), where the engine computes the color delta between the reference and target so you can compare results live with a draggable Before/After divider or a 3-panel contact sheet.

### Input formats and camera RAW previews

You can open files through the native dialog, drag them onto the window, or paste from the clipboard (`Ctrl+V`). Standard `JPG`, `PNG`, `WEBP`, and `TIFF` files decode directly. For camera RAW containers (`.ARW`, `.CR2`, `.CR3`, `.NEF`, `.DNG`, `.RAF`, `.ORF`, `.RW2`, `.PEF`, and `.SRW`), the pure Rust parser reads the embedded JPEG preview so large files open quickly.

### Automatic preview proxies and zero-encode live canvas

When you drop or open a photo, the Rust engine builds three lightweight working proxies in parallel using `rayon` (about 3 ms to downscale a 24 MP frame):

- 320 px JPEG thumbnails for the source sidebar
- 720 px fast interactive proxy while dragging sliders, curves, or color wheels
- 1080 px sharp preview that settles automatically 120 ms after you release a control

Live grading frames stream from Rust to an HTML `<canvas>` as a zero-encode `MWF1` binary packet carrying both raw RGBA pixels and the 256-bin RGB/luminance histogram in a single IPC call (4 ms at 720p, 10 ms at 1080p in release builds). A single-flight coalescing scheduler prevents queued renders from piling up during rapid edits.

### Grading controls and workstation themes

The inspector provides Preset Amount (`0%` to `200%`), Basic Tone, Presence, Fritsch-Carlson monotone cubic Hermite tone curves (`Luma`, `R`, `G`, `B`) with a background histogram silhouette, a single-row 8-channel HSL swatch strip, an interactive polar 3-Way Color Grading wheel, Camera Calibration, Film Grain, and Vignette.

Skin-Tone Guard stays on by default, clamping Orange Hue to `-12..+12` and Orange Saturation to `-20..+18` to keep portraits natural. RAW-Safe WB keeps camera white balance at `As Shot` (`tempDelta = 0`, `tintDelta = 0`) so presets work across mixed lighting without tinting raw files.

The Bilah Vermilion interface pairs a color-neutral darkroom theme (`#0D0C0C` / `#121110`) and an archival light theme (`#E6E4E1` / `#F4F3F1`) with a 4-band responsive layout that adapts from desktop workstations down to narrow split windows.

### Exports and local storage

- Lightroom preset (`.xmp`): Adobe Camera Raw XML (`ProcessVersion="15.4"`, `Version="17.4"`, `SupportsAmount="True"`, uppercase 32-hex `crs:UUID`, full XML escaping).
- 3D LUT (`.cube`): Adobe/Iridas format at size `17`, `33` (`35,937` RGB rows), or `65` in standard `B -> G -> R` order.
- Comparison strip (`.png`): side-by-side `REFERENCE | BEFORE | AFTER` (or `BEFORE | AFTER` in Mode 1).
- Direct Lightroom Classic install: writes the `.xmp` atomically into `%APPDATA%\Adobe\CameraRaw\Settings\<Group>\`.
- Local project state: save or reload `.json` recipes anywhere, with your last 20 presets and app settings stored in `%APPDATA%\MalingWarna\`.

### Standalone packaging

A small C loader shim embeds Microsoft's `WebView2Loader.dll` inside `MalingWarna.exe` and extracts it on first launch to `%LOCALAPPDATA%\MalingWarna\runtime\`. You can place `MalingWarna.exe` in any folder on Windows 10 or 11 (x64) without companion DLL files.

## Quick start

1. Download `MalingWarna.exe` and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/Aydrz/malingwarna/releases/latest).
2. Verify the SHA-256 hash in PowerShell against `SHA256SUMS.txt`:
   ```powershell
   Get-FileHash .\MalingWarna.exe -Algorithm SHA256
   ```
3. Run `MalingWarna.exe` on Windows 10 or Windows 11 (x64 with Microsoft Edge WebView2 Runtime installed).

## Building from source

### Prerequisites

- Rust toolchain for `x86_64-pc-windows-gnu` (`rustc`, `cargo`)
- MinGW-w64 (`gcc`, `ar`, `windres`) on `PATH`
- Node.js 22+ and `npm`

### Space-free `CARGO_TARGET_DIR`

MinGW `windres` can fail when the workspace path contains spaces (such as `C:\Projects\My App\`). Point `CARGO_TARGET_DIR` to a space-free folder before running Cargo in PowerShell:

```powershell
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
```

### Build and test commands (Windows PowerShell 5.1)

```powershell
# 1. Install frontend packages and build static assets into dist/
npm.cmd install
npm.cmd run build

# 2. Run Rust core and frontend test suites
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo test -p malingwarna-core
npm.cmd test

# 3. Compile the standalone release binary
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo build --release -p malingwarna --bin MalingWarna

# 4. Copy the portable executable to the workspace root
Copy-Item "C:\temp\malingwarna-target\release\MalingWarna.exe" ".\MalingWarna.exe" -Force
```

For local UI development with Vite hot reload, run Vite in one terminal:

```powershell
npm.cmd run dev
```

Then start the Tauri shell in a second terminal:

```powershell
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo run -p malingwarna --bin MalingWarna --no-default-features
```

## Repository layout

```text
malingwarna/
├── Cargo.toml                         # Cargo workspace (opt-level="s", lto=true, strip=true)
├── crates/malingwarna-core/           # Pure Rust color engine, RAW preview extractor, XMP/CUBE/PNG I/O
├── src-tauri/                         # Tauri v2 desktop shell, IPC commands, WebView2Loader static shim
├── src/                               # React 19 + TypeScript + Tailwind CSS v4 workstation UI
├── public/                            # Offline bundled fonts and static assets
├── brand/                             # Bilah Vermilion logo kit, guidelines PDF, and design tokens
├── docs/screenshots/                  # Dark and light interface screenshots
├── tests/                             # Vitest frontend test suite
├── LICENSE                            # MIT License
└── SHA256SUMS.txt                     # SHA-256 checksum for standalone MalingWarna.exe
```

## Brand assets

The Bilah Vermilion logos (SVG, PNG, web favicons, Windows app icons), design tokens, and usage rules live in [`brand/`](brand/):

- Short reference (Indonesian): [Brand Guidelines (Markdown)](brand/BRAND-GUIDELINES.md)
- Full 13-page manual (Indonesian): [MalingWarna Brand Guidelines (PDF)](brand/guidelines/malingwarna-guidelines.pdf)

## Accuracy note

Extracting a look from a single finished photo without its ungraded original gives you a starting point (roughly 75% to 85% mood and palette match). Adjust Amount (`0%` to `200%`), Exposure, and White Balance inside MalingWarna or Lightroom to fit each shoot's lighting.

## License

Licensed under the [MIT License](LICENSE).
