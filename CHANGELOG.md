# Changelog

All notable changes to MalingWarna Desktop are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.1] - 2026-12-11

### Fixed

- Added `connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost` to `src-tauri/tauri.conf.json`, unblocking Tauri v2 binary `Response` and `Request` fetches over `http://ipc.localhost` in Windows WebView2 and restoring zero-copy `ArrayBuffer` live preview rendering (14 to 15 ms at 720p, 22 to 28 ms at 1080p).
- Hardened `parseMwf1Packet` in `src/lib/ipc.ts` to accept `ArrayBuffer`, `Uint8Array` / `ArrayBufferView`, and plain `number[]` payloads safely.
- Surfaced preview render errors in the workstation UI instead of silently discarding failed renders.
- Added defensive `InvokeBody::Json` byte-array fallback parsing in `extract_bytes_from_body` (`src-tauri/src/commands.rs`) for binary image uploads.

### Added

- Rust unit tests covering `extract_bytes_from_body` (`Raw` and JSON array fallback) and Vitest regression tests covering `MWF1` parsing and live preview error surfacing.
- Live Windows WebView2 CDP verification against the standalone `MalingWarna.exe` binary (confirming zero CSP violations, binary `ArrayBuffer` transport, and real-time canvas pixel plus histogram updates).
- Complete repository documentation suite (`docs/ARCHITECTURE.md`, `docs/RELEASE.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, and `.github/ISSUE_TEMPLATE/`).
- GitHub Actions CI workflow (`.github/workflows/ci.yml`) and portable ZIP release packaging (`MalingWarna-v1.0.1-windows-x64-portable.zip`) alongside `MalingWarna.exe` and `SHA256SUMS.txt`.

## [1.0.0] - 2026-12-11

### Added

- Initial public release of MalingWarna Desktop for Windows 10/11 (x64).
- Offline Rust color grading engine (`malingwarna-core`) supporting Mode 1 (single reference) and Mode 2 (reference matched to target) analysis, pure Rust camera RAW embedded JPEG preview extraction (`.ARW`, `.CR2`, `.CR3`, `.NEF`, `.DNG`, `.RAF`, `.ORF`, `.RW2`, `.PEF`, `.SRW`), 3-tier parallel proxy generation (`320 px` / `720 px` / `1080 px`), and `MWF1` binary preview streaming.
- Full grading workstation UI in React 19 and Tailwind CSS v4 with the Bilah Vermilion neutral darkroom and archival light themes, Split and 3-Panel contact-sheet previews, live RGB/Luma histogram, Fritsch-Carlson tone curves with histogram silhouette, single-row 8-channel HSL swatch strip, interactive SVG polar 3-Way Color Grading wheel, Camera Calibration, Film Grain, Vignette, Skin-Tone Guard, and RAW-Safe WB.
- Export to Adobe Lightroom Classic `.xmp` presets, Adobe/Iridas 3D LUT `.cube` files (`17`, `33`, `65`), comparison `.png` strips, `.json` recipe files, and one-click install into `%APPDATA%\Adobe\CameraRaw\Settings\`.
- Standalone single-file `MalingWarna.exe` packaging with an embedded `WebView2Loader.dll` static C loader shim and zero external DLL dependencies.

[1.0.1]: https://github.com/Aydrz/malingwarna/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/Aydrz/malingwarna/releases/tag/v1.0.0
