<div align="center">

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/svg/malingwarna-lockup-horizontal-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="brand/svg/malingwarna-lockup-horizontal-light.svg" />
    <img alt="MalingWarna" src="brand/svg/malingwarna-lockup-horizontal-light.svg" width="320" />
  </picture>
</p>

<h1>MalingWarna Desktop</h1>

<p>
  <strong>Offline Windows color grading app built with Rust and Tauri v2.</strong><br />
  Extract tone curves, 8-channel HSL, 3-way color grading, calibration, and grain from reference photos into Lightroom <code>.xmp</code> presets and 3D LUT <code>.cube</code> files.
</p>

<p>
  <a href="https://github.com/Aydrz/malingwarna/releases/latest"><img src="https://img.shields.io/badge/Release-v0.1.0-CC3219?style=flat-square&logo=github&logoColor=FFFFFF" alt="Release v0.1.0" /></a>
  <a href="https://github.com/Aydrz/malingwarna/actions/workflows/ci.yml"><img src="https://github.com/Aydrz/malingwarna/actions/workflows/ci.yml/badge.svg?style=flat-square" alt="MalingWarna CI" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows_10%2F11_x64-191817?style=flat-square" alt="Windows 10/11 x64" />
  <a href="docs/ARCHITECTURE.md"><img src="https://img.shields.io/badge/Rust-Tauri_v2_%2B_React_19-2D2A28?style=flat-square&logo=rust&logoColor=FFFFFF" alt="Rust Tauri v2 React 19" /></a>
  <img src="https://img.shields.io/badge/Binary-5.16_MB_(0_DLL)-191817?style=flat-square" alt="5.16 MB Single EXE" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-422818?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <a href="https://github.com/Aydrz/malingwarna/releases/latest"><img src="https://img.shields.io/badge/Download-MalingWarna.exe_v0.1.0-CC3219?style=for-the-badge&logo=github&logoColor=FFFFFF" alt="Download MalingWarna.exe v0.1.0" /></a>
  &nbsp;
  <a href="https://github.com/Aydrz/malingwarna/releases/download/v0.1.0/malingwarna-promo.mp4"><img src="https://img.shields.io/badge/Watch-Promo_Video_(23.6s)-191817?style=for-the-badge" alt="Watch MalingWarna Promo Video" /></a>
</p>

<p>
  <a href="#product-preview">Preview</a> &middot;
  <a href="#usage-walkthrough">Walkthrough</a> &middot;
  <a href="#download-and-quick-start">Download</a> &middot;
  <a href="#technical-overview">Architecture</a> &middot;
  <a href="#keyboard-shortcuts-and-interactions">Shortcuts</a> &middot;
  <a href="#building-from-source">Build</a> &middot;
  <a href="CHANGELOG.md">Changelog</a>
</p>

</div>

All image decoding, camera RAW preview extraction, color analysis, and file export run locally on Windows. The binary makes no external network calls and ships as one portable `MalingWarna.exe` executable.

## Product preview

Produced from real `MalingWarna.exe` v0.1.0 captures and Rust engine outputs on Windows WebView2:

<p align="center">
  <a href="https://github.com/Aydrz/malingwarna/releases/download/v0.1.0/malingwarna-promo.mp4">
    <img src="docs/media/malingwarna-preview.gif" alt="MalingWarna v0.1.0 launch preview with live Split Before/After grading, RGB histogram response, Archival Light Theme Tone Curve, 3-Panel Color Grading wheel, Export dialog, and exported comparison strip" width="100%" />
  </a>
</p>

<p align="center">
  <sub>23.6 s 1080p30 launch video with audio, built from real <code>MalingWarna.exe</code> v0.1.0 captures (<a href="https://github.com/Aydrz/malingwarna/releases/download/v0.1.0/malingwarna-promo.mp4">Direct HD MP4</a> | <a href="docs/media/malingwarna-promo.mp4">Repository MP4</a>).</sub>
</p>

## Usage walkthrough

### 1. Load a reference photo and optional target photo

Drop a reference image onto the main canvas, click **Choose Reference Photo**, or paste from the clipboard (`Ctrl+V`). In single-reference mode (Mode 1), MalingWarna derives a base preset directly from the reference image.

Drop a second ungraded photo into the **Target Photo** slot on the left to enter matched mode (Mode 2). MalingWarna calculates the relative color delta from `golden_cafe_ref.jpg` onto `street_portrait_raw.jpg`, then lets you inspect the result live with a draggable Before/After split divider. Turn off **RAW-Safe WB** in the left dock whenever you want to adjust **Temp** and **Tint** manually.

<p align="center">
  <img src="docs/screenshots/malingwarna-dark.png" alt="MalingWarna darkroom theme showing Mode 2 Split Before/After grading on a real street portrait with live RGB histogram and Basic Tone sliders" width="100%">
</p>

### 2. Fine-tune curves, HSL, and 3-way color grading

