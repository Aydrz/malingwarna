import type {
  AppSettings,
  AppStateSummary,
  CubeSize,
  HslBandKey,
  PresetRecipe,
} from "./types";
import { clampNumber, type CurvePoint } from "./curveMath";

export const CAMERA_PROFILES = [
  "Adobe Color",
  "Adobe Standard",
  "Adobe Portrait",
  "Adobe Landscape",
  "Adobe Neutral",
  "Camera Standard",
] as const;

export const CUBE_SIZE_LABELS: Record<CubeSize, string> = {
  17: "4.913 titik warna",
  33: "35.937 titik warna",
  65: "274.625 titik warna",
};

export const HSL_BAND_LIST: Array<{
  key: HslBandKey;
  label: string;
  colorVar: string;
}> = [
  { key: "red", label: "Merah", colorVar: "var(--hsl-red)" },
  { key: "orange", label: "Oranye", colorVar: "var(--hsl-orange)" },
  { key: "yellow", label: "Kuning", colorVar: "var(--hsl-yellow)" },
  { key: "green", label: "Hijau", colorVar: "var(--hsl-green)" },
  { key: "aqua", label: "Aqua", colorVar: "var(--hsl-aqua)" },
  { key: "blue", label: "Biru", colorVar: "var(--hsl-blue)" },
  { key: "purple", label: "Ungu", colorVar: "var(--hsl-purple)" },
  { key: "magenta", label: "Magenta", colorVar: "var(--hsl-magenta)" },
];

export const SKIN_GUARD_LIMITS = {
  orangeHueMin: -12,
  orangeHueMax: 12,
  orangeSatMin: -20,
  orangeSatMax: 18,
} as const;

export function createLinearCurve(): CurvePoint[] {
  return [
    [0, 0],
    [255, 255],
  ];
}

export function createUuidHex32(): string {
  const bytes = new Uint8Array(16);
  if (typeof crypto !== "undefined" && crypto.getRandomValues) {
    crypto.getRandomValues(bytes);
  } else {
    for (let i = 0; i < 16; i++) {
      bytes[i] = Math.floor(Math.random() * 256);
    }
  }
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase();
}

export function createDefaultRecipe(
  overrides: Partial<PresetRecipe> = {}
): PresetRecipe {
  const base: PresetRecipe = {
    uuid: createUuidHex32(),
    name: "Preset Malingwarna",
    group: "Malingwarna",
    description: "Dibuat dengan MalingWarna Desktop",
    cameraProfile: "Adobe Color",
    convertToGrayscale: false,
    rawSafeWb: true,
    skinGuard: true,
    lockExposure: false,
    amount: 100,
    basic: {
      exposure: 0,
      tempDelta: 0,
      tintDelta: 0,
      contrast: 0,
      highlights: 0,
      shadows: 0,
      whites: 0,
      blacks: 0,
    },
    presence: {
      texture: 0,
      clarity: 0,
      dehaze: 0,
      vibrance: 0,
      saturation: 0,
    },
    toneCurve: {
      luma: createLinearCurve(),
      red: createLinearCurve(),
      green: createLinearCurve(),
      blue: createLinearCurve(),
    },
    hsl: {
      red: { hue: 0, sat: 0, lum: 0 },
      orange: { hue: 0, sat: 0, lum: 0 },
      yellow: { hue: 0, sat: 0, lum: 0 },
      green: { hue: 0, sat: 0, lum: 0 },
      aqua: { hue: 0, sat: 0, lum: 0 },
      blue: { hue: 0, sat: 0, lum: 0 },
      purple: { hue: 0, sat: 0, lum: 0 },
      magenta: { hue: 0, sat: 0, lum: 0 },
    },
    colorGrading: {
      shadowHue: 0,
      shadowSat: 0,
      shadowLum: 0,
      midtoneHue: 0,
      midtoneSat: 0,
      midtoneLum: 0,
      highlightHue: 0,
      highlightSat: 0,
      highlightLum: 0,
      blending: 75,
      balance: 0,
    },
    calibration: {
      shadowTint: 0,
      redHue: 0,
      redSat: 0,
      greenHue: 0,
      greenSat: 0,
      blueHue: 0,
      blueSat: 0,
    },
    effects: {
      grainAmount: 0,
      grainSize: 25,
      grainFrequency: 50,
      vignetteAmount: 0,
      sharpness: 35,
    },
  };

  return {
    ...base,
    ...overrides,
  };
}

export function createDefaultSettings(): AppSettings {
  return {
    theme: "dark",
    defaultGroup: "Malingwarna",
    lastExportDir: null,
    defaultCubeSize: 33,
    defaultSkinGuard: true,
    defaultRawSafeWb: true,
    defaultLockExposure: false,
  };
}

export function createDefaultAppStateSummary(): AppStateSummary {
  return {
    settings: createDefaultSettings(),
    history: [],
    lightroomDir: null,
    lightroomDetected: false,
  };
}

