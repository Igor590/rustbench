//! CPM animation interpolation, editor animation metadata and animated
//! textures: faithful ports of the relevant classes in
//! `com.tom.cpm.shared.animation` and `com.tom.cpm.shared.editor.anim`
//! (CustomPlayerModels).
//!
//! CPM samples an animation at `step = (time % duration) / duration * frames`
//! through one interpolator per channel: the whole per-frame value array is
//! handed to the interpolator together with a setup operator (rotations are
//! unwrapped so 350 deg -> 10 deg takes the short way around).
//!
//! The numeric kernels live here alongside the editor-format metadata parser
//! (`AnimationsLoaderV1` rules) and the animated-texture compositor
//! (`AnimatedTex` / `AnimatedTexture`); the per-channel animation JSON parsing
//! lives in `app::sample_cpm_animation`.

use std::collections::HashMap;

use serde_json::Value;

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

// ---------------------------------------------------------------------------
// CPM editor animation metadata (`AnimationsLoaderV1` rules)
// ---------------------------------------------------------------------------

/// `VanillaPose` entries in CPM's enum order. File names are matched with
/// `starts_with` in this order, so keep the list aligned with
/// `com.tom.cpm.shared.animation.VanillaPose`. The bool marks poses driven by
/// an `AnimationState` getter (bow pullback, attack time, health, ...) instead
/// of the wall clock.
const VANILLA_POSES: &[(&str, bool)] = &[
    ("custom", false),
    ("standing", false),
    ("walking", false),
    ("running", false),
    ("sneaking", false),
    ("swimming", false),
    ("falling", false),
    ("sleeping", false),
    ("riding", false),
    ("flying", false),
    ("dying", false),
    ("skull_render", false),
    ("global", false),
    ("creative_flying", false),
    ("eating_left", false),
    ("eating_right", false),
    ("retro_swimming", false),
    ("jumping", false),
    ("sneak_walk", false),
    ("punch_left", true),
    ("punch_right", true),
    ("armor_head", false),
    ("armor_body", false),
    ("armor_legs", false),
    ("armor_boots", false),
    ("wearing_elytra", false),
    ("bow_left", true),
    ("bow_right", true),
    ("crossbow_left", false),
    ("crossbow_right", false),
    ("crossbow_ch_left", true),
    ("crossbow_ch_right", true),
    ("trident_left", false),
    ("trident_right", false),
    ("trident_spin", false),
    ("spyglass_left", false),
    ("spyglass_right", false),
    ("holding_left", false),
    ("holding_right", false),
    ("wearing_skull", false),
    ("blocking_left", false),
    ("blocking_right", false),
    ("parrot_left", false),
    ("parrot_right", false),
    ("hurt", false),
    ("on_fire", false),
    ("freezing", false),
    ("on_ladder", false),
    ("climbing_on_ladder", false),
    ("speaking", true),
    ("toot_horn_left", false),
    ("toot_horn_right", false),
    ("in_gui", false),
    ("first_person_mod", false),
    ("voice_muted", false),
    ("vr_first_person", false),
    ("vr_third_person_sitting", false),
    ("vr_third_person_standing", false),
    ("first_person_hand", false),
    ("health", true),
    ("hunger", true),
    ("air", true),
    ("in_menu", false),
    ("invisible", false),
    ("light", true),
    ("head_rotation_yaw", true),
    ("head_rotation_pitch", true),
    ("brush_left", false),
    ("brush_right", false),
    ("crawling", false),
    ("spear_left", false),
    ("spear_right", false),
];

/// CPM editor animation type, derived from the file name prefix (`v_`, `c_`,
/// `g_`) and the `$layer$` / `$value$` / `$pre$` / `$post$` display-name
/// prefixes used by `AnimationsLoaderV1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpmAnimKind {
    Pose,
    CustomPose,
    Gesture,
    Layer,
    ValueLayer,
    Setup,
    Finish,
    Unknown,
}

impl CpmAnimKind {
    pub fn label(self) -> &'static str {
        match self {
            CpmAnimKind::Pose => "POSE",
            CpmAnimKind::CustomPose => "CUSTOM POSE",
            CpmAnimKind::Gesture => "GESTURE",
            CpmAnimKind::Layer => "LAYER",
            CpmAnimKind::ValueLayer => "VALUE LAYER",
            CpmAnimKind::Setup => "PRE",
            CpmAnimKind::Finish => "POST",
            CpmAnimKind::Unknown => "UNKNOWN",
        }
    }

    pub fn is_staged(self) -> bool {
        matches!(self, CpmAnimKind::Setup | CpmAnimKind::Finish)
    }
}

