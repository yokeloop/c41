//! An edit as the page sends it (web/src/ed/edit.ts says what each control means), checked, and the
//! numbers the engine draws with. The page computes the same numbers from the same text.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crop { pub l: f64, pub t: f64, pub r: f64, pub b: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look { pub key: String, pub amount: f64 }

pub type Points = Vec<[f64; 2]>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Edit {
    pub turn: u8,
    pub angle: f64,
    pub crop: Option<Crop>,
    pub temp: f64, pub tint: f64, pub exposure: f64, pub contrast: f64,
    pub highlights: f64, pub shadows: f64, pub whites: f64, pub blacks: f64,
    pub texture: f64, pub clarity: f64, pub dehaze: f64,
    pub vibrance: f64, pub saturation: f64, pub vignette: f64, pub grain: f64,
    pub look: Option<Look>,
    #[serde(skip_serializing_if = "Option::is_none")] pub scale: Option<u8>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub mixer: BTreeMap<String, [f64; 3]>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub curve: BTreeMap<String, Points>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub calib: BTreeMap<String, f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub halation: Option<f64>,
}

const COLORS: [&str; 8] = ["red", "orange", "yellow", "green", "cyan", "blue", "lavender", "magenta"];
const CALIB: [&str; 7] = ["st", "rh", "rs", "gh", "gs", "bh", "bs"];

