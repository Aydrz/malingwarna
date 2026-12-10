# Contributing to MalingWarna

Thank you for contributing to MalingWarna Desktop. The repository contains a pure Rust color-grading library (`crates/malingwarna-core`), a Tauri v2 desktop shell (`src-tauri`), and a React 19 + TypeScript frontend (`src`).

## Prerequisites

- Windows 10 or Windows 11 (x64) with Microsoft Edge WebView2 Runtime
- Rust toolchain with the `x86_64-pc-windows-gnu` target (`rustc`, `cargo`)
- MinGW-w64 (`gcc`, `ar`, `windres`, `objdump`) available on `PATH`
- Node.js 22+ and `npm`

## Space-free `CARGO_TARGET_DIR`

MinGW `windres` can fail when the Cargo target directory path contains spaces. Before running any Cargo command in Windows PowerShell 5.1, set `CARGO_TARGET_DIR` to a short, space-free folder:

```powershell
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
```

## Local development workflow

1. Install frontend packages once:
   ```powershell
   npm.cmd install
   ```
2. Start the Vite dev server in your first terminal:
   ```powershell
   npm.cmd run dev
   ```
3. Launch the Tauri desktop shell in a second terminal (`--no-default-features` connects to `http://localhost:5173` instead of embedding `dist/`):
   ```powershell
   $env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
   cargo run -p malingwarna --bin MalingWarna --no-default-features
   ```

To test UI changes in a standalone browser without compiling Rust, open `http://localhost:5173` after running `npm.cmd run dev` (a browser preview fallback in `src/lib/browserDemo.ts` activates automatically when `window.__TAURI_INTERNALS__` is absent).

## Running all checks

Run both the frontend and Rust suites before opening a pull request:

```powershell
npm.cmd run typecheck
npm.cmd test
npm.cmd run build

$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo test --workspace
```

If you change `src-tauri/tauri.conf.json`, IPC commands, or `src-tauri/native/webview2_loader_shim.c`, also verify a full release build (`cargo build --release -p malingwarna --bin MalingWarna`) and inspect `objdump -p` to confirm zero external DLL imports.

## Pull request guidelines

- Keep pull requests focused on one fix or feature.
- Preserve offline-only behavior: do not add external CDN font/script links, telemetry, or network calls.
- Add unit or regression tests for bug fixes (in `crates/malingwarna-core/tests/` for engine math/I/O, `src-tauri/src/` for IPC helpers, or `tests/` for frontend logic).
- Keep UI labels in concise everyday Indonesian (`<= 3` words on buttons and tabs) and verify both Dark and Light themes meet WCAG AA contrast (`>= 4.5:1` for text, `>= 3.0:1` for interactive controls).
- Write UTF-8 without BOM and avoid committing build outputs (`MalingWarna.exe`, `*.zip`, `dist/`, `target/`, `node_modules/`).