/// Parsed CPM editor animation metadata, matching the defaults used by
/// `AnimationsLoaderV1.loadAnimation`.
#[derive(Clone, Debug, PartialEq)]
pub struct CpmAnimMeta {
    pub kind: CpmAnimKind,
    /// Display name with `$layer$`/`$value$`/`$pre$`/`$post$` stripped; uses
    /// the cleaned file stem when the JSON `name` is empty.
    pub display_name: String,
    pub raw_name: String,
    /// Vanilla pose id (lower-case) when `kind == Pose` and the file name
    /// matched a `VanillaPose` entry.
    pub pose: Option<&'static str>,
    /// The pose/value is driven by a state parameter instead of time.
    pub dynamic_pose: bool,
    pub additive: bool,
    pub looping: bool,
    pub command: bool,
    pub layer_controlled: bool,
    pub must_finish: bool,
    pub hidden: bool,
    pub is_property: bool,
    pub interpolate_value: bool,
    pub priority: i32,
    pub order: i32,
    pub layer_default: f32,
    pub max_value: i32,
    pub group: Option<String>,
}

impl CpmAnimMeta {
    /// True for value layers and dynamic vanilla poses: CPM drives their frame
    /// position from a 0..1 state/value parameter, not from the clock.
    pub fn is_dynamic(&self) -> bool {
        self.kind == CpmAnimKind::ValueLayer || (self.kind == CpmAnimKind::Pose && self.dynamic_pose)
    }

    pub fn dynamic_label(&self) -> &'static str {
        if self.kind == CpmAnimKind::ValueLayer { "Layer value" } else { "Pose parameter" }
    }

    /// Short badge text for lists, e.g. `POSE · BOW_RIGHT` or `VALUE LAYER`.
    pub fn badge(&self) -> String {
        match self.kind {
            CpmAnimKind::Pose => match self.pose {
                Some(p) => format!("POSE · {}", p.to_ascii_uppercase()),
                None => "POSE".to_string(),
            },
            other => other.label().to_string(),
        }
    }

    /// Effective runtime value range: CPM treats `maxValue == 0` as 255.
    pub fn value_max(&self) -> u32 {
        if self.max_value == 0 { 255 } else { self.max_value.max(0) as u32 }
    }
}

/// Human-readable fallback name for CPM animation files without a `name`
/// field: strips the `v_` / `v_global_` prefix and the trailing UUID.
pub fn clean_file_stem(file: &str) -> String {
    let stem = file.rsplit('/').next().unwrap_or(file);
    let stem = stem.strip_suffix(".json").unwrap_or(stem);
    let stem = stem.trim_start_matches("v_global_").trim_start_matches("v_");
    let stem = if let Some((head, _)) = stem.split_once("__") {
        head
    } else if let Some((head, tail)) = stem.rsplit_once('_') {
        if tail.len() == 36 && tail.matches('-').count() == 4 { head } else { stem }
    } else {
        stem
    };
    stem.trim_end_matches('_').to_string()
}

fn json_bool(v: &Value, key: &str, default: bool) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(default)
}

fn json_i32(v: &Value, key: &str, default: i32) -> i32 {
    v.get(key)
        .and_then(|x| {
            x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64)).or_else(|| x.as_str().and_then(|s| s.parse().ok()))
        })
        .map(|n| n as i32)
        .unwrap_or(default)
}

fn json_f32(v: &Value, key: &str, default: f32) -> f32 {
    v.get(key).and_then(|x| x.as_f64()).map(|f| f as f32).unwrap_or(default)
}

