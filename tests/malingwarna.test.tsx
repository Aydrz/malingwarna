import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import App from "../src/App";
import { ColorGradingWheel } from "../src/components/ColorGradingWheel";
import { CurveEditor } from "../src/components/CurveEditor";
import { ExportDialog } from "../src/components/ExportDialog";
import { InspectorPanel } from "../src/components/InspectorPanel";
import { SourceDock } from "../src/components/SourceDock";
import {
  buildCurveSvgPath,
  buildMonotoneCurveLut,
  normalizeCurvePoints,
} from "../src/lib/curveMath";
import {
  countModifiedParameters,
  countSectionModified,
  createDefaultRecipe,
  enforceRecipeGuards,
  formatProxyMeta,
} from "../src/lib/defaults";
import {
  ipcLoadReferenceBytes,
  MWF1_HEADER_BYTES,
  parseMwf1Packet,
} from "../src/lib/ipc";
import type { CubeSize, LoadedImageMeta, PresetRecipe } from "../src/lib/types";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: () => Promise.resolve(() => {}),
  }),
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.useRealTimers();
  delete window.__TAURI_INTERNALS__;
  document.documentElement.setAttribute("data-theme", "dark");
});

describe("Defaults, Guards, and Curve Math", () => {
  it("uses Bahasa Lazim default preset name and enforces Skin Guard and RAW-Safe WB", () => {
    const raw = createDefaultRecipe({
      skinGuard: true,
      rawSafeWb: true,
    });
    expect(raw.name).toBe("Preset Malingwarna");

    raw.basic.tempDelta = 24;
    raw.basic.tintDelta = -18;
    raw.hsl.orange.hue = 45;
    raw.hsl.orange.sat = -60;

    const guarded = enforceRecipeGuards(raw);
    expect(guarded.basic.tempDelta).toBe(0);
    expect(guarded.basic.tintDelta).toBe(0);
    expect(guarded.hsl.orange.hue).toBe(12);
    expect(guarded.hsl.orange.sat).toBe(-20);
  });

  it("allows full WB and Orange HSL range when guards are disabled", () => {
    const raw = createDefaultRecipe({
      skinGuard: false,
      rawSafeWb: false,
    });
    raw.basic.tempDelta = 24;
    raw.basic.tintDelta = -14;
    raw.hsl.orange.hue = 38;
    raw.hsl.orange.sat = -45;

    const result = enforceRecipeGuards(raw);
    expect(result.basic.tempDelta).toBe(24);
    expect(result.basic.tintDelta).toBe(-14);
    expect(result.hsl.orange.hue).toBe(38);
    expect(result.hsl.orange.sat).toBe(-45);
  });

  it("counts modified parameters globally and per inspector section", () => {
    const recipe = createDefaultRecipe();
    expect(countModifiedParameters(recipe)).toBe(0);

    recipe.amount = 135;
    recipe.basic.contrast = 18;
    recipe.hsl.blue.sat = 12;
    recipe.effects.vignetteAmount = -15;

    const sections = countSectionModified(recipe);
    expect(sections.basic).toBe(1);
    expect(sections.hsl).toBe(1);
    expect(sections.effects).toBe(1);
    expect(sections.total).toBe(4);
  });

  it("produces monotone Fritsch-Carlson LUT with normalized endpoints", () => {
    const normalized = normalizeCurvePoints([
      [128, 140],
      [64, 58],
    ]);
    expect(normalized[0][0]).toBe(0);
    expect(normalized[normalized.length - 1][0]).toBe(255);

    const lut = buildMonotoneCurveLut([
      [0, 18],
      [64, 60],
      [128, 134],
      [192, 200],
      [255, 240],
    ]);
    expect(lut[0]).toBe(18);
    expect(lut[255]).toBe(240);
    for (let i = 1; i < 256; i++) {
      expect(lut[i]).toBeGreaterThanOrEqual(lut[i - 1]);
    }
    const path = buildCurveSvgPath(normalized, 240, 240);
    expect(path.startsWith("M0.00,")).toBe(true);
  });
});

