# Architecture

MalingWarna Desktop is structured as a three-package offline desktop application: a pure Rust color-processing library, a Tauri v2 Windows shell, and a React 19 frontend rendered inside Microsoft Edge WebView2.

## Workspace packages

| Package | Path | Language & Runtime | Responsibility |
| :--- | :--- | :--- | :--- |
| `malingwarna-core` | `crates/malingwarna-core/` | Rust (library crate) | Image decoding (`JPG`, `PNG`, `WEBP`, `TIFF`), camera RAW embedded JPEG extraction, 3-tier proxy resizing (`rayon`), color statistics, Mode 1 / Mode 2 recipe inference, pixel grading kernel, `MWF1` packet packing, `.xmp` / `.cube` / `.png` writers, and atomic local storage |
| `malingwarna` (`malingwarna_lib` + `MalingWarna`) | `src-tauri/` | Rust + C shim (Tauri v2) | Window lifecycle, shared `AppState` image cache, single-flight render ticket cancellation, 26 IPC commands, native Windows file dialogs (`rfd`), Explorer folder reveal, and embedded `WebView2Loader.dll` runtime extraction |
| `malingwarna-desktop` | Root (`package.json`, `src/`) | TypeScript + React 19 + Tailwind CSS v4 | 3-zone grading workstation UI, `<canvas>` `MWF1` renderer, single-flight render coalescer, offline bundled fonts (`Poppins`, `JetBrains Mono`), and browser-only preview fallback for UI tests |

## Proxy pipeline and live rendering

Loading a high-resolution photo or camera RAW file generates four cached working buffers in parallel inside `crates/malingwarna-core/src/image_io.rs`:

| Buffer | Constant | Max edge | Purpose |
| :--- | :--- | :---: | :--- |
| Sidebar thumbnail | `DEFAULT_THUMB_MAX_DIM` | `320 px` | Encoded once as JPEG (quality `82`) for the left source dock |
| Color analysis buffer | `DEFAULT_ANALYSIS_MAX_DIM` | `384 px` | Feeds `analyze_pixels` to infer tonal, HSL, 3-way, and calibration deltas |
| Fast interactive proxy | `DEFAULT_FAST_PROXY_MAX_DIM` | `720 px` | Graded while the user drags sliders, curve points, or color wheels (`quality = "fast"`) |
| Sharp settle preview | `DEFAULT_PREVIEW_MAX_DIM` | `1080 px` | Graded `120 ms` (`SHARP_REFINE_DELAY_MS`) after interaction stops (`quality = "sharp"`), and encoded once as JPEG (quality `90`) for the ungraded `BEFORE` and `REFERENCE` views |

### Single-flight coalescing scheduler

In `src/App.tsx`, `pumpRenderQueue` guarantees that at most one `render_preview` IPC request runs at any time. While a render is in flight, newer slider drags overwrite a single `pendingRenderRef` slot rather than queuing up. If a render takes longer than `180 ms` (`SLOW_INDICATOR_DELAY_MS`), the canvas HUD shows a quiet `Merender...` status text.

On the Rust side (`src-tauri/src/commands.rs`), each `render_preview` call increments an atomic `render_ticket`. If a newer ticket arrives before or during `spawn_blocking` execution, the superseded worker returns an empty `0`-byte `Response`, which `parseMwf1Packet` treats as `null` without overwriting newer pixels.

## `MWF1` binary wire format

To avoid base64 overhead and JPEG re-encoding on every slider frame, `render_preview` returns a raw binary `tauri::ipc::Response` packed by `pack_preview_frame_rgba` and unpacked zero-copy by `parseMwf1Packet` (`src/lib/ipc.ts`). All multi-byte integers are unsigned 32-bit little-endian (`u32` LE). Header size is fixed at `MWF1_HEADER_BYTES = 4112` bytes.

