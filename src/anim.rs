//! CPM animation interpolation: faithful port of the interpolator classes in
//! `com.tom.cpm.shared.animation.interpolator` (CustomPlayerModels).
//!
//! CPM samples an animation at `step = (time % duration) / duration * frames`
//! through one interpolator per channel: the whole per-frame value array is
//! handed to the interpolator together with a setup operator (rotations are
//! unwrapped so 350 deg -> 10 deg takes the short way around).
//!
//! This module only implements the numeric kernels; the animation JSON
//! parsing lives in `app::sample_cpm_animation`.

/// Interpolator kinds supported by CPM (`InterpolatorType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpKind {
    PolyLoop,
    PolySingle,
    LinearLoop,
    LinearSingle,
    NoInterpolate,
    TrigLoop,
    TrigSingle,
}

impl InterpKind {
    pub const ALL: [InterpKind; 7] = [
        InterpKind::PolyLoop,
        InterpKind::PolySingle,
        InterpKind::LinearLoop,
        InterpKind::LinearSingle,
        InterpKind::NoInterpolate,
        InterpKind::TrigLoop,
        InterpKind::TrigSingle,
    ];

    /// JSON name used by CPM (`interpolator` field, lower case).
    pub fn json_name(self) -> &'static str {
        match self {
            InterpKind::PolyLoop => "poly_loop",
            InterpKind::PolySingle => "poly_single",
            InterpKind::LinearLoop => "linear_loop",
            InterpKind::LinearSingle => "linear_single",
            InterpKind::NoInterpolate => "no_interpolate",
            InterpKind::TrigLoop => "trig_loop",
            InterpKind::TrigSingle => "trig_single",
        }
    }

    /// Parses the CPM `interpolator` field; defaults to `poly_loop`, the same
    /// default the CPM `AnimationsLoaderV1` loader uses when it is missing.
    pub fn from_json(s: Option<&str>) -> Self {
        match s.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("poly_single") => InterpKind::PolySingle,
            Some("linear_loop") => InterpKind::LinearLoop,
            Some("linear_single") => InterpKind::LinearSingle,
            Some("no_interpolate") => InterpKind::NoInterpolate,
            Some("trig_loop") => InterpKind::TrigLoop,
            Some("trig_single") => InterpKind::TrigSingle,
            _ => InterpKind::PolyLoop,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            InterpKind::PolyLoop => "Polynomial Spline (Loop)",
            InterpKind::PolySingle => "Polynomial Spline (Single)",
            InterpKind::LinearLoop => "Linear (Loop)",
            InterpKind::LinearSingle => "Linear (Single)",
            InterpKind::NoInterpolate => "Step (No Interpolation)",
            InterpKind::TrigLoop => "Trigonometric (Loop)",
            InterpKind::TrigSingle => "Trigonometric (Single)",
        }
    }

    fn wraps(self) -> bool {
        matches!(self, InterpKind::PolyLoop | InterpKind::LinearLoop | InterpKind::TrigLoop)
    }

    fn is_spline(self) -> bool {
        matches!(self, InterpKind::PolyLoop | InterpKind::PolySingle)
    }
}

/// Rotation unwrapping operator (`com.tom.cpm.shared.util.RotationInterpolator`).
/// Added multiples of a full turn keep consecutive angles on the same branch
/// so that e.g. 350 deg -> 10 deg interpolates through 360 deg.
#[derive(Clone, Copy, Debug)]
pub struct RotationUnwrap {
    full: f64,
    prev: Option<f64>,
    mul: f64,
}

impl RotationUnwrap {
    pub fn new(full_turn: f64) -> Self {
        Self { full: full_turn, prev: None, mul: 0.0 }
    }

    /// `RotationInterpolator.createRad()`: values are in radians.
    pub fn radians() -> Self {
        Self::new(std::f64::consts::TAU)
    }

    pub fn apply(&mut self, value: f64) -> f64 {
        let Some(prev) = self.prev else {
            self.prev = Some(value);
            return value;
        };
        let v1 = (value - prev).abs();
        let v2 = (self.full - prev + value).abs();
        let v3 = (self.full + prev - value).abs();
        self.prev = Some(value);
        if v1 < v2 && v1 < v3 {
            value + self.mul
        } else if v1 > v2 && v2 < v3 {
            self.mul += self.full;
            value + self.mul
        } else if v1 > v3 && v2 > v3 {
            self.mul -= self.full;
            value + self.mul
        } else {
            value
        }
    }
}