impl Edit {
    pub fn check(&self) -> Result<(), &'static str> {
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        let hundred = [self.tint, self.contrast, self.highlights, self.shadows, self.whites, self.blacks, self.texture, self.clarity, self.dehaze, self.vibrance, self.saturation, self.vignette];
        let ok = self.turn < 4 && within(self.angle, -45., 45.) && within(self.temp, -4000., 4000.) && within(self.exposure, -5., 5.) && within(self.grain, 0., 100.) && self.halation.is_none_or(|h| within(h, 0., 100.))
            && hundred.iter().all(|v| within(*v, -100., 100.)) && self.scale.is_none_or(|s| s == 2 || s == 3)
            && self.crop.is_none_or(|c| [c.l, c.t, c.r, c.b].iter().all(|v| within(*v, 0., 1.)) && c.r - c.l >= 0.05 && c.b - c.t >= 0.05)
            && self.look.as_ref().is_none_or(|l| l.key.len() < 60 && l.key.strip_prefix("film:").is_some_and(|n| n.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')) && within(l.amount, 0., 200.))
            && self.mixer.iter().all(|(k, v)| COLORS.contains(&k.as_str()) && v.iter().all(|n| within(*n, -100., 100.)))
            && self.calib.iter().all(|(k, v)| CALIB.contains(&k.as_str()) && within(*v, -100., 100.))
            && self.curve.iter().all(|(k, p)| ["m", "r", "g", "b"].contains(&k.as_str()) && (2..=12).contains(&p.len()) && p.iter().all(|q| within(q[0], 0., 1.) && within(q[1], 0., 1.)) && p.windows(2).all(|w| w[1][0] - w[0][0] >= 0.005));
        if ok { Ok(()) } else { Err("This edit is not one of c41's.") }
    }
    /// The edit without its turn and crop: what one photo can hand to another.
    pub fn settings(&self) -> Edit {
        let s = Edit { turn: 0, angle: 0., crop: None, ..self.clone() };
        // a scale with nothing to measure says nothing
        if (Edit { scale: None, ..s.clone() }) == Edit::default() { Edit::default() } else { s }
    }
    /// This photo's turn and crop under other settings.
    pub fn wearing(&self, look: &Edit) -> Edit {
        Edit { turn: self.turn, angle: self.angle, crop: self.crop, ..look.clone() }
    }
}

/// What the base picture stands for: an ordinary JPEG.
pub const TEMP: f64 = 5000.;
pub const CONTRAST: f64 = 1.5;

pub struct Values {
    pub temperature: f64, pub tint: f64, pub exposure: f64, pub contrast: f64, pub zones: [f64; 9],
    pub texture: f64, pub clarity: f64, pub dehaze: f64, pub vibrance: f64, pub chroma: f64, pub saturation: f64,
    pub halation: f64,
    /// hue in degrees, factors of saturation and brightness
    pub mixer: Option<[[f64; 8]; 3]>,
    /// one curve for all channels together, or one each
    pub curve: Option<Vec<Points>>,
    pub primaries: Option<[[f64; 2]; 3]>,
    pub shadow_tint: f64,
}

const FIRST: [[f64; 9]; 4] = [[0., 0., 0., 0., 0., 0., 0.1, 0.5, 1.], [0., 0., 0., 0., 0., 0.3, 1., 0.6, 0.2], [0., 0., 0., 0.4, 1., 0.4, 0., 0., 0.], [0.8, 1., 1., 0.5, 0.1, 0., 0., 0., 0.]];
const WIDE: [[f64; 9]; 4] = [[0., 0., 0., 0., 0., 0., 0.2, 0.8, 1.5], [0., 0., 0., 0., 0.15, 0.6, 1.2, 1.6, 1.4], [0.3, 0.9, 1.5, 1.7, 1.4, 0.8, 0.2, 0., 0.], [1.8, 1.8, 1.5, 0.9, 0.3, 0., 0., 0., 0.]];
const FULL: [[f64; 9]; 4] = [[0., 0., 0., 0., 0., 0.1, 0.5, 1.2, 2.], [0., 0., 0., 0., 0., 0.3, 1.2, 1.9, 1.9], [0.6, 1.4, 2., 2., 1.9, 1.2, 0.4, 0., 0.], [2., 2., 2., 1.6, 0.8, 0.2, 0., 0., 0.]];

/// The curve through the points: monotone cubic Hermite, flat before the first and after the last.
pub fn curve_at(p: &[[f64; 2]], x: f64) -> f64 {
    let n = p.len();
    if x <= p[0][0] { return p[0][1]; }
    if x >= p[n - 1][0] { return p[n - 1][1]; }
    let d: Vec<f64> = p.windows(2).map(|w| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0])).collect();
    let mut m = vec![0.; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for i in 1..n - 1 { m[i] = if d[i - 1] * d[i] <= 0. { 0. } else { (d[i - 1] + d[i]) / 2. }; }
    for i in 0..n - 1 {
        if d[i] == 0. { m[i] = 0.; m[i + 1] = 0.; continue; }
        let (a, b) = (m[i] / d[i], m[i + 1] / d[i]);
        let q = a * a + b * b;
        if q > 9. { let t = 3. / q.sqrt(); m[i] = t * a * d[i]; m[i + 1] = t * b * d[i]; }
    }
    let mut i = 0;
    while x > p[i + 1][0] { i += 1; }
    let h = p[i + 1][0] - p[i][0];
    let t = (x - p[i][0]) / h;
    let (t2, t3) = (t * t, t * t * t);
    ((2. * t3 - 3. * t2 + 1.) * p[i][1] + (t3 - 2. * t2 + t) * h * m[i] + (-2. * t3 + 3. * t2) * p[i + 1][1] + (t3 - t2) * h * m[i + 1]).clamp(0., 1.)
}

fn curve_scale(d: f64, contrast: f64) -> f64 {
    const GREY: f64 = 0.1845;
    let p = contrast * 1.17;
    let lin = if d <= 0.04045 { d / 12.92 } else { ((d + 0.055) / 1.055).powf(2.4) };
    let y = lin.clamp(1e-5, 0.996);
    (GREY * ((1. - GREY) / GREY).powf(1. / p) * (y / (1. - y)).powf(1. / p) * 0.373).powf(1. / 3.337).min(1.)
}

