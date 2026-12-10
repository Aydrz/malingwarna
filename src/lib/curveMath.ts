export type CurvePoint = [number, number];

export function clampNumber(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  if (value < min) return min;
  if (value > max) return max;
  return value;
}

export function normalizeCurvePoints(points: readonly CurvePoint[]): CurvePoint[] {
  if (!points || points.length === 0) {
    return [
      [0, 0],
      [255, 255],
    ];
  }

  const byX = new Map<number, number>();
  for (const pt of points) {
    if (!pt || pt.length < 2) continue;
    const x = Math.round(clampNumber(pt[0], 0, 255));
    const y = Math.round(clampNumber(pt[1], 0, 255));
    byX.set(x, y);
  }

  if (byX.size === 0) {
    return [
      [0, 0],
      [255, 255],
    ];
  }

  const sorted: CurvePoint[] = [...byX.entries()].sort((a, b) => a[0] - b[0]);
  if (sorted[0][0] > 0) {
    sorted.unshift([0, sorted[0][1]]);
  }
  if (sorted[sorted.length - 1][0] < 255) {
    sorted.push([255, sorted[sorted.length - 1][1]]);
  }

  return sorted;
}

export function buildMonotoneCurveLut(points: readonly CurvePoint[]): Uint8Array {
  const pts = normalizeCurvePoints(points);
  const lut = new Uint8Array(256);
  const n = pts.length;

  if (n === 1) {
    lut.fill(pts[0][1]);
    return lut;
  }

  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const d = new Float64Array(n - 1);
  for (let i = 0; i < n - 1; i++) {
    d[i] = (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]);
  }

  const m = new Float64Array(n);
  m[0] = d[0];
  m[n - 1] = d[n - 2];
  for (let i = 1; i < n - 1; i++) {
    if (d[i - 1] * d[i] <= 0) {
      m[i] = 0;
    } else {
      m[i] = (d[i - 1] + d[i]) * 0.5;
    }
  }

  for (let i = 0; i < n - 1; i++) {
    if (d[i] === 0) {
      m[i] = 0;
      m[i + 1] = 0;
    } else {
      const a = m[i] / d[i];
      const b = m[i + 1] / d[i];
      const s = a * a + b * b;
      if (s > 9) {
        const tau = 3 / Math.sqrt(s);
        m[i] = tau * a * d[i];
        m[i + 1] = tau * b * d[i];
      }
    }
  }

  let seg = 0;
  for (let x = 0; x < 256; x++) {
    while (seg < n - 2 && x > xs[seg + 1]) {
      seg++;
    }
    const h = xs[seg + 1] - xs[seg];
    if (h <= 0) {
      lut[x] = Math.round(clampNumber(ys[seg], 0, 255));
      continue;
    }
    const t = (x - xs[seg]) / h;
    const t2 = t * t;
    const t3 = t2 * t;
    const y =
      (2 * t3 - 3 * t2 + 1) * ys[seg] +
      (t3 - 2 * t2 + t) * h * m[seg] +
      (-2 * t3 + 3 * t2) * ys[seg + 1] +
      (t3 - t2) * h * m[seg + 1];
    lut[x] = Math.round(clampNumber(y, 0, 255));
  }

  return lut;
}

export function buildCurveSvgPath(
  points: readonly CurvePoint[],
  width: number,
  height: number,
  samples = 64
): string {
  const lut = buildMonotoneCurveLut(points);
  const parts: string[] = [];
  const count = Math.max(8, samples);

  for (let i = 0; i <= count; i++) {
    const xByte = Math.round((i / count) * 255);
    const yByte = lut[xByte];
    const px = ((xByte / 255) * width).toFixed(2);
    const py = ((1 - yByte / 255) * height).toFixed(2);
    parts.push(`${i === 0 ? "M" : "L"}${px},${py}`);
  }

  return parts.join(" ");
}
