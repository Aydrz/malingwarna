import { buildMonotoneCurveLut, clampNumber } from "./curveMath";
import { createDefaultRecipe, enforceRecipeGuards } from "./defaults";
import type {
  AnalyzeOptions,
  HistogramData,
  ImageLoadResponse,
  LoadedImageMeta,
  PresetRecipe,
  PreviewFrame,
  RenderQuality,
} from "./types";

interface DecodedRaster {
  width: number;
  height: number;
  rgba: Uint8ClampedArray<ArrayBuffer>;
}

interface DecodedCanvasImage {
  meta: LoadedImageMeta;
  preview: DecodedRaster;
  fastPreview: DecodedRaster;
  previewUrl: string;
  thumbUrl: string;
}

const HSL_BANDS = [
  { key: "red", center: 0, width: 35 },
  { key: "orange", center: 30, width: 30 },
  { key: "yellow", center: 60, width: 35 },
  { key: "green", center: 120, width: 55 },
  { key: "aqua", center: 180, width: 45 },
  { key: "blue", center: 225, width: 45 },
  { key: "purple", center: 275, width: 45 },
  { key: "magenta", center: 320, width: 40 },
] as const;

let refImage: DecodedCanvasImage | null = null;
let targetImage: DecodedCanvasImage | null = null;

function circularDist(h1: number, h2: number): number {
  return Math.abs(((h1 - h2 + 540) % 360) - 180);
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) * 0.5;
  const d = max - min;
  if (d === 0) return [0, 0, l];
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === r) {
    h = ((g - b) / d + (g < b ? 6 : 0)) * 60;
  } else if (max === g) {
    h = ((b - r) / d + 2) * 60;
  } else {
    h = ((r - g) / d + 4) * 60;
  }
  return [(h + 360) % 360, s, l];
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const hn = (((h % 360) + 360) % 360) / 360;
  const sn = clampNumber(s, 0, 1);
  const ln = clampNumber(l, 0, 1);
  if (sn === 0) return [ln, ln, ln];
  const q = ln < 0.5 ? ln * (1 + sn) : ln + sn - ln * sn;
  const p = 2 * ln - q;
  const hue2rgb = (t: number) => {
    let tn = t;
    if (tn < 0) tn += 1;
    if (tn > 1) tn -= 1;
    if (tn < 1 / 6) return p + (q - p) * 6 * tn;
    if (tn < 1 / 2) return q;
    if (tn < 2 / 3) return p + (q - p) * (2 / 3 - tn) * 6;
    return p;
  };
  return [
    clampNumber(hue2rgb(hn + 1 / 3), 0, 1),
    clampNumber(hue2rgb(hn), 0, 1),
    clampNumber(hue2rgb(hn - 1 / 3), 0, 1),
  ];
}

export function computeHistogramFromRgba(rgba: Uint8ClampedArray): HistogramData {
  const r = new Array<number>(256).fill(0);
  const g = new Array<number>(256).fill(0);
  const b = new Array<number>(256).fill(0);
  const luma = new Array<number>(256).fill(0);
  const totalPixels = Math.floor(rgba.length / 4);

  for (let i = 0; i < rgba.length; i += 4) {
    const rv = rgba[i];
    const gv = rgba[i + 1];
    const bv = rgba[i + 2];
    const lv = Math.round(0.2126 * rv + 0.7152 * gv + 0.0722 * bv);
    r[rv]++;
    g[gv]++;
    b[bv]++;
    luma[lv < 0 ? 0 : lv > 255 ? 255 : lv]++;
  }

  return { r, g, b, luma, totalPixels };
}