fn curves(c: &BTreeMap<String, Points>, contrast: f64) -> Vec<Points> {
    const TONES: [f64; 12] = [0.03, 0.07, 0.13, 0.2, 0.28, 0.37, 0.47, 0.57, 0.67, 0.77, 0.86, 0.94];
    let t = |d: f64| curve_scale(d, contrast);
    let of = |f: &dyn Fn(f64) -> f64| -> Points {
        let mut p = vec![[0., if f(0.) <= 0. { 0. } else { t(f(0.)) }]];
        p.extend(TONES.iter().map(|d| [r4(t(*d)), r4(t(f(*d)))]));
        p.push([1., if f(1.) >= 1. { 1. } else { t(f(1.)) }]);
        p
    };
    let all = |x: f64| c.get("m").map_or(x, |p| curve_at(p, x));
    if !["r", "g", "b"].iter().any(|k| c.contains_key(*k)) { return vec![of(&all)]; }
    ["r", "g", "b"].iter().map(|k| of(&|x| { let y = all(x); c.get(*k).map_or(y, |p| curve_at(p, y)) })).collect()
}

fn r4(v: f64) -> f64 { (v * 1e4).round() / 1e4 }

impl Values {
    pub fn of(e: &Edit) -> Self {
        let w = match e.scale { Some(3) => &FULL, Some(2) => &WIDE, _ => &FIRST };
        let s = [e.whites, e.highlights, e.shadows, e.blacks];
        let contrast = r4((CONTRAST * 2f64.powf(e.contrast / 100.)).clamp(0.1, 10.));
        let cal = |k: &str| e.calib.get(k).copied().unwrap_or(0.);
        let mix = |i: usize, f: &dyn Fn(f64) -> f64| std::array::from_fn(|c| r4(f(e.mixer.get(COLORS[c]).map_or(0., |v| v[i]))));
        let pair = |h: &str, s: &str| [r4(cal(h) / 100. * 0.34), r4(2f64.powf(cal(s) / 100.))];
        Self {
            temperature: (TEMP + e.temp).clamp(1667., 25000.).round(), tint: e.tint, exposure: r4(e.exposure), contrast,
            zones: std::array::from_fn(|i| r4((0..4).map(|k| w[k][i] * s[k]).sum::<f64>().mul_add(0.01, 0.).clamp(-2., 2.))),
            texture: e.texture, clarity: e.clarity / 100., dehaze: e.dehaze / 100., vibrance: (e.vibrance / 100.).clamp(-1., 1.),
            chroma: if e.scale == Some(3) { 0. } else { e.saturation / 200. }, saturation: if e.scale == Some(3) { e.saturation / 100. } else { 0. },
            halation: e.halation.unwrap_or(0.),
            mixer: (!e.mixer.is_empty()).then(|| [mix(0, &|v| v * 0.3), mix(1, &|v| 1. + v / 100.), mix(2, &|v| 1. + v * 0.4 / 100.)]),
            curve: (!e.curve.is_empty()).then(|| curves(&e.curve, contrast)),
            primaries: CALIB[1..].iter().any(|k| cal(k) != 0.).then(|| [pair("rh", "rs"), pair("gh", "gs"), pair("bh", "bs")]),
            shadow_tint: cal("st") / 100.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_page_s_text_is_read_and_foreign_text_is_not() {
        let e: Edit = serde_json::from_str(r#"{"turn":1,"angle":-2.5,"crop":{"l":0,"t":0.1,"r":1,"b":0.9},"temp":250,"look":{"key":"film:teal-and-amber","amount":80},"scale":3,"mixer":{"red":[1,2,3]},"curve":{"m":[[0,0.1],[1,1]]},"calib":{"st":5},"halation":40}"#).unwrap();
        assert!(e.check().is_ok());
        for bad in [r#"{"turn":4}"#, r#"{"exposure":9}"#, r#"{"look":{"key":"film:../x","amount":1}}"#, r#"{"crop":{"l":0.5,"t":0,"r":0.51,"b":1}}"#, r#"{"curve":{"m":[[0.5,0],[0.5,1]]}}"#, r#"{"mixer":{"pink":[0,0,0]}}"#] {
            assert!(serde_json::from_str::<Edit>(bad).unwrap().check().is_err(), "{bad}");
        }
        assert!(serde_json::from_str::<Edit>(r#"{"zoom":1}"#).is_err());
    }
}