describe("CurveEditor Component", () => {
  it("switches channels, adjusts point with keyboard, deletes interior point, and resets channel", () => {
    const onChange = vi.fn();
    const initialCurves = {
      luma: [
        [0, 12],
        [128, 136],
        [255, 248],
      ] as [number, number][],
      red: [
        [0, 0],
        [255, 255],
      ] as [number, number][],
      green: [
        [0, 0],
        [255, 255],
      ] as [number, number][],
      blue: [
        [0, 0],
        [255, 255],
      ] as [number, number][],
    };

    render(<CurveEditor curves={initialCurves} onChange={onChange} />);

    const midPoint = screen.getByTestId("curve-point-1");
    fireEvent.focus(midPoint);
    expect(screen.getByTestId("curve-coords")).toHaveTextContent(
      "Masuk 128 Keluar 136"
    );

    fireEvent.keyDown(midPoint, { key: "ArrowUp", shiftKey: true });
    expect(onChange).toHaveBeenLastCalledWith("luma", [
      [0, 12],
      [128, 146],
      [255, 248],
    ]);

    fireEvent.doubleClick(midPoint);
    expect(onChange).toHaveBeenLastCalledWith("luma", [
      [0, 12],
      [255, 248],
    ]);

    fireEvent.click(screen.getByRole("tab", { name: "R" }));
    fireEvent.click(screen.getByRole("button", { name: /Reset kurva/i }));
    expect(onChange).toHaveBeenLastCalledWith("red", [
      [0, 0],
      [255, 255],
    ]);
  });
});

describe("ColorGradingWheel Component", () => {
  it("supports keyboard nudges and reset for hue and saturation", () => {
    const onChange = vi.fn();
    render(
      <ColorGradingWheel
        zoneLabel="Bayangan"
        hue={210}
        sat={20}
        onChange={onChange}
      />
    );

    expect(screen.getByTestId("color-grading-readout")).toHaveTextContent(
      "H 210° S 20%"
    );

    const wheel = screen.getByTestId("color-grading-wheel");
    fireEvent.keyDown(wheel, { key: "ArrowRight", shiftKey: true });
    expect(onChange).toHaveBeenLastCalledWith(225, 20);

    fireEvent.keyDown(wheel, { key: "ArrowUp" });
    expect(onChange).toHaveBeenLastCalledWith(210, 25);

    fireEvent.doubleClick(wheel);
    expect(onChange).toHaveBeenLastCalledWith(0, 0);
  });
});