/// Classifies a CPM editor animation exactly like `AnimationsLoaderV1`:
/// `v_<pose>...` is a vanilla pose (prefix-matched against `VanillaPose` in
/// enum order), `c_...` a custom pose, and `g_...` a gesture, layer, value
/// layer, setup or finish animation depending on the `name` prefix.
pub fn anim_meta(file: &str, v: &Value) -> CpmAnimMeta {
    let raw_name = v.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
    let base = file.rsplit('/').next().unwrap_or(file);
    let stem = base.strip_suffix(".json").unwrap_or(base);
    let (prefix, rest) = match stem.split_once('_') {
        Some((p, r)) => (p, r),
        None => (stem, ""),
    };

    let mut kind = CpmAnimKind::Unknown;
    let mut display_name = raw_name.clone();
    let mut pose: Option<&'static str> = None;
    let mut dynamic_pose = false;

    match prefix {
        "v" => {
            let pose_name = rest.strip_suffix(".json").unwrap_or(rest);
            for (name, dynamic) in VANILLA_POSES {
                if pose_name.starts_with(name) {
                    pose = Some(*name);
                    dynamic_pose = *dynamic;
                    kind = CpmAnimKind::Pose;
                    break;
                }
            }
        }
        "c" => {
            kind = CpmAnimKind::CustomPose;
        }
        "g" => {
            let (k, stripped) = if let Some(s) = raw_name.strip_prefix("$layer$") {
                (CpmAnimKind::Layer, s)
            } else if let Some(s) = raw_name.strip_prefix("$value$") {
                (CpmAnimKind::ValueLayer, s)
            } else if let Some(s) = raw_name.strip_prefix("$pre$") {
                (CpmAnimKind::Setup, s)
            } else if let Some(s) = raw_name.strip_prefix("$post$") {
                (CpmAnimKind::Finish, s)
            } else {
                (CpmAnimKind::Gesture, raw_name.as_str())
            };
            kind = k;
            display_name = stripped.to_string();
        }
        _ => {}
    }
    if display_name.is_empty() {
        display_name = clean_file_stem(file);
    }

    let group = v
        .get("group")
        .and_then(|g| g.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    CpmAnimMeta {
        kind,
        display_name,
        raw_name,
        pose,
        dynamic_pose,
        additive: json_bool(v, "additive", false),
        looping: json_bool(v, "loop", false),
        command: json_bool(v, "command", false),
        layer_controlled: json_bool(v, "layerControlled", true),
        must_finish: json_bool(v, "mustFinish", false),
        hidden: json_bool(v, "hidden", false),
        is_property: json_bool(v, "isProperty", false),
        interpolate_value: json_bool(v, "interpolateVal", true),
        priority: json_i32(v, "priority", 0),
        order: json_i32(v, "order", 0),
        layer_default: json_f32(v, "layerDefault", 0.0),
        max_value: json_i32(v, "maxValue", 100),
        group,
    }
}

/// CPM's `VanillaPose.DYNAMIC_DURATION_MUL` / `DIVISION` remap used by
/// `EditorAnim.animate` for value layers and state-driven poses: the 0..1
/// parameter becomes `(int)(v * 1000) % 1001 / 1001 * frames`.
pub fn dynamic_step(param: f32, frames: usize) -> f64 {
    if frames == 0 {
        return 0.0;
    }
    const MUL: i64 = 1000;
    const DIV: i64 = 1001;
    let dd = (param.clamp(0.0, 1.0) as f64 * MUL as f64) as i64;
    let remapped = dd.rem_euclid(DIV);
    remapped as f64 / DIV as f64 * frames as f64
}

// ---------------------------------------------------------------------------
// CPM animated textures (`TexturesLoaderV1` / `AnimatedTex` / `AnimatedTexture`)
// ---------------------------------------------------------------------------

/// One animated texture region from `config.json`'s `textures.<sheet>.anim[]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimatedRegion {
    pub frame_time: u32,
    pub frame_count: u32,
    pub start: [i32; 2],
    pub size: [i32; 2],
    pub from: [i32; 2],
    pub an_x: bool,
    pub interpolate: bool,
}

fn parse_i32(v: Option<&Value>) -> i32 {
    v.and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f.round() as i64))).unwrap_or(0) as i32
}

fn parse_vec2i(v: Option<&Value>) -> [i32; 2] {
    let Some(o) = v.and_then(|x| x.as_object()) else { return [0, 0] };
    [parse_i32(o.get("x")), parse_i32(o.get("y"))]
}

/// Parses the `textures` section of a CPM `config.json` into animated regions
/// per texture sheet (`skin`, `cape`, ...). Sheets without regions are omitted.
pub fn animated_regions(textures_section: Option<&Value>) -> HashMap<String, Vec<AnimatedRegion>> {
    let mut out: HashMap<String, Vec<AnimatedRegion>> = HashMap::new();
    let Some(obj) = textures_section.and_then(|s| s.as_object()) else { return out };
    for (sheet, section) in obj {
        let Some(list) = section.get("anim").and_then(|a| a.as_array()) else { continue };
        let mut regions = Vec::new();
        for entry in list {
            let Some(map) = entry.as_object() else { continue };
            let region = AnimatedRegion {
                frame_time: parse_i32(map.get("frameTime")).max(0) as u32,
                frame_count: parse_i32(map.get("frameCount")).max(0) as u32,
                start: parse_vec2i(map.get("start")),
                size: parse_vec2i(map.get("size")),
                from: parse_vec2i(map.get("from")),
                an_x: map.get("anX").and_then(|x| x.as_bool()).unwrap_or(false),
                interpolate: map.get("interpolate").and_then(|x| x.as_bool()).unwrap_or(false),
            };
            regions.push(region);
        }
        if !regions.is_empty() {
            out.insert(sheet.clone(), regions);
        }
    }
    out
}

