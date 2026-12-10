import { memo, useMemo } from "react";
import { TriangleAlert } from "lucide-react";

export interface HistogramBins {
  r: number[];
  g: number[];
  b: number[];
  luma: number[];
}

interface HistogramWidgetProps {
  histogram: HistogramBins | null;
  hasImage: boolean;
}

function buildPaths(bins: number[], maxVal: number): { line: string; area: string } {
  if (bins.length === 0 || maxVal <= 0) {
    return { line: "", area: "" };
  }
  const len = bins.length;
  const coords: string[] = [];
  for (let i = 0; i < len; i++) {
    const x = (i / (len - 1)) * 256;
    const norm = Math.min(1, bins[i] / maxVal);
    // Sqrt compression keeps midtone detail visible when shadow/highlight bins spike
    const y = 100 - Math.pow(norm, 0.72) * 92;
    coords.push(`${x.toFixed(1)},${y.toFixed(1)}`);
  }
  const line = `M${coords.join(" L")}`;
  const area = `${line} L256,100 L0,100 Z`;
  return { line, area };
}

export const HistogramWidget = memo(function HistogramWidget({ histogram, hasImage }: HistogramWidgetProps) {
  const computed = useMemo(() => {
    if (!histogram || !hasImage) return null;
    const r = histogram.r ?? [];
    const g = histogram.g ?? [];
    const b = histogram.b ?? [];
    const luma = histogram.luma ?? [];
    if (luma.length === 0) return null;

    // Exclude bins 0 and 255 from peak scaling so clipped extremes do not flatten midtones
    let maxVal = 1;
    for (let i = 2; i < Math.min(254, luma.length); i++) {
      const m = Math.max(r[i] ?? 0, g[i] ?? 0, b[i] ?? 0, luma[i] ?? 0);
      if (m > maxVal) maxVal = m;
    }
    if (maxVal <= 1) {
      for (let i = 0; i < luma.length; i++) {
        const m = Math.max(r[i] ?? 0, g[i] ?? 0, b[i] ?? 0, luma[i] ?? 0);
        if (m > maxVal) maxVal = m;
      }
    }

    const total = luma.reduce((acc, v) => acc + v, 0) || 1;
    const shadowClip = (luma[0] ?? 0) / total > 0.015;
    const highlightClip = (luma[luma.length - 1] ?? 0) / total > 0.015;

    return {
      red: buildPaths(r, maxVal),
      green: buildPaths(g, maxVal),
      blue: buildPaths(b, maxVal),
      luma: buildPaths(luma, maxVal),
      shadowClip,
      highlightClip,
    };
  }, [histogram, hasImage]);

  return (
    <section aria-label="Histogram RGB dan Luminansi" className="px-4 py-3">
      <div className="flex items-center justify-between h-[20px] mb-2">
        <h2
          className="text-[13px] leading-[18px] font-semibold m-0"
          style={{ color: "var(--text-primary)" }}
        >
          Histogram
        </h2>

        <div className="flex items-center gap-3 text-[11px] leading-[15px]">
          <span
            className="inline-flex items-center gap-1"
            style={{
              color: computed?.shadowClip
                ? "var(--status-warning)"
                : "var(--text-muted)",
            }}
            title={
              computed?.shadowClip
                ? "Ada piksel bayangan terpotong di titik hitam"
                : "Bayangan aman"
            }
          >
            {computed?.shadowClip && (
              <TriangleAlert size={12} strokeWidth={1.75} aria-hidden="true" />
            )}
            <span>Bayangan</span>
          </span>
          <span
            className="inline-flex items-center gap-1"
            style={{
              color: computed?.highlightClip
                ? "var(--status-danger)"
                : "var(--text-muted)",
            }}
            title={
              computed?.highlightClip
                ? "Ada piksel highlight terpotong di titik putih"
                : "Highlight aman"
            }
          >
            {computed?.highlightClip && (
              <TriangleAlert size={12} strokeWidth={1.75} aria-hidden="true" />
            )}
            <span>Highlight</span>
          </span>
        </div>
      </div>

      <div
        className="relative w-full h-[96px] rounded-[8px] overflow-hidden"
        style={{
          background: "var(--bg-plot)",
          border: "1px solid var(--border-hairline)",
        }}
      >
        <svg
          viewBox="0 0 256 100"
          preserveAspectRatio="none"
          className="w-full h-full block"
          role="img"
          aria-label={
            computed
              ? "Grafik histogram RGB dan Luma aktif"
              : "Histogram kosong, belum ada foto"
          }
        >
          <line
            x1="64"
            y1="0"
            x2="64"
            y2="100"
            stroke="var(--text-secondary)"
            strokeOpacity="0.16"
            strokeWidth="1"
            vectorEffect="non-scaling-stroke"
          />
          <line
            x1="128"
            y1="0"
            x2="128"
            y2="100"
            stroke="var(--text-secondary)"
            strokeOpacity="0.16"
            strokeWidth="1"
            vectorEffect="non-scaling-stroke"
          />
          <line
            x1="192"
            y1="0"
            x2="192"
            y2="100"
            stroke="var(--text-secondary)"
            strokeOpacity="0.16"
            strokeWidth="1"
            vectorEffect="non-scaling-stroke"
          />
          <line
            x1="0"
            y1="50"
            x2="256"
            y2="50"
            stroke="var(--text-secondary)"
            strokeOpacity="0.08"
            strokeWidth="1"
            vectorEffect="non-scaling-stroke"
          />

          {computed ? (
            <>
              <path
                d={computed.blue.area}
                fill="var(--ch-blue)"
                fillOpacity="0.2"
              />
              <path
                d={computed.green.area}
                fill="var(--ch-green)"
                fillOpacity="0.2"
              />
              <path
                d={computed.red.area}
                fill="var(--ch-red)"
                fillOpacity="0.2"
              />
              <path
                d={computed.blue.line}
                fill="none"
                stroke="var(--ch-blue)"
                strokeWidth="1.25"
                vectorEffect="non-scaling-stroke"
              />
              <path
                d={computed.green.line}
                fill="none"
                stroke="var(--ch-green)"
                strokeWidth="1.25"
                vectorEffect="non-scaling-stroke"
              />
              <path
                d={computed.red.line}
                fill="none"
                stroke="var(--ch-red)"
                strokeWidth="1.25"
                vectorEffect="non-scaling-stroke"
              />
              <path
                d={computed.luma.line}
                fill="none"
                stroke="var(--ch-luma)"
                strokeOpacity="0.78"
                strokeWidth="1.35"
                vectorEffect="non-scaling-stroke"
              />
              {computed.shadowClip && (
                <rect
                  x="2"
                  y="3"
                  width="5"
                  height="5"
                  fill="var(--status-warning)"
                />
              )}
              {computed.highlightClip && (
                <rect
                  x="249"
                  y="3"
                  width="5"
                  height="5"
                  fill="var(--status-danger)"
                />
              )}
            </>
          ) : (
            <line
              x1="0"
              y1="96"
              x2="256"
              y2="96"
              stroke="var(--border-control)"
              strokeOpacity="0.45"
              strokeWidth="1"
              vectorEffect="non-scaling-stroke"
            />
          )}
        </svg>

        {!computed && (
          <div className="absolute inset-0 flex items-center justify-center px-3 text-center pointer-events-none">
            <span
              className="text-[11px] leading-[15px]"
              style={{ color: "var(--text-muted)" }}
            >
              Muat foto untuk melihat histogram
            </span>
          </div>
        )}
      </div>
    </section>
  );
});