Adjust overall preset strength with **Amount** (`0%` to `200%`), refine **Tone Curve** (`Luma`, `R`, `G`, `B`) directly over the photo's histogram silhouette, or switch between **Dark** and **Light** themes from the top bar.

<p align="center">
  <img src="docs/screenshots/malingwarna-light.png" alt="MalingWarna archival light theme with Split Before/After preview and interactive Luma tone curve over the live histogram silhouette" width="100%">
</p>

Switch the bottom bar from **Split** to **3 Panel** to compare `Reference`, `Before`, and `After` side by side while dialing shadows, midtones, and highlights on the polar **Color Grading** wheel.

<p align="center">
  <img src="docs/screenshots/malingwarna-3panel.png" alt="MalingWarna 3-Panel contact sheet comparing Reference, Before, and After photos alongside the interactive 3-Way Color Grading polar wheel" width="100%">
</p>

### 3. Export presets, 3D LUTs, and comparison strips

Click **Export** in the top-right corner to save a Lightroom `.xmp` preset, a `.cube` 3D LUT (`17`, `33`, or `65`), a `.json` recipe, or install the `.xmp` directly into `%APPDATA%\Adobe\CameraRaw\Settings\<Group>\`.

<p align="center">
  <img src="docs/screenshots/malingwarna-export.png" alt="MalingWarna export dialog with options for Lightroom .xmp, 3D LUT .cube sizes 17/33/65, 3-panel PNG strip, JSON recipe, and direct Lightroom install" width="100%">
</p>

Clicking **Save Comparison PNG** writes a side-by-side comparison strip directly from the Rust engine:

<p align="center">
  <img src="docs/screenshots/malingwarna-comparison-strip.png" alt="Actual comparison strip PNG exported by MalingWarna showing REFERENCE, BEFORE, and AFTER photos side by side" width="100%">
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

Double-click `MalingWarna.exe` on Windows 10 or Windows 11 (x64 with Microsoft Edge WebView2 Runtime, preinstalled on Windows 11).

## Technical overview

### Input formats and camera RAW previews

Standard `JPG`, `PNG`, `WEBP`, and `TIFF` files decode directly. For camera RAW containers (`.ARW`, `.CR2`, `.CR3`, `.NEF`, `.DNG`, `.RAF`, `.ORF`, `.RW2`, `.PEF`, and `.SRW`), the pure Rust parser reads the embedded JPEG preview so large files open quickly.

### Automatic preview proxies and zero-encode live canvas

When you open a photo, the Rust engine builds three working proxies in parallel using `rayon`:

- 320 px JPEG thumbnails for the source sidebar
- 720 px fast interactive proxy while dragging sliders, curves, or color wheels
- 1080 px sharp preview that settles automatically 120 ms after you release a control

Live grading frames stream from Rust to an HTML `<canvas>` as a zero-encode `MWF1` binary packet carrying both raw RGBA8 pixels and the 256-bin RGB/luminance histogram in one IPC call (14 to 18 ms at 720p and 22 to 30 ms at 1080p in WebView2). A single-flight coalescing scheduler prevents queued renders from piling up during rapid drags.

### Protection guards

Two safety guards start enabled by default in the left source dock:

- Skin-Tone Guard clamps Orange Hue to `-12..+12` and Orange Saturation to `-20..+18` so portraits stay natural.
- RAW-Safe WB locks **Temp** and **Tint** to `As Shot` (`0`) so presets work across mixed lighting without forcing a fixed white balance shift on RAW files. Toggle it off whenever you want manual white balance edits.

### Exports and standalone packaging

- Lightroom preset (`.xmp`): Adobe Camera Raw XML (`ProcessVersion="15.4"`, `Version="17.4"`, `SupportsAmount="True"`, uppercase 32-hex `crs:UUID`).
- 3D LUT (`.cube`): Adobe/Iridas format at size `17`, `33` (`35,937` RGB rows), or `65` in standard `B -> G -> R` order.
- Comparison strip (`.png`): side-by-side `REFERENCE | BEFORE | AFTER` (or `BEFORE | AFTER` in Mode 1).
- Local storage: save or reload `.json` recipes anywhere; your last 20 presets and app settings live in `%APPDATA%\MalingWarna\`.
- Standalone executable: a small C loader shim embeds Microsoft's `WebView2Loader.dll` inside `MalingWarna.exe` and extracts it on first launch to `%LOCALAPPDATA%\MalingWarna\runtime\`, so no companion DLL files are required.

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
- Brand assets in [`brand/`](brand/): [Brand Guidelines (Markdown)](brand/BRAND-GUIDELINES.md) and [MalingWarna Brand Guidelines (PDF, Indonesian)](brand/guidelines/malingwarna-guidelines.pdf).

## Accuracy note

Extracting a look from a single finished photo without its ungraded original gives you a starting point (roughly 75% to 85% mood and palette match). Adjust Amount (`0%` to `200%`), Exposure, and White Balance inside MalingWarna or Lightroom to fit each shoot's lighting.

## License

Licensed under the [MIT License](LICENSE).