/// Returns a copy of `base` (RGBA8) with every animated region composited at
/// `time_ms`, mirroring `AnimatedTex.apply` / `AnimatedTexture.copyTexture*`.
pub fn apply_animated_regions(
    base: &[u8],
    width: u32,
    height: u32,
    regions: &[AnimatedRegion],
    time_ms: f64,
) -> Vec<u8> {
    let mut out = base.to_vec();
    if width == 0 || height == 0 || base.len() != (width as usize) * (height as usize) * 4 {
        return out;
    }
    let time = if time_ms.is_finite() { time_ms.max(0.0) } else { 0.0 };
    for region in regions {
        if region.frame_count == 0 || region.frame_time == 0 || region.size[0] <= 0 || region.size[1] <= 0 {
            continue;
        }
        let fc = region.frame_count as i64;
        let ft = region.frame_time as f64;
        let frame = ((time / ft).floor() as i64).rem_euclid(fc);
        if region.interpolate {
            let frac = ((time % ft) / ft) as f32;
            copy_region_interpolated(&mut out, base, width, height, region, frame as f32 + frac);
        } else {
            copy_region_frame(&mut out, base, width, height, region, frame);
        }
    }
    out
}

fn copy_region_frame(dst: &mut [u8], src: &[u8], width: u32, height: u32, r: &AnimatedRegion, frame: i64) {
    let (sx, sy) = (r.size[0] as i64, r.size[1] as i64);
    let ax = if r.an_x { r.from[0] as i64 + sx * frame } else { r.from[0] as i64 };
    let ay = if r.an_x { r.from[1] as i64 } else { r.from[1] as i64 + sy * frame };
    for y in 0..sy {
        let y1 = ay + y;
        let y2 = r.start[1] as i64 + y;
        if y1 < 0 || y1 >= height as i64 || y2 < 0 || y2 >= height as i64 {
            continue;
        }
        for x in 0..sx {
            let x1 = ax + x;
            let x2 = r.start[0] as i64 + x;
            if x1 < 0 || x1 >= width as i64 || x2 < 0 || x2 >= width as i64 {
                continue;
            }
            let si = ((y1 as u32 * width + x1 as u32) * 4) as usize;
            let di = ((y2 as u32 * width + x2 as u32) * 4) as usize;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

fn copy_region_interpolated(
    dst: &mut [u8],
    src: &[u8],
    width: u32,
    height: u32,
    r: &AnimatedRegion,
    t: f32,
) {
    let fc = r.frame_count as i64;
    let frame = (t.floor() as i64).rem_euclid(fc);
    let next = (frame + 1) % fc;
    let sub = 1.0 - (t - t.floor());
    let (sx, sy) = (r.size[0] as i64, r.size[1] as i64);
    let (axf, axs, ayf, ays) = if r.an_x {
        (
            r.from[0] as i64 + sx * frame,
            r.from[0] as i64 + sx * next,
            r.from[1] as i64,
            r.from[1] as i64,
        )
    } else {
        (
            r.from[0] as i64,
            r.from[0] as i64,
            r.from[1] as i64 + sy * frame,
            r.from[1] as i64 + sy * next,
        )
    };
    let mix = |a: u8, b: u8| -> u8 { (sub * a as f32 + (1.0 - sub) * b as f32).clamp(0.0, 255.0) as u8 };
    for y in 0..sy {
        let yf = ayf + y;
        let ys = ays + y;
        let y2 = r.start[1] as i64 + y;
        if yf < 0 || yf >= height as i64 || ys < 0 || ys >= height as i64 || y2 < 0 || y2 >= height as i64 {
            continue;
        }
        for x in 0..sx {
            let xf = axf + x;
            let xs = axs + x;
            let x2 = r.start[0] as i64 + x;
            if xf < 0 || xf >= width as i64 || xs < 0 || xs >= width as i64 || x2 < 0 || x2 >= width as i64 {
                continue;
            }
            let fi = ((yf as u32 * width + xf as u32) * 4) as usize;
            let si = ((ys as u32 * width + xs as u32) * 4) as usize;
            let di = ((y2 as u32 * width + x2 as u32) * 4) as usize;
            dst[di] = mix(src[fi], src[si]);
            dst[di + 1] = mix(src[fi + 1], src[si + 1]);
            dst[di + 2] = mix(src[fi + 2], src[si + 2]);
            dst[di + 3] = src[fi + 3];
        }
    }
}
