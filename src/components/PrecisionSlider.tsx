import { useId, useState } from "react";
import type { KeyboardEvent } from "react";
import { clampNumber } from "../lib/curveMath";

export type SliderTrackVariant = "default" | "temp" | "tint" | "hue";

export interface PrecisionSliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  defaultValue?: number;
  bipolar?: boolean;
  disabled?: boolean;
  suffix?: string;
  decimals?: number;
  trackVariant?: SliderTrackVariant;
  centerTick?: number;
  hint?: string;
  onChange: (next: number) => void;
  onReset?: () => void;
}

export function formatSliderValue(
  value: number,
  options: { bipolar?: boolean; decimals?: number; suffix?: string }
): string {
  const { bipolar = false, decimals = 0, suffix = "" } = options;
  const fixed = decimals > 0 ? value.toFixed(decimals) : `${Math.round(value)}`;
  if (bipolar && value > 0) {
    return `+${fixed}${suffix}`;
  }
  return `${fixed}${suffix}`;
}

function getSemanticTrackBackground(variant: SliderTrackVariant): string {
  if (variant === "temp") {
    return "linear-gradient(90deg, #3b82f6 0%, #64748b 50%, #f59e0b 100%)";
  }
  if (variant === "tint") {
    return "linear-gradient(90deg, #22c55e 0%, #64748b 50%, #ec4899 100%)";
  }
  if (variant === "hue") {
    return "linear-gradient(90deg, #ef4444 0%, #eab308 17%, #22c55e 33%, #06b6d4 50%, #3b82f6 67%, #8b5cf6 83%, #ef4444 100%)";
  }
  return "var(--slider-track)";
}

export function PrecisionSlider({
  label,
  value,
  min,
  max,
  step = 1,
  defaultValue = 0,
  bipolar = false,
  disabled = false,
  suffix = "",
  decimals = 0,
  trackVariant = "default",
  centerTick,
  hint,
  onChange,
  onReset,
}: PrecisionSliderProps) {
  const inputId = useId();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");

  const range = max - min || 1;
  const clamped = clampNumber(value, min, max);
  const percent = ((clamped - min) / range) * 100;
  const isModified =
    Math.abs(clamped - defaultValue) > (decimals > 0 ? 0.004 : 0.4);

  let fillLeft = 0;
  let fillWidth = percent;
  if (bipolar && min < 0 && max > 0) {
    const zeroPct = ((0 - min) / range) * 100;
    fillLeft = Math.min(zeroPct, percent);
    fillWidth = Math.abs(percent - zeroPct);
  }

  const effectiveTick =
    centerTick !== undefined
      ? centerTick
      : bipolar && min < 0 && max > 0
        ? 0
        : undefined;
  const tickPercent =
    effectiveTick !== undefined ? ((effectiveTick - min) / range) * 100 : undefined;

  const formatted = formatSliderValue(clamped, { bipolar, decimals, suffix });
  const isSemanticTrack = trackVariant !== "default";

  const handleReset = () => {
    if (disabled) return;
    if (onReset) {
      onReset();
    } else {
      onChange(defaultValue);
    }
  };

  const beginInlineEdit = () => {
    if (disabled) return;
    setDraft(decimals > 0 ? clamped.toFixed(decimals) : `${Math.round(clamped)}`);
    setEditing(true);
  };

  const commitInlineEdit = () => {
    const cleaned = draft.trim().replace(",", ".").replace("%", "");
    const parsed = Number(cleaned);
    if (cleaned.length > 0 && Number.isFinite(parsed)) {
      const next = clampNumber(parsed, min, max);
      onChange(decimals > 0 ? Number(next.toFixed(decimals)) : Math.round(next));
    }
    setEditing(false);
  };

  const handleDraftKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      commitInlineEdit();
    } else if (e.key === "Escape") {
      e.preventDefault();
      setEditing(false);
    }
  };

  return (
    <div className="mw-slider-row">
      <div className="flex items-center justify-between gap-2">
        <label
          htmlFor={inputId}
          onDoubleClick={handleReset}
          title="Klik ganda untuk reset nilai"
          className="mw-slider-label"
          style={{
            color: disabled ? "var(--text-disabled)" : undefined,
          }}
        >
          {label}
        </label>

        {editing ? (
          <input
            type="text"
            inputMode="decimal"
            value={draft}
            autoFocus
            aria-label={`Ketik nilai ${label}`}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={commitInlineEdit}
            onKeyDown={handleDraftKeyDown}
            className="tabular-num w-[56px] h-[20px] px-1 rounded-[4px] text-right text-[12px] leading-[16px] font-medium"
            style={{
              background: "var(--bg-recessed)",
              border: "1px solid var(--focus-ring)",
              color: "var(--text-primary)",
            }}
          />
        ) : (
          <button
            type="button"
            disabled={disabled}
            onClick={beginInlineEdit}
            onDoubleClick={handleReset}
            aria-label={`Ubah nilai ${label}, saat ini ${formatted}`}
            title="Klik untuk ketik angka, klik ganda untuk reset"
            className="tabular-num mw-slider-readout"
            style={{
              color: disabled
                ? "var(--text-disabled)"
                : isModified
                  ? "var(--text-primary)"
                  : "var(--text-muted)",
            }}
          >
            {formatted}
          </button>
        )}
      </div>

      <div className="relative flex items-center h-[18px]">
        <div
          aria-hidden="true"
          className="absolute inset-x-0 rounded-[1px] overflow-hidden"
          style={{
            height: trackVariant === "hue" ? "3px" : "2px",
            background: getSemanticTrackBackground(trackVariant),
            opacity:
              trackVariant === "temp" || trackVariant === "tint"
                ? disabled
                  ? 0.35
                  : 0.78
                : 1,
          }}
        >
          {!isSemanticTrack && (
            <div
              className="absolute top-0 bottom-0"
              style={{
                left: `${fillLeft}%`,
                width: `${fillWidth}%`,
                background: disabled
                  ? "var(--border-control)"
                  : "var(--slider-fill)",
              }}
            />
          )}
        </div>

        {tickPercent !== undefined && (
          <div
            aria-hidden="true"
            className="absolute top-[5px] w-[1px] h-[8px] pointer-events-none"
            style={{
              left: `${tickPercent}%`,
              background: "var(--border-control)",
            }}
          />
        )}

        <input
          id={inputId}
          type="range"
          min={min}
          max={max}
          step={step}
          value={clamped}
          disabled={disabled}
          aria-valuetext={formatted}
          onChange={(e) => onChange(Number(e.target.value))}
          onDoubleClick={handleReset}
          className="mw-range"
        />
      </div>

      {hint && (
        <p
          className="text-[11px] leading-[15px] m-0"
          style={{ color: "var(--text-muted)" }}
        >
          {hint}
        </p>
      )}
    </div>
  );
}