function analyzeCanvasRecipe(
  ref: DecodedCanvasImage,
  target: DecodedCanvasImage | null,
  options: AnalyzeOptions
): PresetRecipe {
  const refRgba = ref.fastPreview.rgba;
  const hist = computeHistogramFromRgba(refRgba);
  let acc = 0;
  let p01 = 0;
  let p50 = 128;
  let p99 = 255;
  const total = Math.max(1, hist.totalPixels);
  for (let i = 0; i < 256; i++) {
    acc += hist.luma[i];
    if (p01 === 0 && acc >= total * 0.01) p01 = i;
    if (acc >= total * 0.5 && p50 === 128) p50 = i;
    if (acc >= total * 0.99) {
      p99 = i;
      break;
    }
  }

  let rSum = 0;
  let gSum = 0;
  let bSum = 0;
  let satSum = 0;
  const step = Math.max(1, Math.floor(total / 16000));
  let sampled = 0;
  for (let idx = 0; idx < total; idx += step) {
    const o = idx * 4;
    const rn = refRgba[o] / 255;
    const gn = refRgba[o + 1] / 255;
    const bn = refRgba[o + 2] / 255;
    rSum += rn;
    gSum += gn;
    bSum += bn;
    const [, s] = rgbToHsl(rn, gn, bn);
    satSum += s;
    sampled++;
  }
  const n = Math.max(1, sampled);
  const warmth = ((rSum - bSum) / n) * 100;
  const tint = ((0.5 * (rSum + bSum) - gSum) / n) * 100;
  const meanSat = satSum / n;

  const targetOffset = target ? -4 : 0;
  const blackLift = Math.round(clampNumber(p01 * 0.6, 0, 26));
  const whiteRoll = Math.round(clampNumber((255 - p99) * 0.5, 0, 24));
  const contrast = Math.round(clampNumber((p99 - p01 - 195) * 0.28 + targetOffset, -28, 32));
  const satDelta = Math.round(clampNumber((meanSat - 0.34) * 75, -35, 28));

  const recipe = createDefaultRecipe({
    name: options.name || "Preset Malingwarna",
    group: options.group || "Malingwarna",
    skinGuard: options.skinGuard,
    rawSafeWb: options.rawSafeWb,
    lockExposure: options.lockExposure,
    basic: {
      exposure: options.lockExposure
        ? Number(clampNumber((p50 - 128) / 95, -1.2, 1.2).toFixed(2))
        : 0,
      tempDelta: options.rawSafeWb
        ? 0
        : Math.round(clampNumber(warmth * 0.35, -16, 16)),
      tintDelta: options.rawSafeWb
        ? 0
        : Math.round(clampNumber(tint * 0.3, -12, 12)),
      contrast,
      highlights: Math.round(clampNumber(-whiteRoll * 0.6, -36, 18)),
      shadows: Math.round(clampNumber(blackLift * 0.45, -18, 26)),
      whites: Math.round(clampNumber(-whiteRoll * 0.35, -24, 16)),
      blacks: Math.round(clampNumber(blackLift * 0.25, -20, 12)),
    },
    presence: {
      texture: 0,
      clarity: 4,
      dehaze: 0,
      vibrance: Math.round(clampNumber(-satDelta * 0.25, -15, 20)),
      saturation: satDelta,
    },
    toneCurve: {
      luma: [
        [0, blackLift],
        [64, Math.max(blackLift + 8, Math.round(64 - contrast * 0.16))],
        [128, Math.round(clampNumber(128 + (p50 - 128) * 0.08, 108, 148))],
        [192, Math.min(255 - whiteRoll - 8, Math.round(192 + contrast * 0.14))],
        [255, 255 - whiteRoll],
      ],
      red: [
        [0, 0],
        [64, warmth > 2 ? 66 : 62],
        [128, 128],
        [192, warmth > 2 ? 194 : 190],
        [255, 255],
      ],
      green: [
        [0, 0],
        [255, 255],
      ],
      blue: [
        [0, 0],
        [64, warmth > 2 ? 60 : 68],
        [128, 128],
        [192, warmth > 2 ? 188 : 196],
        [255, 255],
      ],
    },
    hsl: {
      red: { hue: 0, sat: 4, lum: 0 },
      orange: { hue: warmth > 0 ? 4 : -4, sat: 6, lum: 2 },
      yellow: { hue: -6, sat: -10, lum: 4 },
      green: { hue: -14, sat: -18, lum: -4 },
      aqua: { hue: 6, sat: 8, lum: 0 },
      blue: { hue: -8, sat: 10, lum: -6 },
      purple: { hue: 0, sat: -6, lum: 0 },
      magenta: { hue: 0, sat: -4, lum: 0 },
    },
    colorGrading: {
      shadowHue: warmth >= 0 ? 208 : 225,
      shadowSat: 14,
      shadowLum: -2,
      midtoneHue: 36,
      midtoneSat: 6,
      midtoneLum: 0,
      highlightHue: 42,
      highlightSat: 12,
      highlightLum: 2,
      blending: 75,
      balance: 0,
    },
  });

  return enforceRecipeGuards(recipe);
}

