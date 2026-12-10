import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ChangeEvent } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Eye, FolderInput, SlidersHorizontal, X } from "lucide-react";
import { ExportDialog, type ExportFeedback } from "./components/ExportDialog";
import { HeaderBar } from "./components/HeaderBar";
import { InspectorPanel } from "./components/InspectorPanel";
import { PreviewCanvas } from "./components/PreviewCanvas";
import { SourceDock } from "./components/SourceDock";
import {
  createDefaultRecipe,
  createDefaultSettings,
  enforceRecipeGuards,
} from "./lib/defaults";
import {
  ipcClearTargetImage,
  ipcExportPreset,
  ipcGetHistory,
  ipcGetOriginalPreviewUrl,
  ipcGetReferencePreviewUrl,
  ipcGetReferenceThumbUrl,
  ipcGetTargetThumbUrl,
  ipcInstallToLightroom,
  ipcLoadRecipeJson,
  ipcLoadReferenceBytes,
  ipcLoadReferencePath,
  ipcLoadTargetBytes,
  ipcLoadTargetPath,
  ipcOpenFolder,
  ipcPickFolder,
  ipcPickImageFile,
  ipcPickRecipeFile,
  ipcPickSavePath,
  ipcReanalyzeRecipe,
  ipcRenderPreviewFrame,
  ipcSaveRecipeJson,
  ipcSaveSettings,
  isTauriRuntime,
  revokeIfBlobUrl,
} from "./lib/ipc";
import type {
  AnalyzeOptions,
  AppSettings,
  CubeSize,
  HistogramData,
  HistoryEntry,
  LoadedImageMeta,
  PresetRecipe,
  PreviewFrame,
  RenderQuality,
  ThemeMode,
  WorkMode,
} from "./lib/types";

const SHARP_REFINE_DELAY_MS = 120;
const SLOW_INDICATOR_DELAY_MS = 180;

type ViewportBand = "desktop" | "split" | "compact";
type CompactPane = "source" | "canvas" | "inspector";

function resolveViewportBand(width: number): ViewportBand {
  if (width < 900) return "compact";
  if (width < 1200) return "split";
  return "desktop";
}

function extractErrorMessage(err: unknown): string {
  if (typeof err === "string" && err.trim().length > 0) return err;
  if (err instanceof Error && err.message.trim().length > 0) return err.message;
  return "Proses gagal dijalankan. Periksa berkas lalu coba lagi.";
}

