# Security Policy

## Supported versions

Security fixes are provided for the latest minor/patch release of MalingWarna Desktop:

| Version | Supported |
| :--- | :--- |
| `1.0.1` | Yes |
| `1.0.0` | Upgrade to `1.0.1` |

## Offline-by-design architecture

MalingWarna Desktop runs 100% locally on Windows:

- Zero external network requests, zero analytics, zero crash telemetry, and zero cloud uploads.
- All UI fonts (`Poppins` and `JetBrains Mono`) and assets are bundled offline inside the binary.
- All photo decoding, RAW preview extraction, histogram computation, and `.xmp` / `.cube` / `.png` exports execute locally in Rust.

### Content Security Policy

The WebView2 shell enforces the following CSP in `src-tauri/tauri.conf.json`:

```text
default-src 'self'; connect-src 'self' ipc: http://ipc.localhost https://ipc.localhost; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; script-src 'self' 'unsafe-inline'
```

Only the bundled local frontend origin and Tauri v2's local IPC transport (`ipc:`, `http://ipc.localhost`, `https://ipc.localhost`) are permitted for `connect-src`. External hosts are blocked by WebView2.

### Local file access

- Reading and writing files occurs only on paths explicitly chosen by the user through native Windows dialogs, drag-and-drop, clipboard paste, or one-click Lightroom Classic installation (`%APPDATA%\Adobe\CameraRaw\Settings\`).
- Persistent app settings and history are written atomically to `%APPDATA%\MalingWarna\`.
- The embedded `WebView2Loader.dll` is extracted on first launch to `%LOCALAPPDATA%\MalingWarna\runtime\`.

## Verifying release downloads

Every GitHub Release includes `SHA256SUMS.txt`. Verify your downloaded executable or portable archive in PowerShell before launching it:

```powershell
Get-FileHash .\MalingWarna.exe -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

Confirm the computed lowercase hex digest matches the corresponding entry in `SHA256SUMS.txt`.

## Reporting a vulnerability

If you discover a security vulnerability (such as unsafe path handling, parser memory/panic bugs on crafted image/RAW files, or CSP/IPC bypasses):

1. Prefer reporting privately through GitHub Security Advisories at `https://github.com/Aydrz/malingwarna/security/advisories/new`.
2. If private advisories are unavailable for your account, open an issue describing the impact without publishing an exploit payload and request a private channel.

Include the MalingWarna version, Windows version, reproduction steps, and any minimal sample input needed to reproduce the issue.