async function decodeFileToCanvas(file: File): Promise<DecodedCanvasImage> {
  const ext = file.name.split(".").pop()?.toUpperCase() || "PNG";
  const rawExts = new Set([
    "ARW",
    "CR2",
    "CR3",
    "NEF",
    "DNG",
    "RAF",
    "ORF",
    "RW2",
    "PEF",
    "SRW",
  ]);
  if (rawExts.has(ext)) {
    throw new Error(
      "Ekstraksi file RAW kamera memerlukan aplikasi desktop MalingWarna.exe. Pada pratinjau browser, gunakan JPG, PNG, atau WEBP."
    );
  }

  const bitmapUrl = URL.createObjectURL(file);
  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () =>
        reject(
          new Error(
            "Format berkas ini tidak didukung. Pilih foto JPG, PNG, atau WEBP."
          )
        );
      el.src = bitmapUrl;
    });

    const renderScaledCanvas = (
      source: HTMLImageElement | HTMLCanvasElement,
      srcW: number,
      srcH: number,
      maxDim: number
    ): { canvas: HTMLCanvasElement; raster: DecodedRaster } => {
      const scale = Math.min(1, maxDim / Math.max(srcW, srcH));
      const width = Math.max(1, Math.round(srcW * scale));
      const height = Math.max(1, Math.round(srcH * scale));
      const canvas = document.createElement("canvas");
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        throw new Error("Kanvas pratinjau tidak tersedia pada browser ini.");
      }
      ctx.drawImage(source, 0, 0, width, height);
      const imgData = ctx.getImageData(0, 0, width, height);
      const copy = new Uint8ClampedArray(new ArrayBuffer(imgData.data.length));
      copy.set(imgData.data);
      return {
        canvas,
        raster: { width, height, rgba: copy },
      };
    };

    const previewOut = renderScaledCanvas(
      img,
      img.naturalWidth,
      img.naturalHeight,
      1080
    );
    const fastOut =
      Math.max(previewOut.raster.width, previewOut.raster.height) > 720
        ? renderScaledCanvas(
            previewOut.canvas,
            previewOut.raster.width,
            previewOut.raster.height,
            720
          )
        : previewOut;
    const thumbOut =
      Math.max(fastOut.raster.width, fastOut.raster.height) > 320
        ? renderScaledCanvas(
            fastOut.canvas,
            fastOut.raster.width,
            fastOut.raster.height,
            320
          )
        : fastOut;

    return {
      meta: {
        fileName: file.name,
        sourcePath: null,
        format: ext,
        isRaw: false,
        originalWidth: img.naturalWidth,
        originalHeight: img.naturalHeight,
        previewWidth: previewOut.raster.width,
        previewHeight: previewOut.raster.height,
      },
      preview: previewOut.raster,
      fastPreview: fastOut.raster,
      previewUrl: previewOut.canvas.toDataURL("image/jpeg", 0.9),
      thumbUrl: thumbOut.canvas.toDataURL("image/jpeg", 0.82),
    };
  } finally {
    URL.revokeObjectURL(bitmapUrl);
  }
}

export async function browserLoadReferenceFile(
  file: File,
  options: AnalyzeOptions
): Promise<ImageLoadResponse> {
  refImage = await decodeFileToCanvas(file);
  const recipe = analyzeCanvasRecipe(refImage, targetImage, options);
  const active = targetImage ?? refImage;
  const rendered = browserRenderPreviewFrame(recipe, "fast");
  return {
    meta: refImage.meta,
    recipe,
    histogram: rendered?.histogram ?? computeHistogramFromRgba(active.fastPreview.rgba),
    previewUrl: refImage.previewUrl,
  };
}

export async function browserLoadTargetFile(
  file: File,
  options: AnalyzeOptions
): Promise<ImageLoadResponse> {
  targetImage = await decodeFileToCanvas(file);
  const recipe = refImage
    ? analyzeCanvasRecipe(refImage, targetImage, options)
    : createDefaultRecipe({
        name: options.name,
        group: options.group,
        skinGuard: options.skinGuard,
        rawSafeWb: options.rawSafeWb,
        lockExposure: options.lockExposure,
      });
  const rendered = browserRenderPreviewFrame(recipe, "fast");
  return {
    meta: targetImage.meta,
    recipe,
    histogram:
      rendered?.histogram ?? computeHistogramFromRgba(targetImage.fastPreview.rgba),
    previewUrl: targetImage.previewUrl,
  };
}

