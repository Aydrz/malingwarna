import { memo, useCallback, useMemo, useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent, PointerEvent } from "react";
import { RotateCcw } from "lucide-react";
import {
  buildCurveSvgPath,
  clampNumber,
  normalizeCurvePoints,
  type CurvePoint,
} from "../lib/curveMath";
import type { HistogramData } from "../lib/types";

export type CurveChannel = "luma" | "red" | "green" | "blue";

export interface ToneCurvesState {
  luma: CurvePoint[];
  red: CurvePoint[];
  green: CurvePoint[];
  blue: CurvePoint[];
}

interface CurveEditorProps {
  curves: ToneCurvesState;
  histogram?: HistogramData | null;
  disabled?: boolean;
  onChange: (channel: CurveChannel, points: CurvePoint[]) => void;
}

const CHANNELS: Array<{
  key: CurveChannel;
  label: string;
  colorVar: string;
}> = [
  { key: "luma", label: "Luma", colorVar: "var(--ch-luma)" },
  { key: "red", label: "R", colorVar: "var(--ch-red)" },
  { key: "green", label: "G", colorVar: "var(--ch-green)" },
  { key: "blue", label: "B", colorVar: "var(--ch-blue)" },
];

const PLOT_SIZE = 240;
const PLOT_PAD = 8;
const VIEW_SIZE = PLOT_SIZE + PLOT_PAD * 2;

function buildHistogramSilhouette(bins: number[] | undefined): string {
  if (!bins || bins.length < 2) return "";
  let maxVal = 1;
  for (let i = 2; i < Math.min(254, bins.length); i++) {
    if (bins[i] > maxVal) maxVal = bins[i];
  }
  const coords: string[] = [];
  const step = Math.max(1, Math.floor(bins.length / 64));
  for (let i = 0; i < bins.length; i += step) {
    const x = (i / (bins.length - 1)) * PLOT_SIZE;
    const norm = Math.min(1, bins[i] / maxVal);
    const y = PLOT_SIZE - Math.pow(norm, 0.72) * (PLOT_SIZE * 0.78);
    coords.push(`${x.toFixed(1)},${y.toFixed(1)}`);
  }
  return `M0,${PLOT_SIZE} L${coords.join(" L")} L${PLOT_SIZE},${PLOT_SIZE} Z`;
}

