use std::collections::BTreeMap;

/// Sorts points ascending by x (keeping last y on duplicates) and anchors x = 0 and x = 255.
pub fn normalize_curve(points: &[[u8; 2]]) -> Vec<[u8; 2]> {
    if points.is_empty() {
        return vec![[0, 0], [255, 255]];
    }

    let mut by_x: BTreeMap<u8, u8> = BTreeMap::new();
    for &[x, y] in points {
        by_x.insert(x, y);
    }

    let mut sorted: Vec<[u8; 2]> = by_x.into_iter().map(|(x, y)| [x, y]).collect();
    if sorted[0][0] > 0 {
        let first_y = sorted[0][1];
        sorted.insert(0, [0, first_y]);
    }
    if sorted[sorted.len() - 1][0] < 255 {
        let last_y = sorted[sorted.len() - 1][1];
        sorted.push([255, last_y]);
    }
    sorted
}

/// Drops non-finite points, clamps to 0..=255, and normalizes.
pub fn normalize_curve_f32(points: &[(f32, f32)]) -> Vec<[u8; 2]> {
    let mut cleaned = Vec::with_capacity(points.len());
    for &(raw_x, raw_y) in points {
        if !raw_x.is_finite() || !raw_y.is_finite() {
            continue;
        }
        let x = raw_x.clamp(0.0, 255.0).round() as u8;
        let y = raw_y.clamp(0.0, 255.0).round() as u8;
        cleaned.push([x, y]);
    }
    normalize_curve(&cleaned)
}

/// Fritsch-Carlson monotone cubic Hermite spline.
#[derive(Debug, Clone)]
pub struct MonotoneCurve {
    xs: Vec<f64>,
    ys: Vec<f64>,
    tangents: Vec<f64>,
}

impl MonotoneCurve {
    pub fn from_points(points: &[[u8; 2]]) -> Self {
        let pts = normalize_curve(points);
        let n = pts.len();
        let xs: Vec<f64> = pts.iter().map(|p| f64::from(p[0])).collect();
        let ys: Vec<f64> = pts.iter().map(|p| f64::from(p[1])).collect();

        if n <= 1 {
            return Self {
                xs,
                ys,
                tangents: vec![0.0; n],
            };
        }

        let mut slopes = vec![0.0_f64; n - 1];
        for i in 0..(n - 1) {
            let dx = xs[i + 1] - xs[i];
            slopes[i] = if dx > 0.0 {
                (ys[i + 1] - ys[i]) / dx
            } else {
                0.0
            };
        }

        let mut m = vec![0.0_f64; n];
        m[0] = slopes[0];
        m[n - 1] = slopes[n - 2];
        for i in 1..(n - 1) {
            if slopes[i - 1] * slopes[i] <= 0.0 {
                m[i] = 0.0;
            } else {
                m[i] = (slopes[i - 1] + slopes[i]) * 0.5;
            }
        }

        // Fritsch-Carlson monotonicity clamp
        for i in 0..(n - 1) {
            if slopes[i] == 0.0 {
                m[i] = 0.0;
                m[i + 1] = 0.0;
            } else {
                let a = m[i] / slopes[i];
                let b = m[i + 1] / slopes[i];
                let s = a * a + b * b;
                if s > 9.0 {
                    let tau = 3.0 / s.sqrt();
                    m[i] = tau * a * slopes[i];
                    m[i + 1] = tau * b * slopes[i];
                }
            }
        }

        Self {
            xs,
            ys,
            tangents: m,
        }
    }

    /// Evaluates at normalized x in 0.0..=1.0, returning 0.0..=1.0.
    pub fn eval(&self, x_norm: f32) -> f32 {
        let x = f64::from(if x_norm.is_finite() {
            x_norm.clamp(0.0, 1.0)
        } else {
            0.0
        }) * 255.0;

        let n = self.xs.len();
        if n == 0 {
            return x_norm.clamp(0.0, 1.0);
        }
        if n == 1 || x <= self.xs[0] {
            return (self.ys[0] / 255.0).clamp(0.0, 1.0) as f32;
        }
        if x >= self.xs[n - 1] {
            return (self.ys[n - 1] / 255.0).clamp(0.0, 1.0) as f32;
        }

        let seg = match self
            .xs
            .binary_search_by(|v| v.partial_cmp(&x).unwrap_or(std::cmp::Ordering::Equal))
        {
            Ok(idx) => return (self.ys[idx] / 255.0).clamp(0.0, 1.0) as f32,
            Err(insert_idx) => insert_idx.saturating_sub(1).min(n - 2),
        };

        let h = self.xs[seg + 1] - self.xs[seg];
        if h <= 0.0 {
            return (self.ys[seg] / 255.0).clamp(0.0, 1.0) as f32;
        }
        let t = (x - self.xs[seg]) / h;
        let t2 = t * t;
        let t3 = t2 * t;
        let y = (2.0 * t3 - 3.0 * t2 + 1.0) * self.ys[seg]
            + (t3 - 2.0 * t2 + t) * h * self.tangents[seg]
            + (-2.0 * t3 + 3.0 * t2) * self.ys[seg + 1]
            + (t3 - t2) * h * self.tangents[seg + 1];

        (y / 255.0).clamp(0.0, 1.0) as f32
    }
}

pub fn eval_monotone_curve(points: &[[u8; 2]], x_norm: f32) -> f32 {
    MonotoneCurve::from_points(points).eval(x_norm)
}

pub fn build_curve_lut_256(points: &[[u8; 2]]) -> [f32; 256] {
    let curve = MonotoneCurve::from_points(points);
    let mut lut = [0.0_f32; 256];
    for (i, slot) in lut.iter_mut().enumerate() {
        *slot = curve.eval(i as f32 / 255.0);
    }
    lut
}

pub fn build_curve_lut_1024(points: &[[u8; 2]]) -> Vec<f32> {
    let curve = MonotoneCurve::from_points(points);
    let mut lut = Vec::with_capacity(1024);
    for i in 0..1024 {
        lut.push(curve.eval(i as f32 / 1023.0));
    }
    lut
}

#[inline]
pub fn sample_lut(lut: &[f32], x: f32) -> f32 {
    if lut.is_empty() {
        return x.clamp(0.0, 1.0);
    }
    let last = lut.len() - 1;
    let clamped = if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pos = clamped * (last as f32);
    let lo = (pos.floor() as usize).min(last);
    let hi = (lo + 1).min(last);
    let frac = pos - (lo as f32);
    lut[lo] * (1.0 - frac) + lut[hi] * frac
}