export function enforceRecipeGuards(recipe: PresetRecipe): PresetRecipe {
  const nextBasic = { ...recipe.basic };
  if (recipe.rawSafeWb) {
    nextBasic.tempDelta = 0;
    nextBasic.tintDelta = 0;
  }

  const nextHsl = {
    ...recipe.hsl,
    orange: { ...recipe.hsl.orange },
  };
  if (recipe.skinGuard) {
    nextHsl.orange.hue = Math.round(
      clampNumber(
        nextHsl.orange.hue,
        SKIN_GUARD_LIMITS.orangeHueMin,
        SKIN_GUARD_LIMITS.orangeHueMax
      )
    );
    nextHsl.orange.sat = Math.round(
      clampNumber(
        nextHsl.orange.sat,
        SKIN_GUARD_LIMITS.orangeSatMin,
        SKIN_GUARD_LIMITS.orangeSatMax
      )
    );
  }

  return {
    ...recipe,
    basic: nextBasic,
    hsl: nextHsl,
  };
}

function isLinearCurve(points: readonly CurvePoint[]): boolean {
  if (!points || points.length === 0) return true;
  if (points.length === 2) {
    return (
      points[0][0] === 0 &&
      points[0][1] === 0 &&
      points[1][0] === 255 &&
      points[1][1] === 255
    );
  }
  return points.every(([x, y]) => x === y);
}

export interface SectionModifiedCounts {
  basic: number;
  curve: number;
  hsl: number;
  grading: number;
  calibration: number;
  effects: number;
  total: number;
}

export function countSectionModified(recipe: PresetRecipe): SectionModifiedCounts {
  const b = recipe.basic;
  const p = recipe.presence;
  let basic = 0;
  if (Math.abs(b.exposure) >= 0.01) basic++;
  if (b.tempDelta !== 0) basic++;
  if (b.tintDelta !== 0) basic++;
  if (b.contrast !== 0) basic++;
  if (b.highlights !== 0) basic++;
  if (b.shadows !== 0) basic++;
  if (b.whites !== 0) basic++;
  if (b.blacks !== 0) basic++;
  if (p.texture !== 0) basic++;
  if (p.clarity !== 0) basic++;
  if (p.dehaze !== 0) basic++;
  if (p.vibrance !== 0) basic++;
  if (p.saturation !== 0) basic++;

  let curve = 0;
  if (!isLinearCurve(recipe.toneCurve.luma)) curve++;
  if (!isLinearCurve(recipe.toneCurve.red)) curve++;
  if (!isLinearCurve(recipe.toneCurve.green)) curve++;
  if (!isLinearCurve(recipe.toneCurve.blue)) curve++;

  let hsl = 0;
  for (const band of HSL_BAND_LIST) {
    const ch = recipe.hsl[band.key];
    if (ch.hue !== 0) hsl++;
    if (ch.sat !== 0) hsl++;
    if (ch.lum !== 0) hsl++;
  }

  const cg = recipe.colorGrading;
  let grading = 0;
  if (cg.shadowSat !== 0) grading++;
  if (cg.shadowLum !== 0) grading++;
  if (cg.midtoneSat !== 0) grading++;
  if (cg.midtoneLum !== 0) grading++;
  if (cg.highlightSat !== 0) grading++;
  if (cg.highlightLum !== 0) grading++;
  if (cg.blending !== 75) grading++;
  if (cg.balance !== 0) grading++;

  const cal = recipe.calibration;
  let calibration = 0;
  if (cal.shadowTint !== 0) calibration++;
  if (cal.redHue !== 0) calibration++;
  if (cal.redSat !== 0) calibration++;
  if (cal.greenHue !== 0) calibration++;
  if (cal.greenSat !== 0) calibration++;
  if (cal.blueHue !== 0) calibration++;
  if (cal.blueSat !== 0) calibration++;

  const fx = recipe.effects;
  let effects = 0;
  if (fx.grainAmount !== 0) effects++;
  if (fx.vignetteAmount !== 0) effects++;

  const amountDelta = Math.round(recipe.amount) !== 100 ? 1 : 0;
  const total =
    amountDelta + basic + curve + hsl + grading + calibration + effects;

  return { basic, curve, hsl, grading, calibration, effects, total };
}

export function countModifiedParameters(recipe: PresetRecipe): number {
  return countSectionModified(recipe).total;
}

export function formatDimensionsMeta(meta: {
  originalWidth: number;
  originalHeight: number;
  format: string;
}): string {
  return `${meta.originalWidth}x${meta.originalHeight}  ${meta.format.toUpperCase()}`;
}

export function formatProxyMeta(meta: {
  originalWidth: number;
  originalHeight: number;
  previewWidth: number;
  previewHeight: number;
}): string | null {
  const downscaled =
    meta.originalWidth > meta.previewWidth ||
    meta.originalHeight > meta.previewHeight;
  if (!downscaled) return null;
  const previewMax = Math.max(meta.previewWidth, meta.previewHeight);
  return previewMax > 720 ? `Proxy 720/${previewMax}px` : `Proxy ${previewMax}px`;
}