export function browserClearTarget(options: AnalyzeOptions): PresetRecipe {
  targetImage = null;
  if (!refImage) {
    return createDefaultRecipe({
      name: options.name,
      group: options.group,
      skinGuard: options.skinGuard,
      rawSafeWb: options.rawSafeWb,
      lockExposure: options.lockExposure,
    });
  }
  return analyzeCanvasRecipe(refImage, null, options);
}

export function browserReanalyze(options: AnalyzeOptions): PresetRecipe {
  if (!refImage) {
    return createDefaultRecipe({
      name: options.name,
      group: options.group,
      skinGuard: options.skinGuard,
      rawSafeWb: options.rawSafeWb,
      lockExposure: options.lockExposure,
    });
  }
  return analyzeCanvasRecipe(refImage, targetImage, options);
}

export function browserGetOriginalUrl(): string | null {
  return (targetImage ?? refImage)?.previewUrl ?? null;
}

export function browserGetReferenceUrl(): string | null {
  return refImage?.previewUrl ?? null;
}

export function browserGetReferenceThumbUrl(): string | null {
  return refImage?.thumbUrl ?? null;
}

export function browserGetTargetThumbUrl(): string | null {
  return targetImage?.thumbUrl ?? null;
}

export function browserRenderPreviewFrame(
  recipe: PresetRecipe,
  quality: RenderQuality = "sharp"
): PreviewFrame | null {
  const source = targetImage ?? refImage;
  if (!source) return null;

  const raster = quality === "fast" ? source.fastPreview : source.preview;
  const { width, height, rgba } = raster;
  const out = new Uint8ClampedArray(new ArrayBuffer(rgba.length));
  const lumaLut = buildMonotoneCurveLut(recipe.toneCurve.luma);
  const redLut = buildMonotoneCurveLut(recipe.toneCurve.red);
  const greenLut = buildMonotoneCurveLut(recipe.toneCurve.green);
  const blueLut = buildMonotoneCurveLut(recipe.toneCurve.blue);

  const expMul = Math.pow(2, recipe.basic.exposure);
  const tempShift = recipe.rawSafeWb ? 0 : recipe.basic.tempDelta / 220;
  const tintShift = recipe.rawSafeWb ? 0 : recipe.basic.tintDelta / 260;
  const contrastFactor = 1 + recipe.basic.contrast / 100;
  const highlightsAdj = recipe.basic.highlights / 250;
  const shadowsAdj = recipe.basic.shadows / 250;
  const whitesAdj = recipe.basic.whites / 320;
  const blacksAdj = recipe.basic.blacks / 320;
  const vibAdj = recipe.presence.vibrance / 100;
  const satAdj = recipe.presence.saturation / 100;
  const dehazeAdj = recipe.presence.dehaze / 220;
  const amountFactor = clampNumber(recipe.amount / 100, 0, 2);
  const vigStrength = recipe.effects.vignetteAmount / 120;
  const grainStrength = (recipe.effects.grainAmount / 100) * 0.08;

  const [shR, shG, shB] = hslToRgb(recipe.colorGrading.shadowHue, 1, 0.5);
  const [midR, midG, midB] = hslToRgb(recipe.colorGrading.midtoneHue, 1, 0.5);
  const [hiR, hiG, hiB] = hslToRgb(recipe.colorGrading.highlightHue, 1, 0.5);
  const shAmt = (recipe.colorGrading.shadowSat / 100) * 0.24;
  const midAmt = (recipe.colorGrading.midtoneSat / 100) * 0.16;
  const hiAmt = (recipe.colorGrading.highlightSat / 100) * 0.22;

  const halfW = width * 0.5;
  const halfH = height * 0.5;

  for (let y = 0; y < height; y++) {
    const dy = (y - halfH) / Math.max(1, halfH);
    for (let x = 0; x < width; x++) {
      const idx = (y * width + x) * 4;
      const origR = rgba[idx] / 255;
      const origG = rgba[idx + 1] / 255;
      const origB = rgba[idx + 2] / 255;

      // Keep stage order identical to crates/malingwarna-core/src/processor.rs
      let r = clampNumber(origR * expMul + tempShift + tintShift * 0.5, 0, 1);
      let g = clampNumber(origG * expMul - tintShift * 0.5, 0, 1);
      let b = clampNumber(origB * expMul - tempShift + tintShift * 0.5, 0, 1);

      const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const shMask = Math.pow(1 - lum, 2);
      const hiMask = Math.pow(lum, 2);
      const toneShift =
        shadowsAdj * shMask +
        highlightsAdj * hiMask +
        blacksAdj * Math.pow(1 - lum, 3) +
        whitesAdj * Math.pow(lum, 3) -
        dehazeAdj * (1 - lum) * 0.35;
      r = clampNumber((r - 0.5) * contrastFactor + 0.5 + toneShift, 0, 1);
      g = clampNumber((g - 0.5) * contrastFactor + 0.5 + toneShift, 0, 1);
      b = clampNumber((b - 0.5) * contrastFactor + 0.5 + toneShift, 0, 1);

      const calShadow = (recipe.calibration.shadowTint / 400) * shMask;
      g = clampNumber(g - calShadow, 0, 1);
      r = clampNumber(r + (recipe.calibration.redHue / 450) * g * 0.4, 0, 1);
      b = clampNumber(b + (recipe.calibration.blueHue / 450) * g * 0.4, 0, 1);

      r = redLut[lumaLut[Math.round(r * 255)]] / 255;
      g = greenLut[lumaLut[Math.round(g * 255)]] / 255;
      b = blueLut[lumaLut[Math.round(b * 255)]] / 255;

      let [h, s, l] = rgbToHsl(r, g, b);
      if (s > 0.02) {
        let hShift = 0;
        let sShift = 0;
        let lShift = 0;
        for (const band of HSL_BANDS) {
          const dist = circularDist(h, band.center);
          if (dist < band.width) {
            const w = Math.cos((dist / band.width) * Math.PI * 0.5);
            const ch = recipe.hsl[band.key];
            hShift += ch.hue * 0.3 * w;
            sShift += (ch.sat / 100) * 0.65 * w;
            lShift += (ch.lum / 100) * 0.25 * w;
          }
        }
        h = (h + hShift + 360) % 360;
        s = clampNumber(s * (1 + sShift), 0, 1);
        l = clampNumber(l + lShift * 0.5, 0, 1);
      }

      if (recipe.convertToGrayscale) {
        s = 0;
      } else {
        const skinWeight = 1 - Math.exp(-Math.pow(circularDist(h, 28) / 28, 2));
        const vibScale = 1 + vibAdj * 0.55 * (1 - s) * (0.45 + 0.55 * skinWeight);
        s = clampNumber(s * vibScale * (1 + satAdj * 0.8), 0, 1);
      }
      [r, g, b] = hslToRgb(h, s, l);

      const gLum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const gSh = Math.pow(1 - gLum, 1.8);
      const gHi = Math.pow(gLum, 1.8);
      const gMid = Math.max(0, 1 - gSh - gHi);
      r = clampNumber(
        r +
          (shR - 0.5) * shAmt * gSh +
          (midR - 0.5) * midAmt * gMid +
          (hiR - 0.5) * hiAmt * gHi,
        0,
        1
      );
      g = clampNumber(
        g +
          (shG - 0.5) * shAmt * gSh +
          (midG - 0.5) * midAmt * gMid +
          (hiG - 0.5) * hiAmt * gHi,
        0,
        1
      );
      b = clampNumber(
        b +
          (shB - 0.5) * shAmt * gSh +
          (midB - 0.5) * midAmt * gMid +
          (hiB - 0.5) * hiAmt * gHi,
        0,
        1
      );

      r = clampNumber(origR + (r - origR) * amountFactor, 0, 1);
      g = clampNumber(origG + (g - origG) * amountFactor, 0, 1);
      b = clampNumber(origB + (b - origB) * amountFactor, 0, 1);

      if (vigStrength !== 0) {
        const dx = (x - halfW) / Math.max(1, halfW);
        const dist2 = dx * dx + dy * dy;
        const vMul = clampNumber(1 + vigStrength * dist2 * 0.45, 0.2, 1.6);
        r = clampNumber(r * vMul, 0, 1);
        g = clampNumber(g * vMul, 0, 1);
        b = clampNumber(b * vMul, 0, 1);
      }

      if (grainStrength > 0) {
        const hash = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
        const noise = (hash - Math.floor(hash) - 0.5) * grainStrength;
        r = clampNumber(r + noise, 0, 1);
        g = clampNumber(g + noise, 0, 1);
        b = clampNumber(b + noise, 0, 1);
      }

      out[idx] = Math.round(r * 255);
      out[idx + 1] = Math.round(g * 255);
      out[idx + 2] = Math.round(b * 255);
      out[idx + 3] = 255;
    }
  }

  return {
    width,
    height,
    rgba: out,
    histogram: computeHistogramFromRgba(out),
    quality,
  };
}