/// Natural cubic spline through `ys` placed at consecutive integer abscissae
/// `x0, x0 + 1, ...` (Apache Commons Math `SplineInterpolator` as bundled by
/// CPM: zero second derivative at both ends).
#[derive(Clone, Debug)]
pub struct NaturalSpline {
    b: Vec<f64>,
    c: Vec<f64>,
    d: Vec<f64>,
    y: Vec<f64>,
    x0: f64,
}

impl NaturalSpline {
    pub fn new(x0: f64, ys: &[f64]) -> Self {
        let m = ys.len().max(2);
        let mut y = ys.to_vec();
        while y.len() < m {
            y.push(*y.last().unwrap_or(&0.0));
        }
        let n = m - 1; // number of intervals
        // Uniform spacing h = 1 throughout.
        let mut mu = vec![0.0f64; n];
        let mut z = vec![0.0f64; m];
        for i in 1..n {
            let denom = 4.0 - mu[i - 1];
            mu[i] = 1.0 / denom;
            z[i] = (3.0 * (y[i + 1] - 2.0 * y[i] + y[i - 1]) - z[i - 1]) / denom;
        }
        let mut b = vec![0.0f64; n];
        let mut c = vec![0.0f64; m];
        let mut d = vec![0.0f64; n];
        for j in (0..n).rev() {
            c[j] = z[j] - mu[j] * c[j + 1];
            b[j] = (y[j + 1] - y[j]) - (c[j + 1] + 2.0 * c[j]) / 3.0;
            d[j] = (c[j + 1] - c[j]) / 3.0;
        }
        Self { b, c, d, y, x0 }
    }

    /// Evaluates the spline at `t` (clamped to the spline's domain).
    pub fn eval(&self, t: f64) -> f64 {
        let n = self.b.len();
        if n == 0 {
            return *self.y.first().unwrap_or(&0.0);
        }
        let rel = (t - self.x0).clamp(0.0, n as f64);
        let i = (rel.floor() as usize).min(n - 1);
        let u = rel - i as f64;
        self.y[i] + u * (self.b[i] + u * (self.c[i] + u * self.d[i]))
    }
}