export const CurveEditor = memo(function CurveEditor({
  curves,
  histogram,
  disabled = false,
  onChange,
}: CurveEditorProps) {
  const [activeChannel, setActiveChannel] = useState<CurveChannel>("luma");
  const [selectedIndex, setSelectedIndex] = useState<number>(0);
  const [draggingIndex, setDraggingIndex] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);

  const rawPoints = curves[activeChannel];
  const points = useMemo(() => normalizeCurvePoints(rawPoints), [rawPoints]);

  const safeSelectedIndex = Math.min(selectedIndex, Math.max(0, points.length - 1));
  const selectedPoint = points[safeSelectedIndex] ?? [0, 0];

  const activeMeta = CHANNELS.find((c) => c.key === activeChannel) ?? CHANNELS[0];
  const curvePath = useMemo(
    () => buildCurveSvgPath(points, PLOT_SIZE, PLOT_SIZE, 64),
    [points]
  );

  const silhouettePath = useMemo(() => {
    if (!histogram) return "";
    const bins =
      activeChannel === "luma"
        ? histogram.luma
        : activeChannel === "red"
          ? histogram.r
          : activeChannel === "green"
            ? histogram.g
            : histogram.b;
    return buildHistogramSilhouette(bins);
  }, [activeChannel, histogram]);

  const clientToCurve = useCallback(
    (clientX: number, clientY: number): CurvePoint => {
      const rect = svgRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0) {
        return [128, 128];
      }
      const padRatio = PLOT_PAD / VIEW_SIZE;
      const innerRatio = PLOT_SIZE / VIEW_SIZE;
      const relX = (clientX - rect.left) / rect.width;
      const relY = (clientY - rect.top) / rect.height;
      const xNorm = clampNumber((relX - padRatio) / innerRatio, 0, 1);
      const yNorm = clampNumber(1 - (relY - padRatio) / innerRatio, 0, 1);
      return [Math.round(xNorm * 255), Math.round(yNorm * 255)];
    },
    []
  );

  const movePointAt = useCallback(
    (index: number, nextX: number, nextY: number) => {
      if (disabled) return;
      const updated = points.map((p): CurvePoint => [p[0], p[1]]);
      const last = updated.length - 1;
      const y = Math.round(clampNumber(nextY, 0, 255));

      if (index === 0) {
        updated[0] = [0, y];
      } else if (index === last) {
        updated[last] = [255, y];
      } else {
        const minX = updated[index - 1][0] + 2;
        const maxX = updated[index + 1][0] - 2;
        const x = Math.round(clampNumber(nextX, minX, maxX));
        updated[index] = [x, y];
      }
      onChange(activeChannel, updated);
    },
    [activeChannel, disabled, onChange, points]
  );

  const removePointAt = useCallback(
    (index: number) => {
      if (disabled) return;
      if (index <= 0 || index >= points.length - 1) return;
      const next = points.filter((_, i) => i !== index);
      setSelectedIndex(Math.max(0, index - 1));
      onChange(activeChannel, next);
    },
    [activeChannel, disabled, onChange, points]
  );

  const handleCanvasClick = (event: MouseEvent<SVGSVGElement>) => {
    if (disabled) return;
    if ((event.target as Element).getAttribute("data-curve-point") === "true") {
      return;
    }
    const [clickX, clickY] = clientToCurve(event.clientX, event.clientY);

    const nearIdx = points.findIndex(
      ([px, py]) => Math.hypot(px - clickX, py - clickY) < 12
    );
    if (nearIdx >= 0) {
      setSelectedIndex(nearIdx);
      return;
    }

    const clampedX = Math.round(clampNumber(clickX, 2, 253));
    if (points.some(([px]) => Math.abs(px - clampedX) < 3)) {
      return;
    }

    const next: CurvePoint[] = [
      ...points,
      [clampedX, clickY] as CurvePoint,
    ].sort((a, b) => a[0] - b[0]);
    const addedIndex = next.findIndex(([px]) => px === clampedX);
    setSelectedIndex(addedIndex >= 0 ? addedIndex : 0);
    onChange(activeChannel, next);
  };

  const handlePointPointerDown = (
    index: number,
    event: PointerEvent<SVGCircleElement>
  ) => {
    if (disabled) return;
    event.stopPropagation();
    setSelectedIndex(index);
    setDraggingIndex(index);
    if (event.currentTarget.setPointerCapture) {
      try {
        event.currentTarget.setPointerCapture(event.pointerId);
      } catch {
        // jsdom does not implement pointer capture
      }
    }
  };

  const handlePointPointerMove = (
    index: number,
    event: PointerEvent<SVGCircleElement>
  ) => {
    if (draggingIndex !== index || disabled) return;
    event.stopPropagation();
    const [x, y] = clientToCurve(event.clientX, event.clientY);
    movePointAt(index, x, y);
  };

  const handlePointPointerUp = (event: PointerEvent<SVGCircleElement>) => {
    if (draggingIndex === null) return;
    event.stopPropagation();
    setDraggingIndex(null);
    if (event.currentTarget.releasePointerCapture) {
      try {
        event.currentTarget.releasePointerCapture(event.pointerId);
      } catch {
        // jsdom does not implement pointer capture
      }
    }
  };

  const handlePointKeyDown = (
    index: number,
    event: KeyboardEvent<SVGCircleElement>
  ) => {
    if (disabled) return;
    const step = event.shiftKey ? 10 : 1;
    const [cx, cy] = points[index];
    if (event.key === "ArrowUp") {
      event.preventDefault();
      movePointAt(index, cx, cy + step);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      movePointAt(index, cx, cy - step);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      movePointAt(index, cx - step, cy);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      movePointAt(index, cx + step, cy);
    } else if (event.key === "Delete" || event.key === "Backspace") {
      if (index > 0 && index < points.length - 1) {
        event.preventDefault();
        removePointAt(index);
      }
    }
  };

  const handleResetChannel = () => {
    if (disabled) return;
    setSelectedIndex(0);
    onChange(activeChannel, [
      [0, 0],
      [255, 255],
    ]);
  };

  return (
    <div className="flex flex-col gap-3">
      <div
        role="tablist"
        aria-label="Kanal kurva nada"
        className="mw-segmented w-full"
      >
        {CHANNELS.map((ch) => {
          const isActive = ch.key === activeChannel;
          return (
            <button
              key={ch.key}
              type="button"
              role="tab"
              aria-selected={isActive}
              data-active={isActive ? "true" : "false"}
              disabled={disabled}
              onClick={() => {
                setActiveChannel(ch.key);
                setSelectedIndex(0);
              }}
              className="mw-segmented-btn flex-1"
            >
              <span
                aria-hidden="true"
                className="w-[6px] h-[6px] rounded-[2px] shrink-0"
                style={{ background: ch.colorVar }}
              />
              <span>{ch.label}</span>
            </button>
          );
        })}
      </div>

      <div className="flex justify-center">
        <div
          className="w-full max-w-[260px] aspect-square rounded-[8px] overflow-hidden select-none"
          style={{
            background: "var(--bg-plot)",
            border: "1px solid var(--border-hairline)",
            opacity: disabled ? 0.55 : 1,
          }}
        >
          <svg
            ref={svgRef}
            viewBox={`0 0 ${VIEW_SIZE} ${VIEW_SIZE}`}
            className="w-full h-full block"
            style={{ cursor: disabled ? "not-allowed" : "crosshair" }}
            onClick={handleCanvasClick}
            data-testid="curve-editor-svg"
            aria-label={`Editor kurva ${activeMeta.label}`}
          >
            <g transform={`translate(${PLOT_PAD}, ${PLOT_PAD})`}>
              {silhouettePath && (
                <path
                  d={silhouettePath}
                  fill={activeMeta.colorVar}
                  fillOpacity="0.1"
                  className="pointer-events-none"
                />
              )}

              {[0, 0.25, 0.5, 0.75, 1].map((ratio) => {
                const pos = ratio * PLOT_SIZE;
                return (
                  <g key={ratio}>
                    <line
                      x1={pos}
                      y1={0}
                      x2={pos}
                      y2={PLOT_SIZE}
                      stroke="var(--text-secondary)"
                      strokeOpacity="0.14"
                      strokeWidth="1"
                    />
                    <line
                      x1={0}
                      y1={pos}
                      x2={PLOT_SIZE}
                      y2={pos}
                      stroke="var(--text-secondary)"
                      strokeOpacity="0.14"
                      strokeWidth="1"
                    />
                  </g>
                );
              })}

              <line
                x1={0}
                y1={PLOT_SIZE}
                x2={PLOT_SIZE}
                y2={0}
                stroke="var(--text-muted)"
                strokeOpacity="0.35"
                strokeWidth="1"
                strokeDasharray="3 3"
              />

              <path
                d={curvePath}
                fill="none"
                stroke={activeMeta.colorVar}
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
                data-testid="curve-spline-path"
              />

              {points.map(([x, y], index) => {
                const cx = (x / 255) * PLOT_SIZE;
                const cy = (1 - y / 255) * PLOT_SIZE;
                const isSelected =
                  index === safeSelectedIndex || index === draggingIndex;
                const isEndpoint = index === 0 || index === points.length - 1;
                return (
                  <g key={`${index}-${x}`}>
                    <circle
                      cx={cx}
                      cy={cy}
                      r={10}
                      fill="transparent"
                      data-curve-point="true"
                      data-testid={`curve-point-${index}`}
                      tabIndex={disabled ? -1 : 0}
                      role="slider"
                      aria-label={`Titik kurva ${index + 1}, Masuk ${x}, Keluar ${y}`}
                      aria-valuemin={0}
                      aria-valuemax={255}
                      aria-valuenow={y}
                      style={{ cursor: disabled ? "not-allowed" : "grab" }}
                      onPointerDown={(e) => handlePointPointerDown(index, e)}
                      onPointerMove={(e) => handlePointPointerMove(index, e)}
                      onPointerUp={handlePointPointerUp}
                      onDoubleClick={(e) => {
                        e.stopPropagation();
                        if (!isEndpoint) {
                          removePointAt(index);
                        }
                      }}
                      onKeyDown={(e) => handlePointKeyDown(index, e)}
                      onFocus={() => setSelectedIndex(index)}
                    />
                    <circle
                      cx={cx}
                      cy={cy}
                      r={isSelected ? 5 : 4}
                      fill="var(--bg-panel)"
                      stroke={
                        isSelected ? "var(--signal-accent)" : activeMeta.colorVar
                      }
                      strokeWidth="2"
                      className="pointer-events-none"
                    />
                  </g>
                );
              })}
            </g>
          </svg>
        </div>
      </div>

      <div className="flex items-center justify-between h-[28px] gap-2">
        <span
          className="tabular-num text-[11px] leading-[15px]"
          style={{ color: "var(--text-secondary)" }}
          data-testid="curve-coords"
        >
          Masuk {selectedPoint[0]} &nbsp; Keluar {selectedPoint[1]}
        </span>

        <button
          type="button"
          onClick={handleResetChannel}
          disabled={disabled}
          className="mw-btn-ghost h-[28px] px-2"
        >
          <RotateCcw size={14} strokeWidth={1.5} aria-hidden="true" />
          <span>Reset kurva</span>
        </button>
      </div>
    </div>
  );
});
