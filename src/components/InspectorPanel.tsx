import { useMemo, useState } from "react";
import type { ReactNode } from "react";
import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";
import { ColorGradingWheel } from "./ColorGradingWheel";
import { CurveEditor, type CurveChannel } from "./CurveEditor";
import { HistogramWidget } from "./HistogramWidget";
import { PrecisionSlider } from "./PrecisionSlider";
import {
  countSectionModified,
  HSL_BAND_LIST,
  SKIN_GUARD_LIMITS,
} from "../lib/defaults";
import type { CurvePoint } from "../lib/curveMath";
import type { HistogramData, HslBandKey, PresetRecipe } from "../lib/types";

interface InspectorPanelProps {
  recipe: PresetRecipe;
  histogram: HistogramData | null;
  hasImage: boolean;
  fullWidth?: boolean;
  onChangeRecipe: (next: PresetRecipe) => void;
  onResetRecipe: () => void;
}

type SectionKey =
  | "basic"
  | "curve"
  | "hsl"
  | "grading"
  | "calibration"
  | "effects";

type GradingZone = "shadow" | "midtone" | "highlight";

interface AccordionSectionProps {
  title: string;
  modifiedCount: number;
  isOpen: boolean;
  onToggle: () => void;
  children: ReactNode;
}

function AccordionSection({
  title,
  modifiedCount,
  isOpen,
  onToggle,
  children,
}: AccordionSectionProps) {
  return (
    <section style={{ borderBottom: "1px solid var(--border-subtle)" }}>
      <button
        type="button"
        onClick={onToggle}
        aria-expanded={isOpen}
        className="mw-accordion-trigger"
      >
        <span className="text-[13px] leading-[18px] font-medium">{title}</span>
        <span className="inline-flex items-center gap-2 shrink-0">
          {modifiedCount > 0 && (
            <span
              className="tabular-num text-[11px] leading-[14px] font-medium"
              style={{ color: "var(--accent-text)" }}
              aria-label={`${modifiedCount} parameter diubah`}
            >
              {modifiedCount}
            </span>
          )}
          {isOpen ? (
            <ChevronDown
              size={15}
              strokeWidth={1.5}
              aria-hidden="true"
              style={{ color: "var(--text-secondary)" }}
            />
          ) : (
            <ChevronRight
              size={15}
              strokeWidth={1.5}
              aria-hidden="true"
              style={{ color: "var(--text-secondary)" }}
            />
          )}
        </span>
      </button>

      {isOpen && (
        <div className="px-4 pb-4 pt-1 flex flex-col gap-0.5">{children}</div>
      )}
    </section>
  );
}