| Byte range | Length | Field | Encoding |
| :--- | :---: | :--- | :--- |
| `0..4` | `4 B` | Magic header | ASCII `"MWF1"` (`0x4D 0x57 0x46 0x31`) |
| `4..8` | `4 B` | `width` | `u32` LE (frame width in pixels) |
| `8..12` | `4 B` | `height` | `u32` LE (frame height in pixels) |
| `12..16` | `4 B` | `totalPixels` | `u32` LE (`width * height`) |
| `16..1040` | `1024 B` | Red histogram | `256 x u32` LE bin counts |
| `1040..2064` | `1024 B` | Green histogram | `256 x u32` LE bin counts |
| `2064..3088` | `1024 B` | Blue histogram | `256 x u32` LE bin counts |
| `3088..4112` | `1024 B` | Luma histogram | `256 x u32` LE bin counts |
| `4112..end` | `width * height * 4 B` | Pixel payload | Raw `RGBA8` bytes (`Uint8ClampedArray` drawn directly via `ImageData` on `<canvas>`) |

An empty `0`-byte response is valid and indicates a superseded render ticket.

## Tauri v2 IPC command reference

All 26 commands registered in `src-tauri/src/lib.rs`:

### Dialogs and Windows Explorer (5)

| Command | Input | Output | Purpose |
| :--- | :--- | :--- | :--- |
| `pick_image_file` | `title?: string` | `string \| null` | Native file picker filtered for standard and camera RAW extensions |
| `pick_recipe_file` | `title?: string` | `string \| null` | Native file picker for `.json` recipe files |
| `pick_save_path` | `defaultName?`, `extension?`, `title?`, `initialDir?` | `string \| null` | Native save dialog for `.xmp`, `.cube`, `.png`, or `.json` |
| `pick_folder` | `title?`, `initialDir?` | `string \| null` | Native folder picker for bundle exports |
| `open_folder_in_explorer` | `path: string` | `()` | Opens the folder or selects the file in `explorer.exe` (`CREATE_NO_WINDOW`) |

### Image loading and recipe analysis (8)

| Command | Input | Output | Purpose |
| :--- | :--- | :--- | :--- |
| `load_reference_image` | `path: string`, `options?: AnalyzeOptions` | `ImageLoadResponse` | Decodes reference photo from disk, caches proxies, and computes recipe + histogram |
| `load_reference_bytes` | `bytes: Vec<u8>`, `mime`, `fileName?`, `options?` | `ImageLoadResponse` | JSON byte-array reference loader |
| `load_reference_raw_bytes` | Raw `Request` body + `x-mw-mime`, `x-mw-filename`, `x-mw-options` headers | `ImageLoadResponse` | Binary upload for clipboard paste and drag-drop reference files (with JSON array fallback) |
| `load_target_image` | `path: string`, `options?: AnalyzeOptions` | `ImageLoadResponse` | Decodes target photo from disk and switches to Mode 2 matched analysis |
| `load_target_bytes` | `bytes: Vec<u8>`, `mime`, `fileName?`, `options?` | `ImageLoadResponse` | JSON byte-array target loader |
| `load_target_raw_bytes` | Raw `Request` body + `x-mw-mime`, `x-mw-filename`, `x-mw-options` headers | `ImageLoadResponse` | Binary upload for drag-drop target files (with JSON array fallback) |
| `clear_target_image` | `options?: AnalyzeOptions` | `PresetRecipe` | Clears target image and recomputes Mode 1 base recipe |
| `reanalyze_recipe` | `options: AnalyzeOptions` | `PresetRecipe` | Re-runs color analysis with updated guard toggles (`skinGuard`, `rawSafeWb`, `lockExposure`) |

### Live preview and histogram (7)