fn lerp_f64(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// CPM `MathHelper.trigInt`.
fn trig_int(t: f64, prev: f64, next: f64) -> f64 {
    prev + (t * std::f64::consts::FRAC_PI_2).sin() * (next - prev)
}

/// Pre-processed per-frame values of one channel, ready to be sampled.
#[derive(Clone, Debug)]
pub enum ChannelValues {
    /// Plain values (position, scale, colour).
    Plain(Vec<f64>),
    /// Rotations in degrees: converted to radians and unwrapped during setup,
    /// the sampled result is converted back to degrees.
    Rotation(Vec<f64>),
}

fn pad_single(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    (0..n + 2)
        .map(|j| values[(j as i64 - 1).clamp(0, n as i64 - 1) as usize])
        .collect()
}

fn pad_loop(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    (0..n + 5).map(|j| values[(j + n - 2) % n]).collect()
}

fn setup_rotation(values_deg: &[f64], kind: InterpKind) -> Vec<f64> {
    let n = values_deg.len();
    let mut unwrap = RotationUnwrap::radians();
    let rad = |v: f64| v.to_radians();
    if n == 0 {
        return Vec::new();
    }
    match kind {
        InterpKind::NoInterpolate => values_deg.iter().map(|v| rad(*v)).collect(),
        InterpKind::PolyLoop => {
            // PolynomialSplineLoopInterpolator.init:
            //   setup(values[0]); setup(values[N-1]);
            //   y[j] = setup(values[(j + N - 2) % N]), j = 0 .. N + 4
            let mut out = Vec::with_capacity(n + 5);
            let _ = unwrap.apply(rad(values_deg[0]));
            let _ = unwrap.apply(rad(values_deg[n - 1]));
            for j in 0..n + 5 {
                out.push(unwrap.apply(rad(values_deg[(j + n - 2) % n])));
            }
            out
        }
        InterpKind::LinearLoop | InterpKind::TrigLoop => {
            // LinearLoopInterpolator.init:
            //   setup(values[(N-2)%N]); setup(values[(N-1)%N]);
            //   this.values[i] = setup(values[i])
            let _ = unwrap.apply(rad(values_deg[(n + n - 2) % n]));
            let _ = unwrap.apply(rad(values_deg[(n + n - 1) % n]));
            values_deg.iter().map(|v| unwrap.apply(rad(*v))).collect()
        }
        InterpKind::LinearSingle | InterpKind::TrigSingle => {
            values_deg.iter().map(|v| unwrap.apply(rad(*v))).collect()
        }
        InterpKind::PolySingle => {
            // PolynomialSplineInterpolator.init: x = -1 .. N, y = clamped values.
            let mut out = Vec::with_capacity(n + 2);
            for j in 0..n + 2 {
                let idx = (j as i64 - 1).clamp(0, n as i64 - 1) as usize;
                out.push(unwrap.apply(rad(values_deg[idx])));
            }
            out
        }
    }
}

/// Samples one channel at `step` (CPM's frame-space time in `[0, N]`).
pub fn sample_channel(values: &ChannelValues, kind: InterpKind, step: f64) -> f64 {
    match values {
        ChannelValues::Plain(raw) => sample_plain(raw, kind, step),
        ChannelValues::Rotation(deg) => {
            // `prepared` is in radians, already padded for the spline kinds.
            let prepared = setup_rotation(deg, kind);
            let out = sample_prepared(&prepared, kind, step, deg.len());
            out.to_degrees()
        }
    }
}

fn sample_plain(values: &[f64], kind: InterpKind, step: f64) -> f64 {
    match kind {
        InterpKind::PolyLoop => {
            if values.is_empty() {
                return 0.0;
            }
            NaturalSpline::new(-2.0, &pad_loop(values)).eval(step)
        }
        InterpKind::PolySingle => {
            if values.is_empty() {
                return 0.0;
            }
            NaturalSpline::new(-1.0, &pad_single(values)).eval(step)
        }
        _ => sample_prepared(values, kind, step, values.len()),
    }
}

/// Evaluates the non-spline interpolators, and the spline kinds over already
/// padded rotation arrays. `frames` is the unpadded frame count N.
fn sample_prepared(prepared: &[f64], kind: InterpKind, step: f64, frames: usize) -> f64 {
    let n = frames;
    if n == 0 || prepared.is_empty() {
        return 0.0;
    }
    match kind {
        InterpKind::NoInterpolate => {
            let idx = ((step.floor() as i64).rem_euclid(n as i64)) as usize;
            prepared[idx.min(prepared.len() - 1)]
        }
        InterpKind::LinearLoop | InterpKind::TrigLoop => {
            if n == 1 {
                return prepared[0];
            }
            let f = step.floor();
            let i0 = (f as i64).rem_euclid(n as i64) as usize;
            let i1 = (i0 + 1) % n;
            let t = step - f;
            if matches!(kind, InterpKind::TrigLoop) {
                trig_int(t, prepared[i0], prepared[i1])
            } else {
                lerp_f64(prepared[i0], prepared[i1], t)
            }
        }
        InterpKind::LinearSingle | InterpKind::TrigSingle => {
            if n == 1 {
                return prepared[0];
            }
            let v = step / n as f64 * (n - 1) as f64;
            let f = v.floor();
            let i0 = (f as usize).min(n - 1);
            let i1 = (i0 + 1).min(n - 1);
            let t = v - f;
            if matches!(kind, InterpKind::TrigSingle) {
                trig_int(t, prepared[i0], prepared[i1])
            } else {
                lerp_f64(prepared[i0], prepared[i1], t)
            }
        }
        InterpKind::PolySingle => NaturalSpline::new(-1.0, prepared).eval(step),
        InterpKind::PolyLoop => NaturalSpline::new(-2.0, prepared).eval(step),
    }
}

/// Convenience wrapper used by tests and by the generic Blockbench animation
/// reader: true when the interpolator wraps around the frame ring.
pub fn is_looping(kind: InterpKind) -> bool {
    kind.wraps()
}

/// True when the kind computes a cubic spline over the whole frame array.
pub fn is_spline(kind: InterpKind) -> bool {
    kind.is_spline()
}
