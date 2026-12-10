# Release and Packaging Guide

This guide describes how to bump package versions, compile the standalone zero-DLL `MalingWarna.exe`, package the portable ZIP archive, verify checksums, and publish a GitHub Release.

## 1. Sync versions across all manifests

Keep all four workspace manifests at the exact same SemVer string (`X.Y.Z`):

1. `Cargo.toml`: `[workspace.package] version = "X.Y.Z"` (inherited by `crates/malingwarna-core/Cargo.toml`)
2. `src-tauri/Cargo.toml`: `[package] version = "X.Y.Z"`
3. `src-tauri/tauri.conf.json`: `"version": "X.Y.Z"`
4. `package.json`: `"version": "X.Y.Z"`

Update `CHANGELOG.md` with the release date, summary of changes, and compare link at the bottom of the file.

## 2. Build frontend assets and run tests

Run all checks in Windows PowerShell 5.1 using a space-free `CARGO_TARGET_DIR`:

```powershell
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"

# Frontend typecheck, unit tests, and production bundle (dist/)
npm.cmd run typecheck
npm.cmd test
npm.cmd run build

# Rust workspace tests (malingwarna-core + MalingWarna binary tests)
cargo test --workspace
```

All commands must exit with code `0` and zero warnings.

## 3. Compile the standalone zero-DLL executable

Force a clean release build of the desktop crate so embedded `dist/` assets and Windows version resources reflect the bumped version:

```powershell
$env:CARGO_TARGET_DIR = "C:\temp\malingwarna-target"
cargo clean -p malingwarna --release
cargo build --release -p malingwarna --bin MalingWarna
Copy-Item "C:\temp\malingwarna-target\release\MalingWarna.exe" ".\MalingWarna.exe" -Force
```

Verify both the embedded Windows version metadata and the PE import table:

```powershell
# Confirm FileVersion and ProductVersion match X.Y.Z.0
(Get-Item .\MalingWarna.exe).VersionInfo | Format-List FileVersion, ProductVersion, ProductName

# Confirm only native Windows/UCRT DLLs are imported (no WebView2Loader.dll, libgcc, or libwinpthread)
objdump -p .\MalingWarna.exe | Select-String "DLL Name:"
```

## 4. Create the portable ZIP and `SHA256SUMS.txt`

Bundle `MalingWarna.exe` with the user-facing docs into a clean portable archive (ignored by `.gitignore` via `*.zip`):

```powershell
$Version = "1.0.1"
$ZipName = "MalingWarna-v$Version-windows-x64-portable.zip"
$Stage = Join-Path $env:TEMP "malingwarna-release-stage"

if (Test-Path $Stage) { Remove-Item $Stage -Recurse -Force }
New-Item -ItemType Directory -Path $Stage | Out-Null
Copy-Item ".\MalingWarna.exe", ".\README.md", ".\CHANGELOG.md", ".\LICENSE" -Destination $Stage -Force

if (Test-Path ".\$ZipName") { Remove-Item ".\$ZipName" -Force }
Compress-Archive -Path "$Stage\*" -DestinationPath ".\$ZipName" -CompressionLevel Optimal
Remove-Item $Stage -Recurse -Force
```

Generate `SHA256SUMS.txt` (UTF-8 without BOM, lowercase hex, two spaces between hash and filename):

```powershell
$exeHash = (Get-FileHash ".\MalingWarna.exe" -Algorithm SHA256).Hash.ToLowerInvariant()
$zipHash = (Get-FileHash ".\$ZipName" -Algorithm SHA256).Hash.ToLowerInvariant()
$lines = @(
    "$exeHash  MalingWarna.exe",
    "$zipHash  $ZipName"
)
[System.IO.File]::WriteAllText(
    (Join-Path (Get-Location) "SHA256SUMS.txt"),
    ($lines -join "`n") + "`n",
    [System.Text.UTF8Encoding]::new($false)
)
```

## 5. Pre-release verification checklist

Before tagging or publishing:

- `cargo test --workspace` exits `0`.
- `npm.cmd run typecheck`, `npm.cmd test`, and `npm.cmd run build` exit `0`.
- `objdump -p .\MalingWarna.exe` lists zero external DLL imports.
- Isolated single-file launch smoke test: copy `MalingWarna.exe` alone into an empty temporary folder, launch it, verify WebView2 opens with zero CSP or console errors, load a photo, drag a slider to verify live canvas and histogram updates, and close cleanly.
- Zero tracked build artifacts (`*.exe`, `*.zip`, `dist/`, `target/`, `node_modules/`) and zero local workstation paths in tracked documentation or source files.

## 6. Tag and publish on GitHub Releases

After pushing the release commit to `main`, publish the GitHub Release with `gh`:

```powershell
$Version = "1.0.1"
$ZipName = "MalingWarna-v$Version-windows-x64-portable.zip"

gh release create "v$Version" `
  ".\MalingWarna.exe" `
  ".\$ZipName" `
  ".\SHA256SUMS.txt" `
  --title "MalingWarna Desktop v$Version" `
  --notes-file ".\release-notes.md" `
  --latest
```

Verify the published release assets and checksums match `SHA256SUMS.txt` on GitHub.