| Command | Input | Output | Purpose |
| :--- | :--- | :--- | :--- |
| `render_preview` | `recipe: PresetRecipe`, `quality?: "fast" \| "sharp"` | Binary `Response` (`MWF1`) | Grades active proxy and returns `MWF1` RGBA + histogram packet |
| `get_original_preview` | none | Binary `Response` (JPEG) | Returns cached `1080 px` ungraded JPEG of active source (`target` if loaded, else `reference`) |
| `get_reference_preview` | none | Binary `Response` (JPEG) | Returns cached `1080 px` JPEG of reference photo (for 3-panel view) |
| `get_target_preview` | none | Binary `Response` (JPEG) | Returns cached `1080 px` JPEG of target photo |
| `get_reference_thumb` | none | Binary `Response` (JPEG) | Returns cached `320 px` JPEG thumbnail for reference slot |
| `get_target_thumb` | none | Binary `Response` (JPEG) | Returns cached `320 px` JPEG thumbnail for target slot |
| `get_preview_histogram` | `recipe: PresetRecipe` | `HistogramData` | Returns cached or recomputed 256-bin histogram for the active image |

### Export and Lightroom install (2)

| Command | Input | Output | Purpose |
| :--- | :--- | :--- | :--- |
| `export_preset` | `recipe: PresetRecipe`, `req: ExportRequest` | `ExportResult` | Writes `.xmp`, `.cube`, and/or comparison `.png`, remembers `lastExportDir`, and logs history |
| `install_to_lightroom` | `recipe: PresetRecipe` | `InstallResult` | Writes `.xmp` atomically into `%APPDATA%\Adobe\CameraRaw\Settings\<Group>\` and logs history |

### Recipes, history, and settings (4)

| Command | Input | Output | Purpose |
| :--- | :--- | :--- | :--- |
| `save_recipe_json` | `path: string`, `recipe: PresetRecipe` | `string` | Saves a portable `.json` recipe atomically to the chosen path |
| `load_recipe_json` | `path: string` | `PresetRecipe` | Loads and validates a saved `.json` recipe (migrating legacy schema fields if present) |
| `get_history` | none | `AppStateSummary` | Returns persisted settings, recent history (up to 20 items), and Lightroom folder detection |
| `save_settings` | `settings: AppSettings` | `AppStateSummary` | Persists theme, default group, default LUT size, and default guard flags |

## Offline security, CSP, and static WebView2 shim

### Content Security Policy

`src-tauri/tauri.conf.json` enforces a strict offline CSP:

```text
default-src 'self'; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; script-src 'self' 'unsafe-inline'
```

On Windows WebView2, Tauri v2 transports binary `Response` and `Request` payloads through the custom `http://ipc.localhost` origin. Allowing `ipc:`, `http://ipc.localhost`, and `https://ipc.localhost` in `connect-src` enables zero-copy `ArrayBuffer` transfers while keeping all external internet hosts blocked.

### Zero-DLL `WebView2Loader.dll` shim

When building for `x86_64-pc-windows-gnu`, `src-tauri/build.rs` locates Microsoft's `WebView2Loader.dll` from the Cargo build tree, hashes it with 32-bit FNV-1a, embeds its bytes into a generated C header, and compiles `src-tauri/native/webview2_loader_shim.c` statically into `MalingWarna.exe`.

On first launch, `init_webview2_loader` extracts the DLL atomically via a temporary `.tmp` file to:

```text
%LOCALAPPDATA%\MalingWarna\runtime\WebView2Loader_<hash>.dll
```

If `%LOCALAPPDATA%` is unavailable, it falls back to `%TEMP%\MalingWarna\runtime\`. Subsequent launches verify the file size and load the cached DLL directly.

### Local storage layout

All persistent user data lives inside `%APPDATA%\MalingWarna\` (`crates/malingwarna-core/src/storage.rs`) and is written atomically via sibling `*.malingwarna.tmp` files followed by `sync_all` and `rename`:

- `%APPDATA%\MalingWarna\settings.json`: theme preference, default preset group, default 3D LUT size, default guard toggles, and last export directory.
- `%APPDATA%\MalingWarna\history.json`: up to 20 most recent exported or installed presets (`MAX_HISTORY_ITEMS = 20`).
- `%APPDATA%\Adobe\CameraRaw\Settings\<Group>\<PresetName>.xmp`: destination for one-click Lightroom Classic installation.
