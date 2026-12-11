<p align="left">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/svg/malingwarna-lockup-horizontal-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="brand/svg/malingwarna-lockup-horizontal-light.svg">
    <img alt="MalingWarna" src="brand/svg/malingwarna-lockup-horizontal-light.svg" width="320">
  </picture>
</p>

# MalingWarna Desktop

[![Release v0.1.0](https://img.shields.io/badge/release-v0.1.0-cc3219)](https://github.com/Aydrz/malingwarna/releases/latest)
[![Platform Windows 10/11 x64](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-191817)](#download-and-quick-start)
[![License MIT](https://img.shields.io/badge/license-MIT-422818)](LICENSE)
[![Stack Rust + Tauri v2 + React 19](https://img.shields.io/badge/stack-Rust%20%2B%20Tauri%20v2%20%2B%20React%2019-2d2a28)](docs/ARCHITECTURE.md)

MalingWarna is an offline Windows color grading application built with Rust and Tauri v2. Load a reference photo and it extracts tone curves, 8-channel HSL, 3-way color grading, camera calibration, and film grain into Adobe Lightroom presets (`.xmp`) and 3D LUTs (`.cube`).

All image decoding, RAW preview extraction, color analysis, and file export run locally on Windows. The binary makes no external network calls and ships as one portable `MalingWarna.exe` executable.

## Promo Video

<p align="center">
  <a href="https://github.com/Aydrz/malingwarna/releases/download/v0.1.0/malingwarna-promo.mp4">
    <img src="docs/media/malingwarna-preview.gif" alt="MalingWarna 25-Second Promo Video Preview" width="100%" />
  </a>
</p>

<p align="center">
  <sub>Auto-playing animated preview. Click the preview to watch or download the full 1080p HD MP4 with audio (<a href="https://github.com/Aydrz/malingwarna/releases/download/v0.1.0/malingwarna-promo.mp4">Direct HD MP4</a> | <a href="docs/media/malingwarna-promo.mp4">Repository MP4</a>).</sub>
</p>

## Interface preview

<p align="center">
  <img src="docs/screenshots/malingwarna-dark.png" alt="MalingWarna neutral darkroom interface with split Before/After view and live histogram" width="100%">
</p>

<p align="center">
  <img src="docs/screenshots/malingwarna-light.png" alt="MalingWarna archival light interface with interactive tone curve editor and histogram silhouette" width="100%">
</p>

## Download and quick start

Download the latest release (`v0.1.0`) from [GitHub Releases](https://github.com/Aydrz/malingwarna/releases/latest). Two Windows x64 packages are published alongside `SHA256SUMS.txt`:

- `MalingWarna.exe`: single standalone portable executable with zero external DLL files.
- `MalingWarna-v0.1.0-windows-x64-portable.zip`: portable archive bundling `MalingWarna.exe`, `README.md`, `CHANGELOG.md`, and `LICENSE`.

Verify your download against `SHA256SUMS.txt` in PowerShell before running it:

```powershell
Get-FileHash .\MalingWarna.exe, .\MalingWarna-v0.1.0-windows-x64-portable.zip -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

Double-click `MalingWarna.exe` on Windows 10 or Windows 11 (x64 with Microsoft Edge WebView2 Runtime installed, preinstalled on Windows 11).

## What it does

### Two grading modes

In single-reference mode (Mode 1), MalingWarna analyzes one reference photo to build a base preset and 3D LUT. Add a target photo to switch to matched mode (Mode 2), where the engine computes the color delta between the reference and target so you can compare results live with a draggable Before/After divider or a 3-panel contact sheet.

### Input formats and camera RAW previews

You can open files through the native dialog, drag them onto the window, or paste from the clipboard (`Ctrl+V`). Standard `JPG`, `PNG`, `WEBP`, and `TIFF` files decode directly. For camera RAW containers (`.ARW`, `.CR2`, `.CR3`, `.NEF`, `.DNG`, `.RAF`, `.ORF`, `.RW2`, `.PEF`, and `.SRW`), the pure Rust parser reads the embedded JPEG preview so large files open quickly.

### Automatic preview proxies and zero-encode live canvas

When you open a photo, the Rust engine builds three working proxies in parallel using `rayon`:

- 320 px JPEG thumbnails for the source sidebar
- 720 px fast interactive proxy while dragging sliders, curves, or color wheels
- 1080 px sharp preview that settles automatically 120 ms after you release a control

Live grading frames stream from Rust to an HTML `<canvas>` as a zero-encode `MWF1` binary packet carrying both raw RGBA8 pixels and the 256-bin RGB/luminance histogram in one IPC call (about 14 to 15 ms at 720p and 22 to 28 ms at 1080p in WebView2). A single-flight coalescing scheduler prevents queued renders from piling up during rapid edits.

### Grading controls, protection guards, and themes

The inspector provides Preset Amount (`0%` to `200%`), Basic Tone, Presence, Fritsch-Carlson monotone cubic Hermite tone curves (`Luma`, `R`, `G`, `B`) with a background histogram silhouette, a single-row 8-channel HSL swatch strip, an interactive polar 3-Way Color Grading wheel, Camera Calibration, Film Grain, and Vignette.

Two safety guards start enabled by default and can be toggled in the left source dock:

- **Skin-Tone Guard**: clamps Orange Hue to `-12..+12` and Orange Saturation to `-20..+18` so skin tones stay natural.
- **RAW-Safe WB**: locks `Suhu` (Temperature) and `Tint` sliders to `As Shot` (`0`) so presets work across mixed lighting without forcing a fixed white balance shift on RAW files. Turn **RAW-Safe WB** off in the left source dock whenever you want to adjust Temperature and Tint manually.

The Bilah Vermilion interface pairs a color-neutral darkroom theme (`#0D0C0C` / `#121110`) and an archival light theme (`#E6E4E1` / `#F4F3F1`) with a 4-band responsive layout.

### Exports and local storage

- Lightroom preset (`.xmp`): Adobe Camera Raw XML (`ProcessVersion="15.4"`, `Version="17.4"`, `SupportsAmount="True"`, uppercase 32-hex `crs:UUID`).
- 3D LUT (`.cube`): Adobe/Iridas format at size `17`, `33` (`35,937` RGB rows), or `65` in standard `B -> G -> R` order.
- Comparison strip (`.png`): side-by-side `REFERENCE | BEFORE | AFTER` (or `BEFORE | AFTER` in Mode 1).
- Direct Lightroom Classic install: writes the `.xmp` atomically into `%APPDATA%\Adobe\CameraRaw\Settings\<Group>\`.
- Local project state: save or reload `.json` recipes anywhere; your last 20 presets and app settings live in `%APPDATA%\MalingWarna\`.

### Standalone packaging

A small C loader shim embeds Microsoft's `WebView2Loader.dll` inside `MalingWarna.exe` and extracts it on first launch to `%LOCALAPPDATA%\MalingWarna\runtime\`. You can run `MalingWarna.exe` from any folder on Windows 10 or 11 (x64) without companion DLL files.

## Keyboard shortcuts and interactions

| Action | Shortcut or gesture |
| :--- | :--- |
| Peek original ungraded photo | Hold `Space` anywhere outside text inputs |
| Paste reference photo from clipboard | `Ctrl+V` |
| Reset any slider to its default value | Double-click the slider track or label |
| Type an exact slider value | Single-click the numeric readout (`Enter` to apply, `Esc` to cancel) |
| Load reference or target photo | Drag and drop onto the canvas (reference) or the lower-left target slot |
| Move split Before/After divider | Drag the handle, or focus it and press `ArrowLeft` / `ArrowRight` (`Shift` for 10% steps) |
| Edit tone curve points | Click to add, drag to move, double-click interior point to delete, Arrow keys to nudge |
| Reset 3-Way Color Grading wheel | Double-click the polar wheel pad, or press `Home` / `Delete` |
| Dismiss export dialog | Press `Esc` or click outside the dialog |

## Workspace packages

| Package | Location | Version | Role |
| :--- | :--- | :---: | :--- |
| `malingwarna-core` | `crates/malingwarna-core/` | `0.1.0` | Pure Rust image decoding, RAW preview parser, color analysis, grading kernel, `MWF1` packer, `.xmp`/`.cube`/`.png` writers, and atomic local storage |
| `malingwarna` | `src-tauri/` | `0.1.0` | Tauri v2 Windows desktop shell, 26 IPC commands, native file dialogs, and static `WebView2Loader.dll` C shim |
| `malingwarna-desktop` | Root (`package.json`, `src/`) | `0.1.0` | React 19 + TypeScript + Tailwind CSS v4 workstation UI, `<canvas>` renderer, and offline bundled fonts |

## Building from source

Install Rust (`x86_64-pc-windows-gnu`), MinGW-w64 (`gcc`, `ar`, `windres`), and Node.js 22+. Point `CARGO_TARGET_DIR` to a space-free folder if your workspace path contains spaces so MinGW `windres` succeeds:

```powershell
# 1. Install frontend dependencies, typecheck, test, and build dist/
npm.cmd install
npm.cmd run typecheck
npm.cmd test
npm.cmd run build

# 2. Run all Rust workspace tests (core + desktop binary tests)
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo test --workspace

# 3. Compile the standalone release binary
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo build --release -p malingwarna --bin MalingWarna
Copy-Item "C:\temp\malingwarna-target\release\MalingWarna.exe" ".\MalingWarna.exe" -Force
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the live-reload development workflow and [docs/RELEASE.md](docs/RELEASE.md) for release packaging.

## Documentation

- [Architecture & IPC Reference](docs/ARCHITECTURE.md): crate boundaries, 3-tier proxy pipeline, `MWF1` wire format, all 26 Tauri IPC commands, CSP, and storage layout.
- [Release & Packaging Guide](docs/RELEASE.md): version syncing, zero-DLL binary verification, portable ZIP creation, and GitHub Releases workflow.
- [Changelog](CHANGELOG.md): release history and version diff links.
- [Contributing Guide](CONTRIBUTING.md): local Windows toolchain setup, test commands, and pull request checklist.
- [Security Policy](SECURITY.md): offline design guarantees, CSP boundaries, checksum verification, and vulnerability reporting.
- Brand assets in [`brand/`](brand/): [Brand Guidelines (Markdown, Indonesian)](brand/BRAND-GUIDELINES.md) and [MalingWarna Brand Guidelines (PDF, Indonesian)](brand/guidelines/malingwarna-guidelines.pdf).

## Accuracy note

Extracting a look from a single finished photo without its ungraded original gives you a starting point (roughly 75% to 85% mood and palette match). Adjust Amount (`0%` to `200%`), Exposure, and White Balance inside MalingWarna or Lightroom to fit each shoot's lighting.

## License

Licensed under the [MIT License](LICENSE).
