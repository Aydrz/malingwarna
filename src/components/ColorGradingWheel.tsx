import { memo, useCallback, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { clampNumber } from "../lib/curveMath";

interface ColorGradingWheelProps {
  zoneLabel: string;
  hue: number;
  sat: number;
  disabled?: boolean;
  onChange: (nextHue: number, nextSat: number) => void;
}

const WHEEL_SIZE = 128;
const CENTER = WHEEL_SIZE / 2;
const OUTER_RADIUS = 54;
const TRACK_RADIUS = 49;

export const ColorGradingWheel = memo(function ColorGradingWheel({
  zoneLabel,
  hue,
  sat,
  disabled = false,
  onChange,
}: ColorGradingWheelProps) {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [dragging, setDragging] = useState(false);

  const safeHue = ((Math.round(hue) % 360) + 360) % 360;
  const safeSat = Math.round(clampNumber(sat, 0, 100));

  const angleRad = (safeHue * Math.PI) / 180;
  const dist = (safeSat / 100) * TRACK_RADIUS;
  const puckX = CENTER + Math.cos(angleRad) * dist;
  const puckY = CENTER + Math.sin(angleRad) * dist;

  const updateFromClientPoint = useCallback(
    (clientX: number, clientY: number) => {
      const rect = svgRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0) return;
      const scaleX = WHEEL_SIZE / rect.width;
      const scaleY = WHEEL_SIZE / rect.height;
      const dx = (clientX - rect.left) * scaleX - CENTER;
      const dy = (clientY - rect.top) * scaleY - CENTER;
      const radius = Math.hypot(dx, dy);
      const nextSat = Math.round(
        clampNumber((radius / TRACK_RADIUS) * 100, 0, 100)
      );
      const rawDeg = (Math.atan2(dy, dx) * 180) / Math.PI;
      const nextHue = nextSat === 0 ? 0 : Math.round((rawDeg + 360) % 360);
      onChange(nextHue, nextSat);
    },
    [onChange]
  );

  const handlePointerDown = (e: PointerEvent<SVGSVGElement>) => {
    if (disabled) return;
    setDragging(true);
    updateFromClientPoint(e.clientX, e.clientY);
    if (e.currentTarget.setPointerCapture) {
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch {
        // jsdom does not implement pointer capture
      }
    }
  };

  const handlePointerMove = (e: PointerEvent<SVGSVGElement>) => {
    if (!dragging || disabled) return;
    updateFromClientPoint(e.clientX, e.clientY);
  };

  const handlePointerUp = (e: PointerEvent<SVGSVGElement>) => {
    if (!dragging) return;
    setDragging(false);
    if (e.currentTarget.releasePointerCapture) {
      try {
        e.currentTarget.releasePointerCapture(e.pointerId);
      } catch {
        // jsdom does not implement pointer capture
      }
    }
  };

  const handleKeyDown = (e: KeyboardEvent<SVGSVGElement>) => {
    if (disabled) return;
    const step = e.shiftKey ? 15 : 5;
    if (e.key === "ArrowRight") {
      e.preventDefault();
      onChange((safeHue + step) % 360, safeSat === 0 ? 10 : safeSat);
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      onChange((safeHue - step + 360) % 360, safeSat === 0 ? 10 : safeSat);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      onChange(safeHue, Math.min(100, safeSat + step));
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      onChange(safeHue, Math.max(0, safeSat - step));
    } else if (e.key === "Home" || e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      onChange(0, 0);
    }
  };

  const puckFill =
    safeSat > 0 ? `hsl(${safeHue}, ${Math.max(40, safeSat)}%, 54%)` : "var(--bg-panel)";

  return (
    <div className="flex items-center justify-center gap-4 py-2">
      <div
        className="relative w-[128px] h-[128px] shrink-0 rounded-full overflow-hidden"
        style={{
          background:
            "conic-gradient(from 90deg, rgba(239,68,68,0.22), rgba(234,179,8,0.22), rgba(34,197,94,0.22), rgba(6,182,212,0.22), rgba(59,130,246,0.22), rgba(139,92,246,0.22), rgba(236,72,153,0.22), rgba(239,68,68,0.22))",
          border: "1px solid var(--border-hairline)",
        }}
      >
        <svg
          ref={svgRef}
          viewBox={`0 0 ${WHEEL_SIZE} ${WHEEL_SIZE}`}
          width={WHEEL_SIZE}
          height={WHEEL_SIZE}
          role="slider"
          tabIndex={disabled ? -1 : 0}
          aria-disabled={disabled}
          aria-label={`${zoneLabel} color wheel`}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={safeSat}
          aria-valuetext={`Hue ${safeHue} degrees, Saturation ${safeSat}%`}
          data-testid="color-grading-wheel"
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerCancel={handlePointerUp}
          onDoubleClick={() => {
            if (!disabled) onChange(0, 0);
          }}
          onKeyDown={handleKeyDown}
          className="block w-full h-full select-none"
          style={{ cursor: disabled ? "not-allowed" : "crosshair" }}
        >
          {/* Recessed circular mat preserves quiet darkroom perception inside subtle hue rim */}
          <circle
            cx={CENTER}
            cy={CENTER}
            r={OUTER_RADIUS - 3}
            fill="var(--bg-recessed)"
            fillOpacity="0.82"
          />

          <circle
            cx={CENTER}
            cy={CENTER}
            r={TRACK_RADIUS * 0.5}
            fill="none"
            stroke="var(--text-secondary)"
            strokeOpacity="0.18"
            strokeWidth="1"
            strokeDasharray="2 3"
          />

          <line
            x1={CENTER - TRACK_RADIUS}
            y1={CENTER}
            x2={CENTER + TRACK_RADIUS}
            y2={CENTER}
            stroke="var(--text-secondary)"
            strokeOpacity="0.18"
            strokeWidth="1"
          />
          <line
            x1={CENTER}
            y1={CENTER - TRACK_RADIUS}
            x2={CENTER}
            y2={CENTER + TRACK_RADIUS}
            stroke="var(--text-secondary)"
            strokeOpacity="0.18"
            strokeWidth="1"
          />

          <line
            x1={CENTER}
            y1={CENTER}
            x2={puckX}
            y2={puckY}
            stroke="var(--text-secondary)"
            strokeOpacity="0.6"
            strokeWidth="1.25"
          />

          <circle
            cx={puckX}
            cy={puckY}
            r={5}
            fill={puckFill}
            stroke={dragging ? "var(--signal-accent)" : "var(--text-primary)"}
            strokeWidth="2"
            data-testid="color-grading-puck"
          />
        </svg>
      </div>

      <div className="flex flex-col gap-1 min-w-[78px]">
        <span
          className="text-[12px] leading-[16px] font-medium"
          style={{ color: "var(--text-primary)" }}
        >
          {zoneLabel}
        </span>
        <span
          className="tabular-num text-[11px] leading-[16px]"
          style={{ color: "var(--text-secondary)" }}
          data-testid="color-grading-readout"
        >
          H {safeHue}° &nbsp; S {safeSat}%
        </span>
        <button
          type="button"
          disabled={disabled || (safeHue === 0 && safeSat === 0)}
          onClick={() => onChange(0, 0)}
          className="mw-btn-ghost h-[26px] px-2 self-start -ml-2 text-[11px]"
        >
          Reset zone
        </button>
      </div>
    </div>
  );
});