export function InspectorPanel({
  recipe,
  histogram,
  hasImage,
  fullWidth = false,
  onChangeRecipe,
  onResetRecipe,
}: InspectorPanelProps) {
  const [openSections, setOpenSections] = useState<Record<SectionKey, boolean>>({
    basic: true,
    curve: false,
    hsl: false,
    grading: false,
    calibration: false,
    effects: false,
  });
  const [activeHslBand, setActiveHslBand] = useState<HslBandKey>("orange");
  const [activeGradingZone, setActiveGradingZone] =
    useState<GradingZone>("shadow");

  const sectionCounts = useMemo(() => countSectionModified(recipe), [recipe]);
  const controlsDisabled = !hasImage;

  const toggleSection = (key: SectionKey) => {
    setOpenSections((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const updateBasic = <K extends keyof PresetRecipe["basic"]>(
    field: K,
    value: PresetRecipe["basic"][K]
  ) => {
    onChangeRecipe({
      ...recipe,
      basic: { ...recipe.basic, [field]: value },
    });
  };

  const updatePresence = <K extends keyof PresetRecipe["presence"]>(
    field: K,
    value: PresetRecipe["presence"][K]
  ) => {
    onChangeRecipe({
      ...recipe,
      presence: { ...recipe.presence, [field]: value },
    });
  };

  const updateCurve = (channel: CurveChannel, points: CurvePoint[]) => {
    onChangeRecipe({
      ...recipe,
      toneCurve: { ...recipe.toneCurve, [channel]: points },
    });
  };

  const updateHsl = (
    band: HslBandKey,
    field: "hue" | "sat" | "lum",
    value: number
  ) => {
    let safeVal = Math.round(value);
    if (recipe.skinGuard && band === "orange") {
      if (field === "hue") {
        safeVal = Math.max(
          SKIN_GUARD_LIMITS.orangeHueMin,
          Math.min(SKIN_GUARD_LIMITS.orangeHueMax, safeVal)
        );
      } else if (field === "sat") {
        safeVal = Math.max(
          SKIN_GUARD_LIMITS.orangeSatMin,
          Math.min(SKIN_GUARD_LIMITS.orangeSatMax, safeVal)
        );
      }
    }
    onChangeRecipe({
      ...recipe,
      hsl: {
        ...recipe.hsl,
        [band]: { ...recipe.hsl[band], [field]: safeVal },
      },
    });
  };

  const resetActiveHslBand = () => {
    onChangeRecipe({
      ...recipe,
      hsl: {
        ...recipe.hsl,
        [activeHslBand]: { hue: 0, sat: 0, lum: 0 },
      },
    });
  };

  const updateGrading = <K extends keyof PresetRecipe["colorGrading"]>(
    field: K,
    value: PresetRecipe["colorGrading"][K]
  ) => {
    onChangeRecipe({
      ...recipe,
      colorGrading: { ...recipe.colorGrading, [field]: value },
    });
  };

  const updateGradingWheel = (nextHue: number, nextSat: number) => {
    const hueField =
      activeGradingZone === "shadow"
        ? "shadowHue"
        : activeGradingZone === "midtone"
          ? "midtoneHue"
          : "highlightHue";
    const satField =
      activeGradingZone === "shadow"
        ? "shadowSat"
        : activeGradingZone === "midtone"
          ? "midtoneSat"
          : "highlightSat";
    onChangeRecipe({
      ...recipe,
      colorGrading: {
        ...recipe.colorGrading,
        [hueField]: nextHue,
        [satField]: nextSat,
      },
    });
  };

  const updateCalibration = <K extends keyof PresetRecipe["calibration"]>(
    field: K,
    value: PresetRecipe["calibration"][K]
  ) => {
    onChangeRecipe({
      ...recipe,
      calibration: { ...recipe.calibration, [field]: value },
    });
  };

  const updateEffects = <K extends keyof PresetRecipe["effects"]>(
    field: K,
    value: PresetRecipe["effects"][K]
  ) => {
    onChangeRecipe({
      ...recipe,
      effects: { ...recipe.effects, [field]: value },
    });
  };

  const activeBandMeta =
    HSL_BAND_LIST.find((b) => b.key === activeHslBand) ?? HSL_BAND_LIST[1];
  const currentHsl = recipe.hsl[activeHslBand];
  const activeBandModified =
    currentHsl.hue !== 0 || currentHsl.sat !== 0 || currentHsl.lum !== 0;
  const isSkinGuardedOrange = recipe.skinGuard && activeHslBand === "orange";

  const gradingZoneLabel =
    activeGradingZone === "shadow"
      ? "Bayangan"
      : activeGradingZone === "midtone"
        ? "Midtone"
        : "Highlight";
  const gradingHueField =
    activeGradingZone === "shadow"
      ? "shadowHue"
      : activeGradingZone === "midtone"
        ? "midtoneHue"
        : "highlightHue";
  const gradingSatField =
    activeGradingZone === "shadow"
      ? "shadowSat"
      : activeGradingZone === "midtone"
        ? "midtoneSat"
        : "highlightSat";
  const gradingLumField =
    activeGradingZone === "shadow"
      ? "shadowLum"
      : activeGradingZone === "midtone"
        ? "midtoneLum"
        : "highlightLum";

  return (
    <aside
      aria-label="Inspektor Warna"
      className="mw-inspector-container flex flex-col h-full min-h-0 shrink-0"
      style={{
        width: fullWidth ? "100%" : "var(--inspector-w)",
        background: "var(--bg-panel)",
        borderLeft: fullWidth ? "0" : "1px solid var(--border-subtle)",
      }}
    >
      <div
        className="shrink-0"
        style={{ borderBottom: "1px solid var(--border-subtle)" }}
      >
        <HistogramWidget histogram={histogram} hasImage={hasImage} />

        {!hasImage && (
          <p
            className="text-[11px] leading-[15px] m-0 px-4 py-2"
            style={{
              borderTop: "1px solid var(--border-subtle)",
              color: "var(--text-muted)",
            }}
          >
            Muat foto referensi untuk menyetel parameter.
          </p>
        )}

        <div
          className="px-4 py-2"
          style={{ borderTop: "1px solid var(--border-subtle)" }}
        >
          <PrecisionSlider
            label="Intensitas"
            value={recipe.amount}
            min={0}
            max={200}
            step={1}
            defaultValue={100}
            centerTick={100}
            suffix="%"
            disabled={controlsDisabled}
            onChange={(v) => onChangeRecipe({ ...recipe, amount: v })}
          />
        </div>
      </div>

      <div className="flex-1 min-h-0 overflow-y-auto mw-scroll">
        <AccordionSection
          title="Nada Dasar"
          modifiedCount={sectionCounts.basic}
          isOpen={openSections.basic}
          onToggle={() => toggleSection("basic")}
        >
          <PrecisionSlider
            label="Exposure"
            value={recipe.basic.exposure}
            min={-5}
            max={5}
            step={0.05}
            decimals={2}
            defaultValue={0}
            bipolar
            disabled={controlsDisabled}
            hint={
              recipe.lockExposure
                ? "Kecerahan dihitung otomatis dari referensi"
                : undefined
            }
            onChange={(v) => updateBasic("exposure", Number(v.toFixed(2)))}
          />

          <div
            className="pt-2 mt-1.5"
            style={{ borderTop: "1px solid var(--border-subtle)" }}
          >
            <div className="flex items-center justify-between gap-2 mb-0.5">
              <span
                className="text-[11px] leading-[15px] font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                White Balance
              </span>
              {recipe.rawSafeWb && (
                <span
                  className="text-[11px] leading-[15px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  RAW-Safe WB aktif
                </span>
              )}
            </div>
            <PrecisionSlider
              label="Suhu"
              value={recipe.basic.tempDelta}
              min={-100}
              max={100}
              defaultValue={0}
              bipolar
              trackVariant="temp"
              disabled={controlsDisabled || recipe.rawSafeWb}
              onChange={(v) => updateBasic("tempDelta", Math.round(v))}
            />
            <PrecisionSlider
              label="Tint"
              value={recipe.basic.tintDelta}
              min={-100}
              max={100}
              defaultValue={0}
              bipolar
              trackVariant="tint"
              disabled={controlsDisabled || recipe.rawSafeWb}
              onChange={(v) => updateBasic("tintDelta", Math.round(v))}
            />
          </div>

          <div
            className="pt-2 mt-1.5"
            style={{ borderTop: "1px solid var(--border-subtle)" }}
          >
            <PrecisionSlider
              label="Kontras"
              value={recipe.basic.contrast}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updateBasic("contrast", Math.round(v))}
            />
            <PrecisionSlider
              label="Highlight"
              value={recipe.basic.highlights}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updateBasic("highlights", Math.round(v))}
            />
            <PrecisionSlider
              label="Bayangan"
              value={recipe.basic.shadows}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updateBasic("shadows", Math.round(v))}
            />
            <PrecisionSlider
              label="Putih"
              value={recipe.basic.whites}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updateBasic("whites", Math.round(v))}
            />
            <PrecisionSlider
              label="Hitam"
              value={recipe.basic.blacks}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updateBasic("blacks", Math.round(v))}
            />
          </div>

          <div
            className="pt-2 mt-1.5"
            style={{ borderTop: "1px solid var(--border-subtle)" }}
          >
            <span
              className="block text-[11px] leading-[15px] font-medium mb-0.5"
              style={{ color: "var(--text-secondary)" }}
            >
              Tekstur & Warna
            </span>
            <PrecisionSlider
              label="Tekstur"
              value={recipe.presence.texture}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updatePresence("texture", Math.round(v))}
            />
            <PrecisionSlider
              label="Kejernihan"
              value={recipe.presence.clarity}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updatePresence("clarity", Math.round(v))}
            />
            <PrecisionSlider
              label="Dehaze"
              value={recipe.presence.dehaze}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updatePresence("dehaze", Math.round(v))}
            />
            <PrecisionSlider
              label="Vibrance"
              value={recipe.presence.vibrance}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updatePresence("vibrance", Math.round(v))}
            />
            <PrecisionSlider
              label="Saturasi"
              value={recipe.presence.saturation}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updatePresence("saturation", Math.round(v))}
            />
          </div>
        </AccordionSection>

        <AccordionSection
          title="Kurva Nada"
          modifiedCount={sectionCounts.curve}
          isOpen={openSections.curve}
          onToggle={() => toggleSection("curve")}
        >
          <CurveEditor
            curves={recipe.toneCurve}
            histogram={hasImage ? histogram : null}
            disabled={controlsDisabled}
            onChange={updateCurve}
          />
        </AccordionSection>

        <AccordionSection
          title="HSL 8 Kanal"
          modifiedCount={sectionCounts.hsl}
          isOpen={openSections.hsl}
          onToggle={() => toggleSection("hsl")}
        >
          <div
            role="tablist"
            aria-label="Kanal HSL"
            className="grid grid-cols-8 gap-[3px] mb-2"
          >
            {HSL_BAND_LIST.map((band) => {
              const isSelected = band.key === activeHslBand;
              const ch = recipe.hsl[band.key];
              const isEdited = ch.hue !== 0 || ch.sat !== 0 || ch.lum !== 0;
              return (
                <button
                  key={band.key}
                  type="button"
                  role="tab"
                  aria-selected={isSelected}
                  aria-label={band.label}
                  title={band.label}
                  data-active={isSelected ? "true" : "false"}
                  onClick={() => setActiveHslBand(band.key)}
                  className="mw-hsl-swatch-btn"
                >
                  <span
                    aria-hidden="true"
                    className="w-full h-[10px] rounded-[2px] block"
                    style={{ background: band.colorVar }}
                  />
                  <span
                    aria-hidden="true"
                    className="w-[3px] h-[3px] rounded-full"
                    style={{
                      background: isEdited ? "var(--text-primary)" : "transparent",
                    }}
                  />
                </button>
              );
            })}
          </div>

          <div className="flex items-center justify-between h-[24px] mb-1">
            <div className="inline-flex items-center gap-2">
              <span
                aria-hidden="true"
                className="w-[8px] h-[8px] rounded-[2px] shrink-0"
                style={{ background: activeBandMeta.colorVar }}
              />
              <span
                className="text-[12px] leading-[16px] font-medium"
                style={{ color: "var(--text-primary)" }}
                data-testid="hsl-active-channel"
              >
                {activeBandMeta.label}
              </span>
            </div>

            {activeBandModified && (
              <button
                type="button"
                disabled={controlsDisabled}
                onClick={resetActiveHslBand}
                className="mw-btn-ghost h-[24px] px-2 text-[11px]"
              >
                Reset
              </button>
            )}
          </div>

          {isSkinGuardedOrange && (
            <p
              className="text-[11px] leading-[15px] m-0 mb-1 px-2 py-1 rounded-[4px]"
              style={{
                background: "var(--bg-recessed)",
                color: "var(--text-secondary)",
                border: "1px solid var(--border-subtle)",
              }}
            >
              Skin Guard aktif: Hue -12..+12, Saturasi -20..+18
            </p>
          )}

          <PrecisionSlider
            label="Hue"
            value={currentHsl.hue}
            min={isSkinGuardedOrange ? SKIN_GUARD_LIMITS.orangeHueMin : -100}
            max={isSkinGuardedOrange ? SKIN_GUARD_LIMITS.orangeHueMax : 100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateHsl(activeHslBand, "hue", v)}
          />
          <PrecisionSlider
            label="Saturasi"
            value={currentHsl.sat}
            min={isSkinGuardedOrange ? SKIN_GUARD_LIMITS.orangeSatMin : -100}
            max={isSkinGuardedOrange ? SKIN_GUARD_LIMITS.orangeSatMax : 100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateHsl(activeHslBand, "sat", v)}
          />
          <PrecisionSlider
            label="Luminansi"
            value={currentHsl.lum}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateHsl(activeHslBand, "lum", v)}
          />
        </AccordionSection>

        <AccordionSection
          title="Color Grading"
          modifiedCount={sectionCounts.grading}
          isOpen={openSections.grading}
          onToggle={() => toggleSection("grading")}
        >
          <div
            role="tablist"
            aria-label="Zona Color Grading"
            className="mw-segmented w-full mb-1"
          >
            {(
              [
                { key: "shadow", label: "Bayangan" },
                { key: "midtone", label: "Midtone" },
                { key: "highlight", label: "Highlight" },
              ] as const
            ).map((zone) => (
              <button
                key={zone.key}
                type="button"
                role="tab"
                aria-selected={activeGradingZone === zone.key}
                data-active={activeGradingZone === zone.key ? "true" : "false"}
                onClick={() => setActiveGradingZone(zone.key)}
                className="mw-segmented-btn flex-1"
              >
                {zone.label}
              </button>
            ))}
          </div>

          <ColorGradingWheel
            zoneLabel={gradingZoneLabel}
            hue={recipe.colorGrading[gradingHueField]}
            sat={recipe.colorGrading[gradingSatField]}
            disabled={controlsDisabled}
            onChange={updateGradingWheel}
          />

          <PrecisionSlider
            label="Hue"
            value={recipe.colorGrading[gradingHueField]}
            min={0}
            max={360}
            defaultValue={0}
            trackVariant="hue"
            disabled={controlsDisabled}
            onChange={(v) => updateGrading(gradingHueField, Math.round(v))}
          />
          <PrecisionSlider
            label="Saturasi"
            value={recipe.colorGrading[gradingSatField]}
            min={0}
            max={100}
            defaultValue={0}
            disabled={controlsDisabled}
            onChange={(v) => updateGrading(gradingSatField, Math.round(v))}
          />
          <PrecisionSlider
            label="Luminansi"
            value={recipe.colorGrading[gradingLumField]}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateGrading(gradingLumField, Math.round(v))}
          />

          <div
            className="pt-2 mt-1.5"
            style={{ borderTop: "1px solid var(--border-subtle)" }}
          >
            <PrecisionSlider
              label="Blending"
              value={recipe.colorGrading.blending}
              min={0}
              max={100}
              defaultValue={75}
              disabled={controlsDisabled}
              onChange={(v) => updateGrading("blending", Math.round(v))}
            />
            <PrecisionSlider
              label="Balance"
              value={recipe.colorGrading.balance}
              min={-100}
              max={100}
              bipolar
              disabled={controlsDisabled}
              onChange={(v) => updateGrading("balance", Math.round(v))}
            />
          </div>
        </AccordionSection>

        <AccordionSection
          title="Kalibrasi"
          modifiedCount={sectionCounts.calibration}
          isOpen={openSections.calibration}
          onToggle={() => toggleSection("calibration")}
        >
          <PrecisionSlider
            label="Shadow Tint"
            value={recipe.calibration.shadowTint}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("shadowTint", Math.round(v))}
          />
          <PrecisionSlider
            label="Merah Hue"
            value={recipe.calibration.redHue}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("redHue", Math.round(v))}
          />
          <PrecisionSlider
            label="Merah Sat"
            value={recipe.calibration.redSat}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("redSat", Math.round(v))}
          />
          <PrecisionSlider
            label="Hijau Hue"
            value={recipe.calibration.greenHue}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("greenHue", Math.round(v))}
          />
          <PrecisionSlider
            label="Hijau Sat"
            value={recipe.calibration.greenSat}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("greenSat", Math.round(v))}
          />
          <PrecisionSlider
            label="Biru Hue"
            value={recipe.calibration.blueHue}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("blueHue", Math.round(v))}
          />
          <PrecisionSlider
            label="Biru Sat"
            value={recipe.calibration.blueSat}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateCalibration("blueSat", Math.round(v))}
          />
        </AccordionSection>

        <AccordionSection
          title="Efek"
          modifiedCount={sectionCounts.effects}
          isOpen={openSections.effects}
          onToggle={() => toggleSection("effects")}
        >
          <PrecisionSlider
            label="Jumlah Grain"
            value={recipe.effects.grainAmount}
            min={0}
            max={100}
            defaultValue={0}
            disabled={controlsDisabled}
            onChange={(v) => updateEffects("grainAmount", Math.round(v))}
          />
          <PrecisionSlider
            label="Ukuran Grain"
            value={recipe.effects.grainSize}
            min={0}
            max={100}
            defaultValue={25}
            disabled={controlsDisabled}
            onChange={(v) => updateEffects("grainSize", Math.round(v))}
          />
          <PrecisionSlider
            label="Frekuensi Grain"
            value={recipe.effects.grainFrequency}
            min={0}
            max={100}
            defaultValue={50}
            disabled={controlsDisabled}
            onChange={(v) => updateEffects("grainFrequency", Math.round(v))}
          />
          <PrecisionSlider
            label="Vignette"
            value={recipe.effects.vignetteAmount}
            min={-100}
            max={100}
            bipolar
            disabled={controlsDisabled}
            onChange={(v) => updateEffects("vignetteAmount", Math.round(v))}
          />
          <p
            className="text-[11px] leading-[15px] m-0 pt-2"
            style={{ color: "var(--text-muted)" }}
          >
            Grain dan Vignette ditulis ke .xmp, tidak masuk ke 3D LUT .cube.
          </p>
        </AccordionSection>
      </div>

      <footer
        className="h-[46px] px-4 flex items-center justify-between gap-2 shrink-0"
        style={{ borderTop: "1px solid var(--border-subtle)" }}
      >
        <span
          className="tabular-num text-[12px] leading-[16px]"
          style={{ color: "var(--text-muted)" }}
          data-testid="modified-param-count"
        >
          {sectionCounts.total} diubah
        </span>

        <button
          type="button"
          onClick={onResetRecipe}
          disabled={controlsDisabled}
          className="mw-btn-ghost mw-btn-ghost-danger h-[32px] px-2.5"
        >
          <RotateCcw size={14} strokeWidth={1.5} aria-hidden="true" />
          <span>Reset ke Awal</span>
        </button>
      </footer>
    </aside>
  );
}