describe("InspectorPanel Component", () => {
  it("disables controls calmly when no image is loaded", () => {
    const recipe = createDefaultRecipe();
    render(
      <InspectorPanel
        recipe={recipe}
        histogram={null}
        hasImage={false}
        onChangeRecipe={vi.fn()}
        onResetRecipe={vi.fn()}
      />
    );

    expect(
      screen.getByText("Muat foto referensi untuk menyetel parameter.")
    ).toBeInTheDocument();
    expect(screen.getByLabelText("Intensitas")).toBeDisabled();
    expect(screen.getByLabelText("Exposure")).toBeDisabled();
    expect(screen.getByRole("button", { name: /Reset ke Awal/i })).toBeDisabled();
  });

  it("supports inline numeric editing, RAW-Safe WB lock, single-row 8-swatch HSL, and ColorGradingWheel", () => {
    let current: PresetRecipe = createDefaultRecipe({
      rawSafeWb: true,
      skinGuard: true,
      lockExposure: true,
    });
    const onChange = vi.fn((next: PresetRecipe) => {
      current = next;
    });
    const onReset = vi.fn();

    const { rerender } = render(
      <InspectorPanel
        recipe={current}
        histogram={null}
        hasImage
        onChangeRecipe={onChange}
        onResetRecipe={onReset}
      />
    );

    expect(screen.getByLabelText("Exposure")).not.toBeDisabled();
    expect(screen.getByLabelText("Suhu")).toBeDisabled();
    expect(screen.getByLabelText("Tint")).toBeDisabled();
    expect(screen.getByText("RAW-Safe WB aktif")).toBeInTheDocument();

    // Click-to-type inline numeric edit on Intensitas readout
    fireEvent.click(
      screen.getByRole("button", { name: /Ubah nilai Intensitas/i })
    );
    const inlineInput = screen.getByLabelText("Ketik nilai Intensitas");
    fireEvent.change(inlineInput, { target: { value: "145" } });
    fireEvent.keyDown(inlineInput, { key: "Enter" });
    expect(current.amount).toBe(145);

    rerender(
      <InspectorPanel
        recipe={current}
        histogram={null}
        hasImage
        onChangeRecipe={onChange}
        onResetRecipe={onReset}
      />
    );
    expect(screen.getByTestId("modified-param-count")).toHaveTextContent(
      "1 diubah"
    );

    fireEvent.doubleClick(screen.getByLabelText("Intensitas"));
    expect(current.amount).toBe(100);

    // Single-row 8-swatch HSL strip + active channel bar
    fireEvent.click(screen.getByRole("button", { name: /HSL 8 Kanal/i }));
    expect(screen.getByTestId("hsl-active-channel")).toHaveTextContent("Oranye");
    expect(
      screen.getByText("Skin Guard aktif: Hue -12..+12, Saturasi -20..+18")
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Magenta" }));
    expect(screen.getByTestId("hsl-active-channel")).toHaveTextContent("Magenta");

    // Color Grading includes interactive 3-way wheel
    fireEvent.click(screen.getByRole("button", { name: /Color Grading/i }));
    expect(screen.getByTestId("color-grading-wheel")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Bayangan" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Midtone" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Highlight" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Reset ke Awal/i }));
    expect(onReset).toHaveBeenCalledTimes(1);
  });
});

describe("ExportDialog Component", () => {
  it("renders native dialog with closedby=any, switches LUT sizes, and triggers export actions", () => {
    const recipe = createDefaultRecipe({ name: "Kodak Portra Warm" });
    let cubeSize: CubeSize = 33;
    const onClose = vi.fn();
    const onChangeCubeSize = vi.fn((next: CubeSize) => {
      cubeSize = next;
    });
    const onExportXmp = vi.fn();
    const onExportCube = vi.fn();
    const onExportBundle = vi.fn();
    const onInstall = vi.fn();

    const { rerender } = render(
      <ExportDialog
        open
        recipe={recipe}
        cubeSize={cubeSize}
        isBusy={false}
        feedback={null}
        lightroomDetected
        onClose={onClose}
        onUpdateRecipeMeta={vi.fn()}
        onChangeCubeSize={onChangeCubeSize}
        onExportXmp={onExportXmp}
        onExportCube={onExportCube}
        onExportBundle={onExportBundle}
        onExportPreviewPng={vi.fn()}
        onSaveRecipeJson={vi.fn()}
        onLoadRecipeJson={vi.fn()}
        onInstallToLightroom={onInstall}
        onOpenFolder={vi.fn()}
      />
    );

    const dialog = document.querySelector("dialog");
    expect(dialog).not.toBeNull();
    expect(dialog?.getAttribute("closedby")).toBe("any");
    expect(dialog?.hasAttribute("role")).toBe(false);
    expect(dialog?.hasAttribute("aria-modal")).toBe(false);

    expect(
      within(dialog as HTMLElement).getByTestId("cube-size-points")
    ).toHaveTextContent("35.937 titik warna");

    fireEvent.click(
      within(dialog as HTMLElement).getByRole("button", { name: "65" })
    );
    expect(onChangeCubeSize).toHaveBeenCalledWith(65);

    rerender(
      <ExportDialog
        open
        recipe={recipe}
        cubeSize={65}
        isBusy={false}
        feedback={null}
        lightroomDetected
        onClose={onClose}
        onUpdateRecipeMeta={vi.fn()}
        onChangeCubeSize={onChangeCubeSize}
        onExportXmp={onExportXmp}
        onExportCube={onExportCube}
        onExportBundle={onExportBundle}
        onExportPreviewPng={vi.fn()}
        onSaveRecipeJson={vi.fn()}
        onLoadRecipeJson={vi.fn()}
        onInstallToLightroom={onInstall}
        onOpenFolder={vi.fn()}
      />
    );
    expect(screen.getByTestId("cube-size-points")).toHaveTextContent(
      "274.625 titik warna"
    );

    fireEvent.click(screen.getByRole("button", { name: /Ekspor \.xmp/i }));
    fireEvent.click(screen.getByRole("button", { name: /Ekspor \.cube/i }));
    fireEvent.click(screen.getByRole("button", { name: /Ekspor Paket/i }));
    fireEvent.click(screen.getByRole("button", { name: /Pasang ke Lightroom/i }));

    expect(onExportXmp).toHaveBeenCalledTimes(1);
    expect(onExportCube).toHaveBeenCalledTimes(1);
    expect(onExportBundle).toHaveBeenCalledTimes(1);
    expect(onInstall).toHaveBeenCalledTimes(1);

    fireEvent(dialog as HTMLElement, new Event("close"));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

describe("App Shell, Theme Toggle, Responsive Reflow, and Copy Hygiene", () => {
  it("toggles Dark/Light theme, toggles switches at desktop width, and renders zero em/en-dashes", async () => {
    Object.defineProperty(window, "innerWidth", {
      writable: true,
      configurable: true,
      value: 1440,
    });
    let container!: HTMLElement;
    await act(async () => {
      const rendered = render(<App />);
      container = rendered.container;
      await Promise.resolve();
    });

    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(
      screen.getByRole("heading", { level: 1, name: "MalingWarna" })
    ).toBeInTheDocument();
    expect(screen.getByText("Belum ada riwayat preset")).toBeInTheDocument();
    expect(screen.getByText("Samakan kecerahan referensi")).toBeInTheDocument();
    expect(screen.getByText("Tahan lihat asli")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ekspor" })).toBeDisabled();

    const themeBtn = screen.getByRole("button", {
      name: /Ganti ke tema terang/i,
    });
    await act(async () => {
      fireEvent.click(themeBtn);
      await Promise.resolve();
    });
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    expect(
      screen.getByRole("button", { name: /Ganti ke tema gelap/i })
    ).toBeInTheDocument();

    const skinSwitch = screen.getByRole("switch", { name: "Skin Guard" });
    expect(skinSwitch).toHaveAttribute("aria-checked", "true");
    fireEvent.click(skinSwitch);
    expect(skinSwitch).toHaveAttribute("aria-checked", "false");

    const visibleText = container.textContent ?? "";
    expect(visibleText).not.toMatch(/[\u2013\u2014]/);
  });

  it("switches to source drawer at 1024px and bottom tab bar at 768px", async () => {
    Object.defineProperty(window, "innerWidth", {
      writable: true,
      configurable: true,
      value: 1024,
    });
    await act(async () => {
      render(<App />);
      await Promise.resolve();
    });

    const drawerBtn = screen.getByRole("button", {
      name: /Buka panel sumber foto/i,
    });
    expect(drawerBtn).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(drawerBtn);
    expect(drawerBtn).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Belum ada riwayat preset")).toBeInTheDocument();

    await act(async () => {
      Object.defineProperty(window, "innerWidth", {
        writable: true,
        configurable: true,
        value: 768,
      });
      window.dispatchEvent(new Event("resize"));
      await Promise.resolve();
    });

    const bottomNav = screen.getByTestId("compact-bottom-nav");
    expect(bottomNav).toBeInTheDocument();
    fireEvent.click(within(bottomNav).getByRole("button", { name: "Inspektor" }));
    expect(
      screen.getByText("Muat foto referensi untuk menyetel parameter.")
    ).toBeInTheDocument();
  });
});

function buildMockMwf1Buffer(width: number, height: number, rVal = 204): ArrayBuffer {
  const pixelBytes = width * height * 4;
  const buf = new ArrayBuffer(MWF1_HEADER_BYTES + pixelBytes);
  const view = new DataView(buf);
  view.setUint8(0, 0x4d);
  view.setUint8(1, 0x57);
  view.setUint8(2, 0x46);
  view.setUint8(3, 0x31);
  view.setUint32(4, width, true);
  view.setUint32(8, height, true);
  view.setUint32(12, width * height, true);
  view.setUint32(16 + rVal * 4, width * height, true);
  view.setUint32(1040 + 50 * 4, width * height, true);
  view.setUint32(2064 + 25 * 4, width * height, true);
  view.setUint32(3088 + 80 * 4, width * height, true);
  const rgba = new Uint8ClampedArray(buf, MWF1_HEADER_BYTES, pixelBytes);
  for (let i = 0; i < pixelBytes; i += 4) {
    rgba[i] = rVal;
    rgba[i + 1] = 50;
    rgba[i + 2] = 25;
    rgba[i + 3] = 255;
  }
  return buf;
}

describe("MWF1 Zero-Encode Binary IPC, Proxy Feedback, and Single-Flight Scheduler", () => {
  it("parses MWF1 frames from ArrayBuffer, offset Uint8Array, and number[] fallback, handles empty buffers, and rejects bad data", () => {
    const buf = buildMockMwf1Buffer(2, 2, 204);
    const frame = parseMwf1Packet(buf, "fast");
    expect(frame).not.toBeNull();
    expect(frame?.width).toBe(2);
    expect(frame?.height).toBe(2);
    expect(frame?.quality).toBe("fast");
    expect(frame?.rgba.buffer).toBe(buf);
    expect(frame?.rgba.byteOffset).toBe(MWF1_HEADER_BYTES);
    expect(Array.from(frame?.rgba.slice(0, 4) ?? [])).toEqual([204, 50, 25, 255]);
    expect(frame?.histogram.totalPixels).toBe(4);
    expect(frame?.histogram.r[204]).toBe(4);
    expect(frame?.histogram.g[50]).toBe(4);
    expect(frame?.histogram.b[25]).toBe(4);
    expect(frame?.histogram.luma[80]).toBe(4);

    // Non-zero byteOffset Uint8Array view remains zero-copy
    const padBytes = 16;
    const padded = new Uint8Array(padBytes + buf.byteLength);
    padded.set(new Uint8Array(buf), padBytes);
    const viewSlice = new Uint8Array(padded.buffer, padBytes, buf.byteLength);
    const fromView = parseMwf1Packet(viewSlice, "sharp");
    expect(fromView).not.toBeNull();
    expect(fromView?.rgba.buffer).toBe(padded.buffer);
    expect(fromView?.rgba.byteOffset).toBe(padBytes + MWF1_HEADER_BYTES);
    expect(Array.from(fromView?.rgba.slice(0, 4) ?? [])).toEqual([204, 50, 25, 255]);
    expect(fromView?.histogram.r[204]).toBe(4);

    // Plain JS number[] fallback (Tauri postMessage transport) parses cleanly
    const plainBytes = Array.from(new Uint8Array(buf));
    const fromArray = parseMwf1Packet(plainBytes, "fast");
    expect(fromArray).not.toBeNull();
    expect(fromArray?.width).toBe(2);
    expect(fromArray?.height).toBe(2);
    expect(Array.from(fromArray?.rgba.slice(0, 4) ?? [])).toEqual([204, 50, 25, 255]);
    expect(fromArray?.histogram.totalPixels).toBe(4);
    expect(fromArray?.histogram.luma[80]).toBe(4);

    // Empty ArrayBuffer and empty number[] signal superseded render ticket
    expect(parseMwf1Packet(new ArrayBuffer(0), "fast")).toBeNull();
    expect(parseMwf1Packet([], "fast")).toBeNull();

    // Truncated packet and invalid magic throw cleanly
    expect(() => parseMwf1Packet(new Uint8Array(12), "sharp")).toThrow(/MWF1/i);
    const bad = new Uint8Array(MWF1_HEADER_BYTES + 4);
    bad.set([0x50, 0x4e, 0x47, 0x21], 0);
    expect(() => parseMwf1Packet(bad, "sharp")).toThrow(/MWF1/i);
  });

  it("uploads dropped/pasted bytes as raw Uint8Array with headers in Tauri runtime", async () => {
    window.__TAURI_INTERNALS__ = {};
    const mockInvoke = vi.mocked(invoke);
    const recipe = createDefaultRecipe();
    mockInvoke.mockResolvedValueOnce({
      meta: {
        fileName: "sample.jpg",
        sourcePath: null,
        format: "JPG",
        isRaw: false,
        originalWidth: 6000,
        originalHeight: 4000,
        previewWidth: 1080,
        previewHeight: 720,
      },
      recipe,
      histogram: {
        r: new Array(256).fill(0),
        g: new Array(256).fill(0),
        b: new Array(256).fill(0),
        luma: new Array(256).fill(0),
        totalPixels: 1,
      },
    });

    const bytes = new Uint8Array([0xff, 0xd8, 0xff, 0xe0]);
    const file = new File([bytes], "foto malam.jpg", { type: "image/jpeg" });
    Object.defineProperty(file, "arrayBuffer", {
      value: () => Promise.resolve(bytes.buffer.slice(0)),
    });

    await ipcLoadReferenceBytes(file, {
      name: "Malam",
      group: "Malingwarna",
      skinGuard: true,
      rawSafeWb: true,
      lockExposure: false,
    });

    expect(mockInvoke).toHaveBeenCalledTimes(1);
    const [cmd, body, opts] = mockInvoke.mock.calls[0];
    expect(cmd).toBe("load_reference_raw_bytes");
    expect(body).toBeInstanceOf(Uint8Array);
    expect(Array.from(body as Uint8Array)).toEqual([0xff, 0xd8, 0xff, 0xe0]);
    expect((opts as { headers: Record<string, string> }).headers["x-mw-mime"]).toBe(
      "image/jpeg"
    );
    expect(
      (opts as { headers: Record<string, string> }).headers["x-mw-filename"]
    ).toBe(encodeURIComponent("foto malam.jpg"));
  });

  it("formats honest proxy metadata and renders loading/proxy labels in SourceDock", () => {
    const bigMeta: LoadedImageMeta = {
      fileName: "DSC01234.ARW",
      sourcePath: "C:\\foto\\DSC01234.ARW",
      format: "ARW",
      isRaw: true,
      originalWidth: 6000,
      originalHeight: 4000,
      previewWidth: 1080,
      previewHeight: 720,
    };
    const smallMeta: LoadedImageMeta = {
      fileName: "small.png",
      sourcePath: null,
      format: "PNG",
      isRaw: false,
      originalWidth: 640,
      originalHeight: 480,
      previewWidth: 640,
      previewHeight: 480,
    };

    expect(formatProxyMeta(bigMeta)).toBe("Proxy 720/1080px");
    expect(formatProxyMeta(smallMeta)).toBeNull();

    render(
      <SourceDock
        referenceMeta={bigMeta}
        referenceThumbUrl="blob:mock-ref"
        targetMeta={smallMeta}
        targetThumbUrl="blob:mock-target"
        skinGuard
        rawSafeWb
        lockExposure={false}
        isAnalyzing
        loadingMessage="Membuat pratinjau ringan..."
        errorMessage={null}
        history={[]}
        onPickReference={vi.fn()}
        onDropReferenceFile={vi.fn()}
        onPickTarget={vi.fn()}
        onDropTargetFile={vi.fn()}
        onClearTarget={vi.fn()}
        onToggleSkinGuard={vi.fn()}
        onToggleRawSafeWb={vi.fn()}
        onToggleLockExposure={vi.fn()}
        onReanalyze={vi.fn()}
        onLoadHistory={vi.fn()}
      />
    );

    expect(screen.getByText("Membuat pratinjau ringan...")).toBeInTheDocument();
    expect(screen.getByTestId("reference-proxy-meta")).toHaveTextContent(
      "Proxy 720/1080px"
    );
    expect(screen.queryByTestId("target-proxy-meta")).not.toBeInTheDocument();
  });

  it("coalesces rapid slider edits into single-flight fast renders followed by 120ms sharp refine", async () => {
    vi.useFakeTimers();
    window.__TAURI_INTERNALS__ = {};
    Object.defineProperty(window, "innerWidth", {
      writable: true,
      configurable: true,
      value: 1440,
    });

    const origCreateObjectURL = URL.createObjectURL;
    const origRevokeObjectURL = URL.revokeObjectURL;
    URL.createObjectURL = vi.fn(() => "blob:mock-jpeg");
    URL.revokeObjectURL = vi.fn();

    try {

    const mockInvoke = vi.mocked(invoke);
    const loadedRecipe = createDefaultRecipe();
    let inFlightRenders = 0;
    let maxConcurrentRenders = 0;
    const renderLog: Array<{ quality: string; contrast: number }> = [];
    const pendingResolvers: Array<() => void> = [];

    mockInvoke.mockImplementation((cmd, args) => {
      if (cmd === "get_history") {
        return Promise.resolve({
          settings: {
            theme: "dark",
            defaultGroup: "Malingwarna",
            lastExportDir: null,
            defaultCubeSize: 33,
            defaultSkinGuard: true,
            defaultRawSafeWb: true,
            defaultLockExposure: false,
          },
          history: [],
          lightroomDir: null,
          lightroomDetected: false,
        });
      }
      if (cmd === "pick_image_file") {
        return Promise.resolve("C:\\foto\\ref.jpg");
      }
      if (cmd === "load_reference_image") {
        return Promise.resolve({
          meta: {
            fileName: "ref.jpg",
            sourcePath: "C:\\foto\\ref.jpg",
            format: "JPG",
            isRaw: false,
            originalWidth: 4000,
            originalHeight: 2667,
            previewWidth: 1080,
            previewHeight: 720,
          },
          recipe: loadedRecipe,
          histogram: {
            r: new Array(256).fill(1),
            g: new Array(256).fill(1),
            b: new Array(256).fill(1),
            luma: new Array(256).fill(1),
            totalPixels: 256,
          },
        });
      }
      if (
        cmd === "get_original_preview" ||
        cmd === "get_reference_preview" ||
        cmd === "get_reference_thumb"
      ) {
        return Promise.resolve(new Uint8Array([0xff, 0xd8, 0xff, 0xd9]).buffer);
      }
      if (cmd === "render_preview") {
        const payload = args as { recipe: PresetRecipe; quality: string };
        inFlightRenders += 1;
        maxConcurrentRenders = Math.max(maxConcurrentRenders, inFlightRenders);
        renderLog.push({
          quality: payload.quality,
          contrast: payload.recipe.basic.contrast,
        });
        return new Promise<ArrayBuffer>((resolve) => {
          pendingResolvers.push(() => {
            inFlightRenders -= 1;
            resolve(buildMockMwf1Buffer(2, 2));
          });
        });
      }
      return Promise.reject(new Error(`Unexpected invoke: ${cmd}`));
    });

    await act(async () => {
      render(<App />);
      await Promise.resolve();
    });

    await act(async () => {
      fireEvent.click(
        screen.getByRole("button", { name: "Pilih Foto Referensi" })
      );
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    // Initial load triggers a single sharp render + JPEG thumb fetch
    expect(renderLog).toEqual([{ quality: "sharp", contrast: 0 }]);
    expect(
      mockInvoke.mock.calls.some(([c]) => c === "get_reference_thumb")
    ).toBe(true);
    expect(
      mockInvoke.mock.calls.some(([c]) => c === "get_preview_histogram")
    ).toBe(false);

    await act(async () => {
      pendingResolvers.shift()?.();
      await Promise.resolve();
    });

    // Rapid slider burst while first fast render is in flight must coalesce
    const contrastSlider = screen.getByLabelText("Kontras");
    await act(async () => {
      fireEvent.change(contrastSlider, { target: { value: "10" } });
      fireEvent.change(contrastSlider, { target: { value: "20" } });
      fireEvent.change(contrastSlider, { target: { value: "35" } });
      await Promise.resolve();
    });

    expect(maxConcurrentRenders).toBe(1);
    expect(renderLog).toEqual([
      { quality: "sharp", contrast: 0 },
      { quality: "fast", contrast: 10 },
    ]);

    // Resolving the in-flight fast render immediately drains only the latest coalesced value (35)
    await act(async () => {
      pendingResolvers.shift()?.();
      await Promise.resolve();
    });

    expect(renderLog).toEqual([
      { quality: "sharp", contrast: 0 },
      { quality: "fast", contrast: 10 },
      { quality: "fast", contrast: 35 },
    ]);

    await act(async () => {
      pendingResolvers.shift()?.();
      await Promise.resolve();
    });

    // 120ms after settling, automatic sharp refine pass fires
    await act(async () => {
      vi.advanceTimersByTime(125);
      await Promise.resolve();
    });

    expect(renderLog).toEqual([
      { quality: "sharp", contrast: 0 },
      { quality: "fast", contrast: 10 },
      { quality: "fast", contrast: 35 },
      { quality: "sharp", contrast: 35 },
    ]);
    expect(maxConcurrentRenders).toBe(1);

    await act(async () => {
      pendingResolvers.shift()?.();
      await Promise.resolve();
    });

    // Editing preset name must NOT trigger any pixel re-render
    const nameInput = screen.getByLabelText("Nama preset");
    await act(async () => {
      fireEvent.change(nameInput, { target: { value: "Preset Senja" } });
      vi.advanceTimersByTime(200);
      await Promise.resolve();
    });
    expect(renderLog).toHaveLength(4);
    } finally {
      cleanup();
      URL.createObjectURL = origCreateObjectURL;
      URL.revokeObjectURL = origRevokeObjectURL;
    }
  });

  it("surfaces render_preview errors visibly instead of swallowing them and clears error on next valid frame", async () => {
    window.__TAURI_INTERNALS__ = {};
    Object.defineProperty(window, "innerWidth", {
      writable: true,
      configurable: true,
      value: 1440,
    });

    const origCreateObjectURL = URL.createObjectURL;
    const origRevokeObjectURL = URL.revokeObjectURL;
    URL.createObjectURL = vi.fn(() => "blob:mock-jpeg");
    URL.revokeObjectURL = vi.fn();
    const consoleErrorSpy = vi
      .spyOn(console, "error")
      .mockImplementation(() => {});

    try {
      const mockInvoke = vi.mocked(invoke);
      let renderAttempt = 0;

      mockInvoke.mockImplementation((cmd) => {
        if (cmd === "get_history") {
          return Promise.resolve({
            settings: {
              theme: "dark",
              defaultGroup: "Malingwarna",
              lastExportDir: null,
              defaultCubeSize: 33,
              defaultSkinGuard: true,
              defaultRawSafeWb: true,
              defaultLockExposure: false,
            },
            history: [],
            lightroomDir: null,
            lightroomDetected: false,
          });
        }
        if (cmd === "pick_image_file") {
          return Promise.resolve("C:\\foto\\ref.jpg");
        }
        if (cmd === "load_reference_image") {
          return Promise.resolve({
            meta: {
              fileName: "ref.jpg",
              sourcePath: "C:\\foto\\ref.jpg",
              format: "JPG",
              isRaw: false,
              originalWidth: 1600,
              originalHeight: 1067,
              previewWidth: 1080,
              previewHeight: 720,
            },
            recipe: createDefaultRecipe(),
            histogram: {
              r: new Array(256).fill(1),
              g: new Array(256).fill(1),
              b: new Array(256).fill(1),
              luma: new Array(256).fill(1),
              totalPixels: 256,
            },
          });
        }
        if (
          cmd === "get_original_preview" ||
          cmd === "get_reference_preview" ||
          cmd === "get_reference_thumb"
        ) {
          return Promise.resolve(new Uint8Array([0xff, 0xd8, 0xff, 0xd9]).buffer);
        }
        if (cmd === "render_preview") {
          renderAttempt += 1;
          if (renderAttempt === 1) {
            return Promise.reject(
              new Error("Render gagal karena paket pratinjau rusak.")
            );
          }
          return Promise.resolve(buildMockMwf1Buffer(2, 2));
        }
        return Promise.reject(new Error(`Unexpected invoke: ${cmd}`));
      });

      await act(async () => {
        render(<App />);
        await Promise.resolve();
      });

      await act(async () => {
        fireEvent.click(
          screen.getByRole("button", { name: "Pilih Foto Referensi" })
        );
        await Promise.resolve();
        await Promise.resolve();
        await Promise.resolve();
        await Promise.resolve();
      });

      const alert = screen.getByRole("alert");
      expect(alert).toHaveTextContent(
        "Render gagal karena paket pratinjau rusak."
      );
      expect(consoleErrorSpy).toHaveBeenCalledTimes(1);

      await act(async () => {
        fireEvent.change(screen.getByLabelText("Kontras"), {
          target: { value: "15" },
        });
        await Promise.resolve();
        await Promise.resolve();
      });

      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    } finally {
      cleanup();
      consoleErrorSpy.mockRestore();
      URL.createObjectURL = origCreateObjectURL;
      URL.revokeObjectURL = origRevokeObjectURL;
    }
  });
});
