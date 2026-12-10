import { invoke } from "@tauri-apps/api/core";
import {
  browserClearTarget,
  browserGetOriginalUrl,
  browserGetReferenceThumbUrl,
  browserGetReferenceUrl,
  browserGetTargetThumbUrl,
  browserLoadReferenceFile,
  browserLoadTargetFile,
  browserReanalyze,
  browserRenderPreviewFrame,
} from "./browserDemo";
import { createDefaultAppStateSummary } from "./defaults";
import type {
  AnalyzeOptions,
  AppSettings,
  AppStateSummary,
  ExportRequest,
  ExportResult,
  ImageLoadResponse,
  InstallResult,
  PresetRecipe,
  PreviewFrame,
  RenderQuality,
} from "./types";

export const MWF1_HEADER_BYTES = 4112;

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.__TAURI_INTERNALS__ !== "undefined"
  );
}

function bufferToObjectUrl(
  raw: ArrayBuffer | Uint8Array | number[],
  mimeType: string
): string {
  const bytes =
    raw instanceof ArrayBuffer
      ? new Uint8Array(raw)
      : raw instanceof Uint8Array
        ? new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength)
        : new Uint8Array(raw);
  const blob = new Blob([bytes as BlobPart], { type: mimeType });
  return URL.createObjectURL(blob);
}

// Parses MWF1 binary packet: 4B magic + 12B dims/count + 4096B RGBA/Luma histogram + raw RGBA
export function parseMwf1Packet(
  raw: ArrayBuffer | Uint8Array | ArrayBufferView | number[],
  quality: RenderQuality = "sharp"
): PreviewFrame | null {
  let buf: ArrayBuffer;
  let byteOffset: number;
  let byteLength: number;

  if (raw instanceof ArrayBuffer) {
    buf = raw;
    byteOffset = 0;
    byteLength = raw.byteLength;
  } else if (ArrayBuffer.isView(raw)) {
    if (raw.buffer instanceof ArrayBuffer) {
      buf = raw.buffer;
      byteOffset = raw.byteOffset;
      byteLength = raw.byteLength;
    } else {
      const copy = new Uint8Array(raw.byteLength);
      copy.set(new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength));
      buf = copy.buffer;
      byteOffset = 0;
      byteLength = copy.byteLength;
    }
  } else if (Array.isArray(raw)) {
    const copy = new Uint8Array(raw);
    buf = copy.buffer;
    byteOffset = 0;
    byteLength = copy.byteLength;
  } else {
    throw new Error("Format paket bingkai pratinjau MWF1 tidak dikenali.");
  }

  // Empty response signals a superseded render ticket on the backend
  if (byteLength === 0) {
    return null;
  }
  if (byteLength < MWF1_HEADER_BYTES) {
    throw new Error("Paket bingkai pratinjau MWF1 tidak lengkap.");
  }

  const view = new DataView(buf, byteOffset, byteLength);
  if (
    view.getUint8(0) !== 0x4d ||
    view.getUint8(1) !== 0x57 ||
    view.getUint8(2) !== 0x46 ||
    view.getUint8(3) !== 0x31
  ) {
    throw new Error("Header paket pratinjau MWF1 tidak valid.");
  }

  const width = view.getUint32(4, true);
  const height = view.getUint32(8, true);
  const totalPixels = view.getUint32(12, true);
  const pixelBytes = width * height * 4;

  if (width === 0 || height === 0 || byteLength < MWF1_HEADER_BYTES + pixelBytes) {
    throw new Error("Ukuran piksel pratinjau MWF1 tidak sesuai.");
  }

  const r = new Array<number>(256);
  const g = new Array<number>(256);
  const b = new Array<number>(256);
  const luma = new Array<number>(256);
  for (let i = 0; i < 256; i++) {
    const offset = i * 4;
    r[i] = view.getUint32(16 + offset, true);
    g[i] = view.getUint32(1040 + offset, true);
    b[i] = view.getUint32(2064 + offset, true);
    luma[i] = view.getUint32(3088 + offset, true);
  }

  const rgba = new Uint8ClampedArray(buf, byteOffset + MWF1_HEADER_BYTES, pixelBytes);
  return {
    width,
    height,
    rgba,
    histogram: { r, g, b, luma, totalPixels },
    quality,
  };
}

export function revokeIfBlobUrl(url: string | null): void {
  if (url && url.startsWith("blob:") && typeof URL.revokeObjectURL === "function") {
    URL.revokeObjectURL(url);
  }
}

export async function ipcPickImageFile(title?: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("pick_image_file", { title: title ?? null });
}

export async function ipcPickRecipeFile(title?: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("pick_recipe_file", { title: title ?? null });
}

export async function ipcPickSavePath(params: {
  defaultName?: string;
  extension?: string;
  title?: string;
  initialDir?: string | null;
}): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("pick_save_path", {
    defaultName: params.defaultName ?? null,
    extension: params.extension ?? null,
    title: params.title ?? null,
    initialDir: params.initialDir ?? null,
  });
}

export async function ipcPickFolder(
  title?: string,
  initialDir?: string | null
): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("pick_folder", {
    title: title ?? null,
    initialDir: initialDir ?? null,
  });
}

export async function ipcOpenFolder(path: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("open_folder_in_explorer", { path });
}

export async function ipcLoadReferencePath(
  path: string,
  options: AnalyzeOptions
): Promise<ImageLoadResponse> {
  return invoke<ImageLoadResponse>("load_reference_image", { path, options });
}