function sanitizeFileStem(name: string): string {
  const cleaned = name
    .trim()
    .replace(/[<>:"/\\|?*]+/g, "_")
    .replace(/\s+/g, "_");
  return cleaned.length > 0 ? cleaned : "Preset_Malingwarna";
}

function getParentFolder(filePath: string | null | undefined): string | null {
  if (!filePath) return null;
  const idx = Math.max(filePath.lastIndexOf("\\"), filePath.lastIndexOf("/"));
  return idx > 0 ? filePath.slice(0, idx) : filePath;
}

export function App() {
  const [theme, setTheme] = useState<ThemeMode>("dark");
  const [settings, setSettings] = useState<AppSettings>(() =>
    createDefaultSettings()
  );
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [lightroomDetected, setLightroomDetected] = useState(false);

  const [viewportBand, setViewportBand] = useState<ViewportBand>(() =>
    typeof window !== "undefined"
      ? resolveViewportBand(window.innerWidth)
      : "desktop"
  );
  const [sourceDrawerOpen, setSourceDrawerOpen] = useState(false);
  const [compactPane, setCompactPane] = useState<CompactPane>("canvas");

  const [recipe, setRecipe] = useState<PresetRecipe>(() =>
    createDefaultRecipe()
  );
  const [baselineRecipe, setBaselineRecipe] = useState<PresetRecipe>(() =>
    createDefaultRecipe()
  );
  const [cubeSize, setCubeSize] = useState<CubeSize>(33);

  const [referenceMeta, setReferenceMeta] = useState<LoadedImageMeta | null>(
    null
  );
  const [referencePreviewUrl, setReferencePreviewUrl] = useState<string | null>(
    null
  );
  const [referenceThumbUrl, setReferenceThumbUrl] = useState<string | null>(
    null
  );
  const [targetMeta, setTargetMeta] = useState<LoadedImageMeta | null>(null);
  const [targetThumbUrl, setTargetThumbUrl] = useState<string | null>(null);
  const [beforeUrl, setBeforeUrl] = useState<string | null>(null);
  const [afterFrame, setAfterFrame] = useState<PreviewFrame | null>(null);
  const [histogram, setHistogram] = useState<HistogramData | null>(null);

  const [isAnalyzing, setIsAnalyzing] = useState(false);
  const [loadingMessage, setLoadingMessage] = useState<string | null>(null);
  const [isRenderingSlow, setIsRenderingSlow] = useState(false);
  const [dockError, setDockError] = useState<string | null>(null);

  const [exportOpen, setExportOpen] = useState(false);
  const [exportBusy, setExportBusy] = useState(false);
  const [exportFeedback, setExportFeedback] = useState<ExportFeedback | null>(
    null
  );

  const inFlightRef = useRef(false);
  const pendingRenderRef = useRef<{
    recipe: PresetRecipe;
    quality: RenderQuality;
  } | null>(null);
  const sharpTimerRef = useRef<number | null>(null);
  const slowTimerRef = useRef<number | null>(null);
  const renderEpochRef = useRef(0);
  const hadRenderErrorRef = useRef(false);
  const hasImageRef = useRef(false);
  const latestRecipeRef = useRef<PresetRecipe>(recipe);
  const baselineRecipeRef = useRef<PresetRecipe>(baselineRecipe);
  const settingsRef = useRef<AppSettings>(settings);
  const themeRef = useRef<ThemeMode>(theme);
  const cubeSizeRef = useRef<CubeSize>(cubeSize);
  const referenceMetaRef = useRef<LoadedImageMeta | null>(referenceMeta);
  const targetMetaRef = useRef<LoadedImageMeta | null>(targetMeta);

  const activeBeforeRef = useRef<string | null>(null);
  const activeRefPreviewRef = useRef<string | null>(null);
  const activeRefThumbRef = useRef<string | null>(null);
  const activeTargetThumbRef = useRef<string | null>(null);
  const refInputRef = useRef<HTMLInputElement | null>(null);
  const targetInputRef = useRef<HTMLInputElement | null>(null);
  const recipeJsonInputRef = useRef<HTMLInputElement | null>(null);

  latestRecipeRef.current = recipe;
  baselineRecipeRef.current = baselineRecipe;
  settingsRef.current = settings;
  themeRef.current = theme;
  cubeSizeRef.current = cubeSize;
  referenceMetaRef.current = referenceMeta;
  targetMetaRef.current = targetMeta;

  const workMode: WorkMode = referenceMeta && targetMeta ? "matched" : "single";
  const hasImage = Boolean(referenceMeta || targetMeta);
  hasImageRef.current = hasImage;

  const activeImageMeta = targetMeta ?? referenceMeta;
  const previewSize = useMemo(
    () =>
      activeImageMeta
        ? {
            width: activeImageMeta.previewWidth,
            height: activeImageMeta.previewHeight,
          }
        : null,
    [activeImageMeta]
  );

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  useEffect(() => {
    const onResize = () => {
      const next = resolveViewportBand(window.innerWidth);
      setViewportBand(next);
      if (next !== "split") {
        setSourceDrawerOpen(false);
      }
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  useEffect(() => {
    if (!sourceDrawerOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSourceDrawerOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [sourceDrawerOpen]);

  useEffect(() => {
    let cancelled = false;
    ipcGetHistory()
      .then((summary) => {
        if (cancelled) return;
        setSettings(summary.settings);
        setTheme(summary.settings.theme);
        setCubeSize(summary.settings.defaultCubeSize);
        setHistory(summary.history);
        setLightroomDetected(summary.lightroomDetected);
        setRecipe((prev) =>
          enforceRecipeGuards({
            ...prev,
            group: summary.settings.defaultGroup || "Malingwarna",
            skinGuard: summary.settings.defaultSkinGuard,
            rawSafeWb: summary.settings.defaultRawSafeWb,
            lockExposure: summary.settings.defaultLockExposure,
          })
        );
      })
      .catch(() => {
        // Retain local defaults when backend storage is unavailable
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    return () => {
      renderEpochRef.current += 1;
      if (sharpTimerRef.current !== null) {
        window.clearTimeout(sharpTimerRef.current);
      }
      if (slowTimerRef.current !== null) {
        window.clearTimeout(slowTimerRef.current);
      }
      revokeIfBlobUrl(activeBeforeRef.current);
      revokeIfBlobUrl(activeRefPreviewRef.current);
      revokeIfBlobUrl(activeRefThumbRef.current);
      revokeIfBlobUrl(activeTargetThumbRef.current);
    };
  }, []);

  const replaceUrl = useCallback(
    (
      refHolder: { current: string | null },
      setter: (next: string | null) => void,
      nextUrl: string | null
    ) => {
      const prev = refHolder.current;
      refHolder.current = nextUrl;
      setter(nextUrl);
      if (prev && prev !== nextUrl) {
        revokeIfBlobUrl(prev);
      }
    },
    []
  );

  const buildAnalyzeOptions = useCallback(
    (overrides?: Partial<AnalyzeOptions>): AnalyzeOptions => {
      const cur = latestRecipeRef.current;
      return {
        name: overrides?.name ?? (cur.name.trim() || "Preset Malingwarna"),
        group: overrides?.group ?? (cur.group.trim() || "Malingwarna"),
        skinGuard: overrides?.skinGuard ?? cur.skinGuard,
        rawSafeWb: overrides?.rawSafeWb ?? cur.rawSafeWb,
        lockExposure: overrides?.lockExposure ?? cur.lockExposure,
      };
    },
    []
  );

  // Single-flight coalescer: at most one IPC render runs at a time; newer drags overwrite pending
  const pumpRenderQueue = useCallback(() => {
    if (inFlightRef.current) return;
    const next = pendingRenderRef.current;
    if (!next) return;

    pendingRenderRef.current = null;
    inFlightRef.current = true;
    const epoch = renderEpochRef.current;

    if (slowTimerRef.current !== null) {
      window.clearTimeout(slowTimerRef.current);
    }
    slowTimerRef.current = window.setTimeout(() => {
      if (inFlightRef.current && renderEpochRef.current === epoch) {
        setIsRenderingSlow(true);
      }
    }, SLOW_INDICATOR_DELAY_MS);

    ipcRenderPreviewFrame(next.recipe, next.quality)
      .then((frame) => {
        if (slowTimerRef.current !== null) {
          window.clearTimeout(slowTimerRef.current);
          slowTimerRef.current = null;
        }
        if (renderEpochRef.current === epoch) {
          setIsRenderingSlow(false);
          if (frame) {
            if (hadRenderErrorRef.current) {
              hadRenderErrorRef.current = false;
              setDockError(null);
            }
            setAfterFrame(frame);
            setHistogram(frame.histogram);
          }
        }
      })
      .catch((err) => {
        if (slowTimerRef.current !== null) {
          window.clearTimeout(slowTimerRef.current);
          slowTimerRef.current = null;
        }
        console.error("[MalingWarna] Gagal merender pratinjau:", err);
        if (renderEpochRef.current === epoch) {
          setIsRenderingSlow(false);
          hadRenderErrorRef.current = true;
          setDockError(extractErrorMessage(err));
        }
      })
      .finally(() => {
        inFlightRef.current = false;
        if (pendingRenderRef.current) {
          pumpRenderQueue();
        }
      });
  }, []);

  const enqueueRender = useCallback(
    (nextRecipe: PresetRecipe, quality: RenderQuality) => {
      pendingRenderRef.current = { recipe: nextRecipe, quality };
      pumpRenderQueue();
    },
    [pumpRenderQueue]
  );

  const requestRender = useCallback(
    (nextRecipe: PresetRecipe, mode: "interactive" | "sharp") => {
      latestRecipeRef.current = nextRecipe;
      if (sharpTimerRef.current !== null) {
        window.clearTimeout(sharpTimerRef.current);
        sharpTimerRef.current = null;
      }
      if (!hasImageRef.current) return;

      if (mode === "interactive") {
        enqueueRender(nextRecipe, "fast");
        sharpTimerRef.current = window.setTimeout(() => {
          sharpTimerRef.current = null;
          if (hasImageRef.current) {
            enqueueRender(latestRecipeRef.current, "sharp");
          }
        }, SHARP_REFINE_DELAY_MS);
      } else {
        enqueueRender(nextRecipe, "sharp");
      }
    },
    [enqueueRender]
  );

  const syncPreviewAndThumbUrls = useCallback(
    async (opts: {
      refreshReference: boolean;
      refreshTarget: boolean;
      clearTarget?: boolean;
    }) => {
      const [origUrl, refPrevUrl, refThUrl, tgtThUrl] = await Promise.all([
        ipcGetOriginalPreviewUrl(),
        opts.refreshReference
          ? ipcGetReferencePreviewUrl()
          : Promise.resolve(undefined),
        opts.refreshReference
          ? ipcGetReferenceThumbUrl()
          : Promise.resolve(undefined),
        opts.refreshTarget
          ? ipcGetTargetThumbUrl()
          : Promise.resolve(undefined),
      ]);

      replaceUrl(activeBeforeRef, setBeforeUrl, origUrl);

      if (opts.refreshReference && refPrevUrl !== undefined) {
        replaceUrl(activeRefPreviewRef, setReferencePreviewUrl, refPrevUrl);
      }
      if (opts.refreshReference && refThUrl !== undefined) {
        replaceUrl(activeRefThumbRef, setReferenceThumbUrl, refThUrl);
      }
      if (opts.refreshTarget && tgtThUrl !== undefined) {
        replaceUrl(activeTargetThumbRef, setTargetThumbUrl, tgtThUrl);
      } else if (opts.clearTarget) {
        replaceUrl(activeTargetThumbRef, setTargetThumbUrl, null);
      }
    },
    [replaceUrl]
  );

  const applyLoadedImage = useCallback(
    async (
      kind: "reference" | "target",
      res: {
        meta: LoadedImageMeta;
        recipe: PresetRecipe;
        histogram: HistogramData;
      }
    ) => {
      renderEpochRef.current += 1;
      if (sharpTimerRef.current !== null) {
        window.clearTimeout(sharpTimerRef.current);
        sharpTimerRef.current = null;
      }
      pendingRenderRef.current = null;

      const guarded = enforceRecipeGuards(res.recipe);
      hasImageRef.current = true;
      latestRecipeRef.current = guarded;
      baselineRecipeRef.current = guarded;

      if (kind === "reference") {
        referenceMetaRef.current = res.meta;
        setReferenceMeta(res.meta);
      } else {
        targetMetaRef.current = res.meta;
        setTargetMeta(res.meta);
      }

      setAfterFrame(null);
      setRecipe(guarded);
      setBaselineRecipe(guarded);
      setHistogram(res.histogram);

      await syncPreviewAndThumbUrls({
        refreshReference: kind === "reference",
        refreshTarget: kind === "target",
      });
      requestRender(guarded, "sharp");
    },
    [requestRender, syncPreviewAndThumbUrls]
  );

  const loadReferenceFromPath = useCallback(
    async (path: string) => {
      setIsAnalyzing(true);
      setLoadingMessage("Membuat pratinjau ringan...");
      setDockError(null);
      try {
        const res = await ipcLoadReferencePath(path, buildAnalyzeOptions());
        await applyLoadedImage("reference", res);
      } catch (err) {
        setDockError(extractErrorMessage(err));
      } finally {
        setIsAnalyzing(false);
        setLoadingMessage(null);
      }
    },
    [applyLoadedImage, buildAnalyzeOptions]
  );

  const loadReferenceFromFile = useCallback(
    async (file: File) => {
      setIsAnalyzing(true);
      setLoadingMessage("Membuat pratinjau ringan...");
      setDockError(null);
      try {
        const res = await ipcLoadReferenceBytes(file, buildAnalyzeOptions());
        await applyLoadedImage("reference", res);
      } catch (err) {
        setDockError(extractErrorMessage(err));
      } finally {
        setIsAnalyzing(false);
        setLoadingMessage(null);
      }
    },
    [applyLoadedImage, buildAnalyzeOptions]
  );

  const loadTargetFromPath = useCallback(
    async (path: string) => {
      setIsAnalyzing(true);
      setLoadingMessage("Membuat pratinjau ringan...");
      setDockError(null);
      try {
        const res = await ipcLoadTargetPath(path, buildAnalyzeOptions());
        await applyLoadedImage("target", res);
      } catch (err) {
        setDockError(extractErrorMessage(err));
      } finally {
        setIsAnalyzing(false);
        setLoadingMessage(null);
      }
    },
    [applyLoadedImage, buildAnalyzeOptions]
  );

  const loadTargetFromFile = useCallback(
    async (file: File) => {
      setIsAnalyzing(true);
      setLoadingMessage("Membuat pratinjau ringan...");
      setDockError(null);
      try {
        const res = await ipcLoadTargetBytes(file, buildAnalyzeOptions());
        await applyLoadedImage("target", res);
      } catch (err) {
        setDockError(extractErrorMessage(err));
      } finally {
        setIsAnalyzing(false);
        setLoadingMessage(null);
      }
    },
    [applyLoadedImage, buildAnalyzeOptions]
  );

  const handlePickReference = useCallback(async () => {
    if (isTauriRuntime()) {
      const selected = await ipcPickImageFile("Pilih Foto Referensi");
      if (selected) {
        await loadReferenceFromPath(selected);
      }
    } else {
      refInputRef.current?.click();
    }
  }, [loadReferenceFromPath]);

  const handlePickTarget = useCallback(async () => {
    if (isTauriRuntime()) {
      const selected = await ipcPickImageFile("Pilih Foto Target");
      if (selected) {
        await loadTargetFromPath(selected);
      }
    } else {
      targetInputRef.current?.click();
    }
  }, [loadTargetFromPath]);

  const handleClearTarget = useCallback(async () => {
    setIsAnalyzing(true);
    setLoadingMessage("Menganalisis warna foto...");
    setDockError(null);
    try {
      const next = await ipcClearTargetImage(buildAnalyzeOptions());
      const guarded = enforceRecipeGuards(next);
      renderEpochRef.current += 1;
      targetMetaRef.current = null;
      hasImageRef.current = Boolean(referenceMetaRef.current);
      setTargetMeta(null);
      setAfterFrame(null);
      setRecipe(guarded);
      setBaselineRecipe(guarded);
      if (hasImageRef.current) {
        await syncPreviewAndThumbUrls({
          refreshReference: false,
          refreshTarget: false,
          clearTarget: true,
        });
        requestRender(guarded, "sharp");
      } else {
        replaceUrl(activeBeforeRef, setBeforeUrl, null);
        replaceUrl(activeTargetThumbRef, setTargetThumbUrl, null);
      }
    } catch (err) {
      setDockError(extractErrorMessage(err));
    } finally {
      setIsAnalyzing(false);
      setLoadingMessage(null);
    }
  }, [buildAnalyzeOptions, requestRender, syncPreviewAndThumbUrls]);

  const handleReanalyze = useCallback(
    async (overrides?: Partial<AnalyzeOptions>) => {
      if (!referenceMetaRef.current) return;
      setIsAnalyzing(true);
      setLoadingMessage("Menganalisis warna foto...");
      setDockError(null);
      try {
        const next = await ipcReanalyzeRecipe(buildAnalyzeOptions(overrides));
        const guarded = enforceRecipeGuards(next);
        setRecipe(guarded);
        setBaselineRecipe(guarded);
        requestRender(guarded, "sharp");
      } catch (err) {
        setDockError(extractErrorMessage(err));
      } finally {
        setIsAnalyzing(false);
        setLoadingMessage(null);
      }
    },
    [buildAnalyzeOptions, requestRender]
  );

  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const items = e.clipboardData?.items;
      if (!items) return;
      for (let i = 0; i < items.length; i++) {
        const item = items[i];
        if (item.type.startsWith("image/")) {
          const blob = item.getAsFile();
          if (blob) {
            e.preventDefault();
            const ext = item.type.split("/")[1] || "png";
            const file = new File([blob], `clipboard.${ext}`, {
              type: item.type,
            });
            void loadReferenceFromFile(file);
            return;
          }
        }
      }
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [loadReferenceFromFile]);

  // Native Tauri drop supplies real OS paths required to decode camera RAW files
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "drop" && event.payload.paths.length > 0) {
          const firstPath = event.payload.paths[0];
          const pos = event.payload.position;
          if (referenceMeta && pos.x <= 280 && pos.y >= 240 && pos.y <= 460) {
            void loadTargetFromPath(firstPath);
          } else {
            void loadReferenceFromPath(firstPath);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {
        // Ignore outside Tauri webview context
      });

    return () => {
      if (unlisten) unlisten();
    };
  }, [loadReferenceFromPath, loadTargetFromPath, referenceMeta]);

  const handleToggleTheme = useCallback(() => {
    const nextTheme: ThemeMode = themeRef.current === "dark" ? "light" : "dark";
    setTheme(nextTheme);
    const nextSettings: AppSettings = { ...settingsRef.current, theme: nextTheme };
    setSettings(nextSettings);
    void ipcSaveSettings(nextSettings).catch(() => {});
  }, []);

  const handleToggleProtection = useCallback(
    (key: "skinGuard" | "rawSafeWb" | "lockExposure", nextVal: boolean) => {
      const cur = latestRecipeRef.current;
      const updated = enforceRecipeGuards({
        ...cur,
        [key]: nextVal,
        basic:
          key === "lockExposure" && !nextVal
            ? { ...cur.basic, exposure: 0 }
            : cur.basic,
      });
      setRecipe(updated);
      if (referenceMetaRef.current) {
        void handleReanalyze({ [key]: nextVal });
      } else if (hasImageRef.current) {
        requestRender(updated, "sharp");
      }
    },
    [handleReanalyze, requestRender]
  );

  const handleToggleSkinGuard = useCallback(
    (next: boolean) => handleToggleProtection("skinGuard", next),
    [handleToggleProtection]
  );

  const handleToggleRawSafeWb = useCallback(
    (next: boolean) => handleToggleProtection("rawSafeWb", next),
    [handleToggleProtection]
  );

  const handleToggleLockExposure = useCallback(
    (next: boolean) => handleToggleProtection("lockExposure", next),
    [handleToggleProtection]
  );

  const handleRecipeChange = useCallback(
    (next: PresetRecipe) => {
      const guarded = enforceRecipeGuards(next);
      setRecipe(guarded);
      requestRender(guarded, "interactive");
    },
    [requestRender]
  );

  const handleResetRecipe = useCallback(() => {
    const cur = latestRecipeRef.current;
    const next = referenceMetaRef.current
      ? enforceRecipeGuards(baselineRecipeRef.current)
      : createDefaultRecipe({
          name: cur.name,
          group: cur.group,
          skinGuard: cur.skinGuard,
          rawSafeWb: cur.rawSafeWb,
          lockExposure: cur.lockExposure,
        });
    setRecipe(next);
    requestRender(next, "sharp");
  }, [requestRender]);

  const handlePresetNameChange = useCallback((name: string) => {
    setRecipe((prev) => ({ ...prev, name }));
  }, []);

  const handleToggleSourceDrawer = useCallback(() => {
    setSourceDrawerOpen((prev) => !prev);
  }, []);

  const handleOpenExport = useCallback(() => {
    setExportFeedback(null);
    setExportOpen(true);
  }, []);

  const handleCloseExport = useCallback(() => {
    setExportOpen(false);
  }, []);

  const handleUpdateRecipeMeta = useCallback(
    (patch: { name?: string; group?: string; cameraProfile?: string }) => {
      setRecipe((prev) => ({ ...prev, ...patch }));
    },
    []
  );

  const handleChangeCubeSize = useCallback((size: CubeSize) => {
    setCubeSize(size);
    const nextSettings = { ...settingsRef.current, defaultCubeSize: size };
    setSettings(nextSettings);
    void ipcSaveSettings(nextSettings).catch(() => {});
  }, []);

  const refreshHistory = useCallback(async () => {
    try {
      const summary = await ipcGetHistory();
      setHistory(summary.history);
      setSettings(summary.settings);
      setLightroomDetected(summary.lightroomDetected);
    } catch {
      // Keep current state when history reload fails
    }
  }, []);

  const handleExportSingle = useCallback(
    async (kind: "xmp" | "cube" | "png") => {
      setExportBusy(true);
      setExportFeedback(null);
      try {
        const curRecipe = latestRecipeRef.current;
        const curCubeSize = cubeSizeRef.current;
        const stem = sanitizeFileStem(curRecipe.name);
        const ext = kind === "png" ? "png" : kind;
        const defaultName =
          kind === "png" ? `${stem}_compare.png` : `${stem}.${ext}`;
        const title =
          kind === "xmp"
            ? "Simpan Preset Lightroom (.xmp)"
            : kind === "cube"
              ? "Simpan 3D LUT (.cube)"
              : "Simpan Strip Banding (.png)";

        const savePath = await ipcPickSavePath({
          defaultName,
          extension: ext,
          title,
          initialDir: settingsRef.current.lastExportDir,
        });
        if (!savePath) {
          setExportBusy(false);
          return;
        }

        const folder = getParentFolder(savePath) ?? "";
        const res = await ipcExportPreset(curRecipe, {
          outputDir: folder,
          fileStem: stem,
          exportXmp: kind === "xmp",
          exportCube: kind === "cube",
          cubeSize: curCubeSize,
          exportPreviewStrip: kind === "png",
          xmpPath: kind === "xmp" ? savePath : null,
          cubePath: kind === "cube" ? savePath : null,
          previewStripPath: kind === "png" ? savePath : null,
        });

        const savedTarget =
          res.xmpPath ?? res.cubePath ?? res.previewStripPath ?? savePath;
        setExportFeedback({
          kind: "success",
          message: `Preset tersimpan di ${savedTarget}.`,
          folderPath: savedTarget,
        });
        await refreshHistory();
      } catch (err) {
        setExportFeedback({
          kind: "error",
          message: extractErrorMessage(err),
        });
      } finally {
        setExportBusy(false);
      }
    },
    [refreshHistory]
  );

  const handleExportBundle = useCallback(async () => {
    setExportBusy(true);
    setExportFeedback(null);
    try {
      const folder = await ipcPickFolder(
        "Pilih Folder Ekspor Paket",
        settingsRef.current.lastExportDir
      );
      if (!folder) {
        setExportBusy(false);
        return;
      }
      const curRecipe = latestRecipeRef.current;
      const stem = sanitizeFileStem(curRecipe.name);
      const res = await ipcExportPreset(curRecipe, {
        outputDir: folder,
        fileStem: stem,
        exportXmp: true,
        exportCube: true,
        cubeSize: cubeSizeRef.current,
        exportPreviewStrip: false,
      });
      setExportFeedback({
        kind: "success",
        message: `Paket .xmp dan .cube (${res.cubeRows ?? 35937} baris) tersimpan di ${folder}.`,
        folderPath: res.xmpPath ?? folder,
      });
      await refreshHistory();
    } catch (err) {
      setExportFeedback({
        kind: "error",
        message: extractErrorMessage(err),
      });
    } finally {
      setExportBusy(false);
    }
  }, [refreshHistory]);

  const handleInstallToLightroom = useCallback(async () => {
    setExportBusy(true);
    setExportFeedback(null);
    try {
      const res = await ipcInstallToLightroom(latestRecipeRef.current);
      setExportFeedback({
        kind: "success",
        message:
          "Preset terpasang di Lightroom. Mulai ulang Lightroom jika belum muncul.",
        folderPath: res.installedPath,
      });
      await refreshHistory();
    } catch (err) {
      setExportFeedback({
        kind: "error",
        message: extractErrorMessage(err),
      });
    } finally {
      setExportBusy(false);
    }
  }, [refreshHistory]);

  const handleSaveRecipeJson = useCallback(async () => {
    const curRecipe = latestRecipeRef.current;
    const stem = sanitizeFileStem(curRecipe.name);
    if (!isTauriRuntime()) {
      const blob = new Blob([JSON.stringify(curRecipe, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${stem}.json`;
      a.click();
      URL.revokeObjectURL(url);
      setExportFeedback({
        kind: "success",
        message: `Resep ${stem}.json diunduh.`,
      });
      return;
    }

    setExportBusy(true);
    setExportFeedback(null);
    try {
      const savePath = await ipcPickSavePath({
        defaultName: `${stem}.json`,
        extension: "json",
        title: "Simpan Resep MalingWarna (.json)",
        initialDir: settingsRef.current.lastExportDir,
      });
      if (!savePath) {
        setExportBusy(false);
        return;
      }
      await ipcSaveRecipeJson(savePath, curRecipe);
      setExportFeedback({
        kind: "success",
        message: `Resep JSON tersimpan di ${savePath}.`,
        folderPath: savePath,
      });
    } catch (err) {
      setExportFeedback({
        kind: "error",
        message: extractErrorMessage(err),
      });
    } finally {
      setExportBusy(false);
    }
  }, []);

  const handleLoadRecipeJson = useCallback(async () => {
    if (!isTauriRuntime()) {
      recipeJsonInputRef.current?.click();
      return;
    }

    setExportBusy(true);
    setExportFeedback(null);
    try {
      const path = await ipcPickRecipeFile("Buka Resep MalingWarna (.json)");
      if (!path) {
        setExportBusy(false);
        return;
      }
      const loaded = await ipcLoadRecipeJson(path);
      const guarded = enforceRecipeGuards(loaded);
      setRecipe(guarded);
      setBaselineRecipe(guarded);
      requestRender(guarded, "sharp");
      setExportFeedback({
        kind: "success",
        message: `Resep ${guarded.name} berhasil dimuat.`,
      });
    } catch (err) {
      setExportFeedback({
        kind: "error",
        message: extractErrorMessage(err),
      });
    } finally {
      setExportBusy(false);
    }
  }, [requestRender]);

  const handleBrowserJsonFile = useCallback(
    async (e: ChangeEvent<HTMLInputElement>) => {
      const file = e.target.files?.[0];
      e.target.value = "";
      if (!file) return;
      try {
        const text = await file.text();
        const parsed = JSON.parse(text) as Partial<PresetRecipe>;
        const merged = enforceRecipeGuards(createDefaultRecipe(parsed));
        setRecipe(merged);
        setBaselineRecipe(merged);
        requestRender(merged, "sharp");
        setExportFeedback({
          kind: "success",
          message: `Resep ${merged.name} berhasil dimuat.`,
        });
      } catch {
        setDockError(
          "Berkas JSON resep tidak valid. Pilih berkas resep MalingWarna yang benar."
        );
      }
    },
    [requestRender]
  );

  const handleLoadHistoryEntry = useCallback(
    (entry: HistoryEntry) => {
      const guarded = enforceRecipeGuards(entry.recipe);
      setRecipe(guarded);
      setBaselineRecipe(guarded);
      requestRender(guarded, "sharp");
    },
    [requestRender]
  );

  const handlePickReferenceSync = useCallback(() => {
    void handlePickReference();
  }, [handlePickReference]);

  const handleDropReferenceSync = useCallback(
    (file: File) => {
      void loadReferenceFromFile(file);
    },
    [loadReferenceFromFile]
  );

  const handlePickTargetSync = useCallback(() => {
    void handlePickTarget();
  }, [handlePickTarget]);

  const handleDropTargetSync = useCallback(
    (file: File) => {
      void loadTargetFromFile(file);
    },
    [loadTargetFromFile]
  );

  const handleClearTargetSync = useCallback(() => {
    void handleClearTarget();
  }, [handleClearTarget]);

  const handleReanalyzeSync = useCallback(() => {
    void handleReanalyze();
  }, [handleReanalyze]);

  const handleLoadRecipeJsonSync = useCallback(() => {
    void handleLoadRecipeJson();
  }, [handleLoadRecipeJson]);

  const handleSaveRecipeJsonSync = useCallback(() => {
    void handleSaveRecipeJson();
  }, [handleSaveRecipeJson]);

  const handleExportXmpSync = useCallback(() => {
    void handleExportSingle("xmp");
  }, [handleExportSingle]);

  const handleExportCubeSync = useCallback(() => {
    void handleExportSingle("cube");
  }, [handleExportSingle]);

  const handleExportBundleSync = useCallback(() => {
    void handleExportBundle();
  }, [handleExportBundle]);

  const handleExportPreviewPngSync = useCallback(() => {
    void handleExportSingle("png");
  }, [handleExportSingle]);

  const handleInstallToLightroomSync = useCallback(() => {
    void handleInstallToLightroom();
  }, [handleInstallToLightroom]);

  const handleOpenFolderSync = useCallback((path: string) => {
    void ipcOpenFolder(path);
  }, []);

  const sourceDockProps = useMemo(
    () => ({
      referenceMeta,
      referenceThumbUrl,
      targetMeta,
      targetThumbUrl,
      skinGuard: recipe.skinGuard,
      rawSafeWb: recipe.rawSafeWb,
      lockExposure: recipe.lockExposure,
      isAnalyzing,
      loadingMessage,
      errorMessage: dockError,
      history,
      onPickReference: handlePickReferenceSync,
      onDropReferenceFile: handleDropReferenceSync,
      onPickTarget: handlePickTargetSync,
      onDropTargetFile: handleDropTargetSync,
      onClearTarget: handleClearTargetSync,
      onToggleSkinGuard: handleToggleSkinGuard,
      onToggleRawSafeWb: handleToggleRawSafeWb,
      onToggleLockExposure: handleToggleLockExposure,
      onReanalyze: handleReanalyzeSync,
      onLoadHistory: handleLoadHistoryEntry,
    }),
    [
      dockError,
      handleClearTargetSync,
      handleDropReferenceSync,
      handleDropTargetSync,
      handleLoadHistoryEntry,
      handlePickReferenceSync,
      handlePickTargetSync,
      handleReanalyzeSync,
      handleToggleLockExposure,
      handleToggleRawSafeWb,
      handleToggleSkinGuard,
      history,
      isAnalyzing,
      loadingMessage,
      recipe.lockExposure,
      recipe.rawSafeWb,
      recipe.skinGuard,
      referenceMeta,
      referenceThumbUrl,
      targetMeta,
      targetThumbUrl,
    ]
  );

  return (
    <div
      className="w-[100dvw] h-[100dvh] flex flex-col overflow-hidden"
      style={{ background: "var(--bg-app)", color: "var(--text-primary)" }}
    >
      <input
        ref={refInputRef}
        type="file"
        accept="image/jpeg,image/png,image/webp,image/tiff,.jpg,.jpeg,.png,.webp,.tif,.tiff"
        className="hidden"
        aria-hidden="true"
        tabIndex={-1}
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) void loadReferenceFromFile(file);
        }}
      />
      <input
        ref={targetInputRef}
        type="file"
        accept="image/jpeg,image/png,image/webp,image/tiff,.jpg,.jpeg,.png,.webp,.tif,.tiff"
        className="hidden"
        aria-hidden="true"
        tabIndex={-1}
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) void loadTargetFromFile(file);
        }}
      />
      <input
        ref={recipeJsonInputRef}
        type="file"
        accept=".json,application/json"
        className="hidden"
        aria-hidden="true"
        tabIndex={-1}
        onChange={handleBrowserJsonFile}
      />

      <HeaderBar
        presetName={recipe.name}
        onPresetNameChange={handlePresetNameChange}
        workMode={workMode}
        theme={theme}
        onToggleTheme={handleToggleTheme}
        hasReference={Boolean(referenceMeta)}
        sourceDrawerOpen={sourceDrawerOpen}
        onToggleSourceDrawer={handleToggleSourceDrawer}
        onOpenExport={handleOpenExport}
        onLoadRecipeJson={handleLoadRecipeJsonSync}
        onSaveRecipeJson={handleSaveRecipeJsonSync}
      />

      <div className="relative flex flex-1 min-h-0 min-w-0 overflow-hidden">
        {viewportBand === "desktop" && <SourceDock {...sourceDockProps} />}

        {viewportBand === "split" && sourceDrawerOpen && (
          <div
            className="absolute inset-0 z-30 flex"
            style={{ background: "rgba(13, 12, 12, 0.58)" }}
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) {
                setSourceDrawerOpen(false);
              }
            }}
          >
            <div
              className="relative h-full flex flex-col shrink-0"
              style={{
                width: "var(--dock-w)",
                boxShadow: "var(--shadow-modal)",
              }}
            >
              <div
                className="flex items-center justify-between px-4 h-[40px] shrink-0"
                style={{
                  background: "var(--bg-panel)",
                  borderBottom: "1px solid var(--border-subtle)",
                  borderRight: "1px solid var(--border-subtle)",
                }}
              >
                <span className="text-[12px] font-semibold">Sumber Foto</span>
                <button
                  type="button"
                  onClick={() => setSourceDrawerOpen(false)}
                  aria-label="Tutup panel sumber foto"
                  className="mw-btn-ghost w-[28px] h-[28px] p-0"
                >
                  <X size={15} strokeWidth={1.5} aria-hidden="true" />
                </button>
              </div>
              <div className="flex-1 min-h-0">
                <SourceDock {...sourceDockProps} />
              </div>
            </div>
          </div>
        )}

        {viewportBand === "compact" ? (
          <>
            {compactPane === "source" && (
              <SourceDock {...sourceDockProps} fullWidth />
            )}
            {compactPane === "canvas" && (
              <PreviewCanvas
                workMode={workMode}
                referenceUrl={referencePreviewUrl}
                beforeUrl={beforeUrl}
                afterFrame={afterFrame}
                previewSize={previewSize}
                isRenderingSlow={isRenderingSlow}
                onPickReference={handlePickReferenceSync}
                onDropReferenceFile={handleDropReferenceSync}
              />
            )}
            {compactPane === "inspector" && (
              <InspectorPanel
                recipe={recipe}
                histogram={histogram}
                hasImage={hasImage}
                fullWidth
                onChangeRecipe={handleRecipeChange}
                onResetRecipe={handleResetRecipe}
              />
            )}
          </>
        ) : (
          <>
            <PreviewCanvas
              workMode={workMode}
              referenceUrl={referencePreviewUrl}
              beforeUrl={beforeUrl}
              afterFrame={afterFrame}
              previewSize={previewSize}
              isRenderingSlow={isRenderingSlow}
              onPickReference={handlePickReferenceSync}
              onDropReferenceFile={handleDropReferenceSync}
            />

            <InspectorPanel
              recipe={recipe}
              histogram={histogram}
              hasImage={hasImage}
              onChangeRecipe={handleRecipeChange}
              onResetRecipe={handleResetRecipe}
            />
          </>
        )}
      </div>

      {viewportBand === "compact" && (
        <nav
          aria-label="Navigasi panel kerja"
          className="mw-bottom-nav"
          data-testid="compact-bottom-nav"
        >
          <button
            type="button"
            data-active={compactPane === "source" ? "true" : "false"}
            aria-current={compactPane === "source" ? "page" : undefined}
            onClick={() => setCompactPane("source")}
            className="mw-bottom-tab"
          >
            <FolderInput size={16} strokeWidth={1.5} aria-hidden="true" />
            <span>Sumber</span>
          </button>
          <button
            type="button"
            data-active={compactPane === "canvas" ? "true" : "false"}
            aria-current={compactPane === "canvas" ? "page" : undefined}
            onClick={() => setCompactPane("canvas")}
            className="mw-bottom-tab"
          >
            <Eye size={16} strokeWidth={1.5} aria-hidden="true" />
            <span>Kanvas</span>
          </button>
          <button
            type="button"
            data-active={compactPane === "inspector" ? "true" : "false"}
            aria-current={compactPane === "inspector" ? "page" : undefined}
            onClick={() => setCompactPane("inspector")}
            className="mw-bottom-tab"
          >
            <SlidersHorizontal size={16} strokeWidth={1.5} aria-hidden="true" />
            <span>Inspektor</span>
          </button>
        </nav>
      )}

      <ExportDialog
        open={exportOpen}
        recipe={recipe}
        cubeSize={cubeSize}
        isBusy={exportBusy}
        feedback={exportFeedback}
        lightroomDetected={lightroomDetected}
        onClose={handleCloseExport}
        onUpdateRecipeMeta={handleUpdateRecipeMeta}
        onChangeCubeSize={handleChangeCubeSize}
        onExportXmp={handleExportXmpSync}
        onExportCube={handleExportCubeSync}
        onExportBundle={handleExportBundleSync}
        onExportPreviewPng={handleExportPreviewPngSync}
        onSaveRecipeJson={handleSaveRecipeJsonSync}
        onLoadRecipeJson={handleLoadRecipeJsonSync}
        onInstallToLightroom={handleInstallToLightroomSync}
        onOpenFolder={handleOpenFolderSync}
      />
    </div>
  );
}

export default App;
