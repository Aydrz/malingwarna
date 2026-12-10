import type { CurvePoint } from "./curveMath";

export type ThemeMode = "dark" | "light";
export type CubeSize = 17 | 33 | 65;
export type WorkMode = "single" | "matched";
export type PreviewLayoutMode = "split" | "three-panel";
export type PreviewZoomMode = "fit" | "100";
export type RenderQuality = "fast" | "sharp";

export interface PreviewFrame {
  width: number;
  height: number;
  rgba: Uint8ClampedArray<ArrayBuffer>;
  histogram: HistogramData;
  quality: RenderQuality;
}

export interface BasicTone {
  exposure: number;
  tempDelta: number;
  tintDelta: number;
  contrast: number;
  highlights: number;
  shadows: number;
  whites: number;
  blacks: number;
}

export interface Presence {
  texture: number;
  clarity: number;
  dehaze: number;
  vibrance: number;
  saturation: number;
}

export interface ToneCurves {
  luma: CurvePoint[];
  red: CurvePoint[];
  green: CurvePoint[];
  blue: CurvePoint[];
}

export interface HslChannel {
  hue: number;
  sat: number;
  lum: number;
}

export type HslBandKey =
  | "red"
  | "orange"
  | "yellow"
  | "green"
  | "aqua"
  | "blue"
  | "purple"
  | "magenta";

export interface Hsl8Channels {
  red: HslChannel;
  orange: HslChannel;
  yellow: HslChannel;
  green: HslChannel;
  aqua: HslChannel;
  blue: HslChannel;
  purple: HslChannel;
  magenta: HslChannel;
}

export interface ColorGrading {
  shadowHue: number;
  shadowSat: number;
  shadowLum: number;
  midtoneHue: number;
  midtoneSat: number;
  midtoneLum: number;
  highlightHue: number;
  highlightSat: number;
  highlightLum: number;
  blending: number;
  balance: number;
}

export interface CameraCalibration {
  shadowTint: number;
  redHue: number;
  redSat: number;
  greenHue: number;
  greenSat: number;
  blueHue: number;
  blueSat: number;
}

export interface Effects {
  grainAmount: number;
  grainSize: number;
  grainFrequency: number;
  vignetteAmount: number;
  sharpness: number;
}

export interface PresetRecipe {
  uuid: string;
  name: string;
  group: string;
  description: string;
  cameraProfile: string;
  convertToGrayscale: boolean;
  rawSafeWb: boolean;
  skinGuard: boolean;
  lockExposure: boolean;
  amount: number;
  basic: BasicTone;
  presence: Presence;
  toneCurve: ToneCurves;
  hsl: Hsl8Channels;
  colorGrading: ColorGrading;
  calibration: CameraCalibration;
  effects: Effects;
}

export interface HistogramData {
  r: number[];
  g: number[];
  b: number[];
  luma: number[];
  totalPixels: number;
}

export interface LoadedImageMeta {
  fileName: string;
  sourcePath: string | null;
  format: string;
  isRaw: boolean;
  originalWidth: number;
  originalHeight: number;
  previewWidth: number;
  previewHeight: number;
}

export interface AnalyzeOptions {
  name: string;
  group: string;
  skinGuard: boolean;
  rawSafeWb: boolean;
  lockExposure: boolean;
}

export interface ExportRequest {
  outputDir: string;
  fileStem?: string | null;
  exportXmp: boolean;
  exportCube: boolean;
  cubeSize: CubeSize;
  exportPreviewStrip: boolean;
  xmpPath?: string | null;
  cubePath?: string | null;
  previewStripPath?: string | null;
}

export interface ExportResult {
  xmpPath: string | null;
  cubePath: string | null;
  previewStripPath: string | null;
  cubeRows: number | null;
}

export interface InstallResult {
  installedPath: string;
  lightroomSettingsDir: string;
  lightroomDirExisted: boolean;
}

export interface AppSettings {
  theme: ThemeMode;
  defaultGroup: string;
  lastExportDir: string | null;
  defaultCubeSize: CubeSize;
  defaultSkinGuard: boolean;
  defaultRawSafeWb: boolean;
  defaultLockExposure: boolean;
}

export interface HistoryEntry {
  id: string;
  savedAt: string;
  presetName: string;
  group: string;
  mode: WorkMode;
  referenceName: string | null;
  targetName: string | null;
  exportedXmpPath: string | null;
  exportedCubePath: string | null;
  recipe: PresetRecipe;
}

export interface AppStateSummary {
  settings: AppSettings;
  history: HistoryEntry[];
  lightroomDir: string | null;
  lightroomDetected: boolean;
}

export interface ImageLoadResponse {
  meta: LoadedImageMeta;
  recipe: PresetRecipe;
  histogram: HistogramData;
  previewUrl?: string;
}