export async function ipcLoadReferenceBytes(
  file: File,
  options: AnalyzeOptions
): Promise<ImageLoadResponse> {
  if (!isTauriRuntime()) {
    return browserLoadReferenceFile(file, options);
  }
  const buf = await file.arrayBuffer();
  return invoke<ImageLoadResponse>(
    "load_reference_raw_bytes",
    new Uint8Array(buf),
    {
      headers: {
        "x-mw-mime": file.type || "image/png",
        "x-mw-filename": encodeURIComponent(file.name || "clipboard.png"),
        "x-mw-options": encodeURIComponent(JSON.stringify(options)),
      },
    }
  );
}

export async function ipcLoadTargetPath(
  path: string,
  options: AnalyzeOptions
): Promise<ImageLoadResponse> {
  return invoke<ImageLoadResponse>("load_target_image", { path, options });
}

export async function ipcLoadTargetBytes(
  file: File,
  options: AnalyzeOptions
): Promise<ImageLoadResponse> {
  if (!isTauriRuntime()) {
    return browserLoadTargetFile(file, options);
  }
  const buf = await file.arrayBuffer();
  return invoke<ImageLoadResponse>("load_target_raw_bytes", new Uint8Array(buf), {
    headers: {
      "x-mw-mime": file.type || "image/png",
      "x-mw-filename": encodeURIComponent(file.name || "target.png"),
      "x-mw-options": encodeURIComponent(JSON.stringify(options)),
    },
  });
}

export async function ipcClearTargetImage(
  options: AnalyzeOptions
): Promise<PresetRecipe> {
  if (!isTauriRuntime()) {
    return browserClearTarget(options);
  }
  return invoke<PresetRecipe>("clear_target_image", { options });
}

export async function ipcReanalyzeRecipe(
  options: AnalyzeOptions
): Promise<PresetRecipe> {
  if (!isTauriRuntime()) {
    return browserReanalyze(options);
  }
  return invoke<PresetRecipe>("reanalyze_recipe", { options });
}

export async function ipcGetOriginalPreviewUrl(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return browserGetOriginalUrl();
  }
  const bytes = await invoke<ArrayBuffer | Uint8Array | number[]>(
    "get_original_preview"
  );
  return bufferToObjectUrl(bytes, "image/jpeg");
}

export async function ipcGetReferencePreviewUrl(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return browserGetReferenceUrl();
  }
  const bytes = await invoke<ArrayBuffer | Uint8Array | number[]>(
    "get_reference_preview"
  );
  return bufferToObjectUrl(bytes, "image/jpeg");
}

export async function ipcGetReferenceThumbUrl(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return browserGetReferenceThumbUrl();
  }
  const bytes = await invoke<ArrayBuffer | Uint8Array | number[]>(
    "get_reference_thumb"
  );
  return bufferToObjectUrl(bytes, "image/jpeg");
}

export async function ipcGetTargetThumbUrl(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return browserGetTargetThumbUrl();
  }
  const bytes = await invoke<ArrayBuffer | Uint8Array | number[]>(
    "get_target_thumb"
  );
  return bufferToObjectUrl(bytes, "image/jpeg");
}

export async function ipcRenderPreviewFrame(
  recipe: PresetRecipe,
  quality: RenderQuality = "sharp"
): Promise<PreviewFrame | null> {
  if (!isTauriRuntime()) {
    return browserRenderPreviewFrame(recipe, quality);
  }
  const buf = await invoke<ArrayBuffer | Uint8Array | number[]>(
    "render_preview",
    { recipe, quality }
  );
  return parseMwf1Packet(buf, quality);
}

export async function ipcExportPreset(
  recipe: PresetRecipe,
  req: ExportRequest
): Promise<ExportResult> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Ekspor berkas lokal memerlukan aplikasi desktop MalingWarna.exe."
    );
  }
  return invoke<ExportResult>("export_preset", { recipe, req });
}

export async function ipcInstallToLightroom(
  recipe: PresetRecipe
): Promise<InstallResult> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Pemasangan langsung ke Lightroom memerlukan aplikasi desktop MalingWarna.exe."
    );
  }
  return invoke<InstallResult>("install_to_lightroom", { recipe });
}

export async function ipcSaveRecipeJson(
  path: string,
  recipe: PresetRecipe
): Promise<string> {
  return invoke<string>("save_recipe_json", { path, recipe });
}

export async function ipcLoadRecipeJson(path: string): Promise<PresetRecipe> {
  return invoke<PresetRecipe>("load_recipe_json", { path });
}

export async function ipcGetHistory(): Promise<AppStateSummary> {
  if (!isTauriRuntime()) {
    const summary = createDefaultAppStateSummary();
    try {
      const savedTheme = window.localStorage.getItem("malingwarna.theme");
      if (savedTheme === "light" || savedTheme === "dark") {
        summary.settings.theme = savedTheme;
      }
    } catch {
      // Ignore storage access failures
    }
    return summary;
  }
  return invoke<AppStateSummary>("get_history");
}

export async function ipcSaveSettings(
  settings: AppSettings
): Promise<AppStateSummary> {
  if (!isTauriRuntime()) {
    try {
      window.localStorage.setItem("malingwarna.theme", settings.theme);
    } catch {
      // Ignore storage access failures
    }
    return {
      ...createDefaultAppStateSummary(),
      settings,
    };
  }
  return invoke<AppStateSummary>("save_settings", { settings });
}
