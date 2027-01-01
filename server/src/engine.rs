//! The page's engine (web/src/ed/gl) in numbers: the same steps in the same order, at any size.
//! A change of one is a change of the other.
//! Parts follow darktable's colorbalancergb, sigmoid and hazeremoval (GPL-3.0-or-later).
use crate::edit::{CONTRAST, Edit, TEMP, Values, curve_at};
use image::RgbImage;
use rayon::prelude::*;

/// Part of a print's mark: a new number when the pictures change.
pub const ENGINE: u32 = 1;
/// The same for what only grain does: counts for edits that have it.
pub const GRAIN: u32 = 2;

type V = [f32; 3];
/// Rows.
type M = [[f32; 3]; 3];
const GREY: f32 = 0.1845;
const POWER: f32 = 1.17;

fn mul(m: &M, v: V) -> V { std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2]) }
fn mm(a: &M, b: &M) -> M { std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum())) }
fn inv(m: &M) -> M {
    let c = |a: usize, b: usize, c: usize, d: usize| m[a][b] as f64 * m[c][d] as f64;
    let det = m[0][0] as f64 * (c(1, 1, 2, 2) - c(1, 2, 2, 1)) - m[0][1] as f64 * (c(1, 0, 2, 2) - c(1, 2, 2, 0)) + m[0][2] as f64 * (c(1, 0, 2, 1) - c(1, 1, 2, 0));
    let r = [[c(1, 1, 2, 2) - c(1, 2, 2, 1), c(0, 2, 2, 1) - c(0, 1, 2, 2), c(0, 1, 1, 2) - c(0, 2, 1, 1)], [c(1, 2, 2, 0) - c(1, 0, 2, 2), c(0, 0, 2, 2) - c(0, 2, 2, 0), c(0, 2, 1, 0) - c(0, 0, 1, 2)], [c(1, 0, 2, 1) - c(1, 1, 2, 0), c(0, 1, 2, 0) - c(0, 0, 2, 1), c(0, 0, 1, 1) - c(0, 1, 1, 0)]];
    r.map(|x| x.map(|v| (v / det) as f32))
}
fn to_lin(c: f32) -> f32 { if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
fn to_srgb(c: f32) -> f32 { let c = c.clamp(0., 1.); if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1. / 2.4) - 0.055 } }
fn luma(c: V) -> f32 { c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722 }
fn k_of(p: f32) -> f32 { GREY * ((1. - GREY) / GREY).powf(1. / p) }
fn uncurve(y: f32, p: f32) -> f32 { let y = y.clamp(1e-5, 0.996); k_of(p) * (y / (1. - y)).powf(1. / p) }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }

const TO_LMS: M = [[0.412_221_47, 0.536_332_55, 0.051_445_995], [0.211_903_5, 0.680_699_5, 0.107_396_96], [0.088_302_46, 0.281_718_85, 0.629_978_7]];
const TO_LAB: M = [[0.210_454_26, 0.793_617_8, -0.004_072_047], [1.977_998_5, -2.428_592_2, 0.450_593_7], [0.025_904_037, 0.782_771_77, -0.808_675_77]];
const TO_2020: M = [[0.6274, 0.3293, 0.0433], [0.0691, 0.9195, 0.0114], [0.0164, 0.088, 0.8956]];
const FROM_2020: M = [[1.6605, -0.5876, -0.0728], [-0.1246, 1.1329, -0.0083], [-0.0182, -0.1006, 1.1187]];
const XYZ: M = [[0.412_456_4, 0.357_576_1, 0.180_437_5], [0.212_672_9, 0.715_152_2, 0.072_175], [0.019_333_9, 0.119_192, 0.950_304_1]];
const LMS06: M = [[0.257_085, 0.859_943, -0.031_061], [-0.394_427, 1.1758, 0.106_423], [0.064_856, -0.07625, 0.559_067]];
const GRADE: M = [[1.087_719_3, -0.666_666_7, 0.020_618_6], [-0.087_719_3, 1.666_666_7, -0.051_546_4], [0., 0., 1.030_927_8]];
const WHITE: V = [0.219_021_43, 0.543_713_98, 0.237_264_59];

const PRIM_HUE: [[f64; 9]; 3] = [[-0.0576, 0.0496, 0.0056, 0.0227, -0.038, 0.0137, -0.0286, -0.0164, 0.0407], [0.175, -0.1647, -0.0001, 0.0296, -0.0132, -0.0139, 0.0118, 0.0415, -0.0441], [-0.2219, 0.0333, 0.163, -0.0314, 0.0856, -0.0554, -0.01, -0.0117, 0.0195]];
const PRIM_PURITY: [[f64; 9]; 3] = [[0.0032, -0.0139, 0.0073, -0.0536, 0.041, 0.0122, -0.0226, -0.0209, 0.0163], [0.1146, -0.1169, 0.0063, 0.0258, -0.0381, 0.0125, 0.008, -0.0496, 0.0216], [0.1929, -0.0778, -0.0988, 0.0442, 0.0701, -0.1073, 0.0166, -0.0142, -0.0029]];

fn white_of(k: f64) -> [f64; 3] {
    let t = k.clamp(1667., 25000.);
    let x = if t >= 4000. {
        if t <= 7000. { -4.607e9 / t.powi(3) + 2.9678e6 / t.powi(2) + 99.11 / t + 0.244063 } else { -2.0064e9 / t.powi(3) + 1.9018e6 / t.powi(2) + 247.48 / t + 0.23704 }
    } else { -0.2661239e9 / t.powi(3) - 0.2343589e6 / t.powi(2) + 877.6956 / t + 0.17991 };
    let y = if t >= 4000. { -3. * x * x + 2.87 * x - 0.275 } else if t >= 2222. { -0.9549476 * x.powi(3) - 1.37418593 * x * x + 2.09137015 * x - 0.16748867 } else { -1.1063814 * x.powi(3) - 1.3481102 * x * x + 2.18555832 * x - 0.20219683 };
    let (xx, z) = (x / y, (1. - x - y) / y);
    let (r, g, b) = (3.2406 * xx - 1.5372 - 0.4986 * z, -0.9689 * xx + 1.8758 + 0.0415 * z, 0.0557 * xx - 0.204 + 1.057 * z);
    [r / g, 1., b / g]
}
fn wb_gains(to: f64, tint: f64) -> V {
    let (a, b) = (white_of(TEMP), white_of(to));
    let f = |i: usize| (a[i] / b[i]).powf(1.05).clamp(0.25, 4.);
    let g = [f(0), 2f64.powf(-tint * 0.0054), f(2)];
    let y = 0.2126 * g[0] + 0.7152 * g[1] + 0.0722 * g[2];
    g.map(|v| (v / y) as f32)
}

/// A small picture read anywhere between its pixels, the edges held.
struct Soft { w: usize, h: usize, px: Vec<V> }
impl Soft {
    fn of(p: &RgbImage) -> Self { Self { w: p.width() as usize, h: p.height() as usize, px: p.pixels().map(|c| c.0.map(|v| v as f32 / 255.)).collect() } }
    fn at(&self, u: f32, v: f32) -> V {
        let (x, y) = (u * self.w as f32 - 0.5, v * self.h as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let c = |i: f32, n: usize| (i.max(0.) as usize).min(n - 1);
        let (a, b, t, d) = (c(x0, self.w), c(x0 + 1., self.w), c(y0, self.h), c(y0 + 1., self.h));
        let g = |x: usize, y: usize| self.px[y * self.w + x];
        let (p, q, r, s) = (g(a, t), g(b, t), g(a, d), g(b, d));
        std::array::from_fn(|i| mix(mix(p[i], q[i], fx), mix(r[i], s[i], fx), fy))
    }
    fn map(&mut self, f: impl Fn(f32) -> f32) { for p in &mut self.px { *p = p.map(&f); } }
}
/// A Gaussian of `sigma` pixels, both ways.
fn gauss(s: &Soft, sigma: f32) -> Soft {
    let n = (sigma * 3.).ceil() as i64;
    let k: Vec<f32> = (-n..=n).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
    let sum: f32 = k.iter().sum();
    let pass = |s: &Soft, dx: i64, dy: i64| Soft { w: s.w, h: s.h, px: (0..s.w * s.h).into_par_iter().map(|i| {
        let (x, y) = ((i % s.w) as i64, (i / s.w) as i64);
        let mut o = [0f32; 3];
        for (j, g) in k.iter().enumerate() {
            let d = j as i64 - n;
            let p = s.px[((y + d * dy).clamp(0, s.h as i64 - 1) as usize) * s.w + (x + d * dx).clamp(0, s.w as i64 - 1) as usize];
            for c in 0..3 { o[c] += p[c] * g; }
        }
        o.map(|v| v / sum)
    }).collect() };
    pass(&pass(s, 1, 0), 0, 1)
}
fn small(base: &RgbImage, w: u32, h: u32) -> Soft { Soft::of(&image::imageops::resize(base, w.max(4), h.max(4), image::imageops::FilterType::Triangle)) }
fn blurred(base: &RgbImage, div: f32, px: f32) -> Soft {
    gauss(&small(base, (base.width() as f32 / div).round() as u32, (base.height() as f32 / div).round() as u32), px)
}

/// A film table: `n` slices of `n`×`n` side by side.
pub struct Film { n: usize, px: Vec<V> }
impl Film {
    pub fn of(p: &RgbImage) -> Option<Self> { let n = p.height() as usize; (n > 1 && p.width() as usize == n * n).then(|| Self { n, px: Soft::of(p).px }) }
    fn at(&self, c: V) -> V {
        let n = self.n;
        let s = c.map(|v| v.clamp(0., 1.) * (n - 1) as f32);
        let lo = s.map(|v| v.floor());
        let f: V = std::array::from_fn(|i| s[i] - lo[i]);
        let a = lo.map(|v| v as usize);
        let b = a.map(|v| (v + 1).min(n - 1));
        let g = |r: usize, gr: usize, bl: usize| self.px[gr * n * n + bl * n + r];
        std::array::from_fn(|i| {
            let z = |bl: usize| mix(mix(g(a[0], a[1], bl)[i], g(b[0], a[1], bl)[i], f[0]), mix(g(a[0], b[1], bl)[i], g(b[0], b[1], bl)[i], f[0]), f[1]);
            mix(z(a[2]), z(b[2]), f[2])
        })
    }
}

/// Everything about the tone that is the same for the whole picture.
struct Tone {
    v: Values, wb: V, ev: f32, c0: f32, c1: f32, k1: f32, zones: [f32; 9],
    wide: Option<Soft>, fine: Option<Soft>, air: V, haze_min: f32, dehaze: f32, clarity: f32, detail: f32,
    prim: Option<M>, lift: V, halo: Option<Soft>, curves: Vec<Vec<f32>>, film: Option<(Film, f32)>,
    lms_i: M, lab_i: M, grade_i: M, lms06_i: M, xyz_i: M,
}

fn ambient(base: &RgbImage, p: f32) -> (V, f32) {
    let k = 240. / base.width().max(base.height()) as f32;
    let s = small(base, (base.width() as f32 * k).round() as u32, (base.height() as f32 * k).round() as u32);
    let px: Vec<V> = s.px.iter().map(|c| c.map(|v| uncurve(to_lin(v), p))).collect();
    let dark: Vec<f32> = (0..px.len()).map(|i| {
        let (x, y) = ((i % s.w) as i64, (i / s.w) as i64);
        let mut m = f32::INFINITY;
        for (dx, dy) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))) {
            let (x, y) = (x + dx, y + dy);
            if x >= 0 && y >= 0 && x < s.w as i64 && y < s.h as i64 { m = px[y as usize * s.w + x as usize].iter().fold(m, |a, b| a.min(*b)); }
        }
        m
    }).collect();
    let mut sorted = dark.clone();
    sorted.sort_by(f32::total_cmp);
    let level = sorted[(dark.len() as f32 * 0.95) as usize];
    let mut hazy: Vec<V> = px.iter().zip(&dark).filter(|(_, d)| **d >= level).map(|(p, _)| *p).collect();
    hazy.sort_by(|a, b| b.iter().sum::<f32>().total_cmp(&a.iter().sum()));
    let top = &hazy[..((hazy.len() as f32 * 0.05).round() as usize).max(1)];
    (std::array::from_fn(|i| (top.iter().map(|q| q[i]).sum::<f32>() / top.len() as f32).max(1e-4)), level)
}

fn halo(base: &RgbImage, wb: V, ev: f32, c0: f32) -> Soft {
    let k = (400. / base.width().max(base.height()) as f32).min(1.);
    let (w, h) = (((base.width() as f32 * k).round() as usize).max(8), ((base.height() as f32 * k).round() as usize).max(8));
    let b = Soft::of(base);
    let px = (0..w * h).into_par_iter().map(|i| {
        let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let mut s = 0.;
        for (a, c) in (-1..=1).flat_map(|c| (-1..=1).map(move |a| (a as f32, c as f32))) {
            let d = b.at((x + a * 0.33) / w as f32, (y + c * 0.33) / h as f32).map(|v| uncurve(to_lin(v), c0));
            s += (luma([d[0] * wb[0], d[1] * wb[1], d[2] * wb[2]]) * ev.exp2() - 0.108).max(0.) / 9.;
        }
        [s; 3]
    }).collect();
    let sigma = (10.8 * w.max(h) as f32 / 1000.).max(0.5);
    let mut s = gauss(&Soft { w, h, px }, sigma);
    s.map(|v| (v / (v + 1.)).sqrt());
    s
}

fn primaries(p: &[[f64; 2]; 3]) -> M {
    let mut m = [1., 0., 0., 0., 1., 0., 0., 0., 1.];
    for (c, [hue, purity]) in p.iter().enumerate() {
        for (amount, d) in [(hue / 0.17, &PRIM_HUE[c]), (purity.log2() / 1.4f64.log2(), &PRIM_PURITY[c])] {
            if amount == 0. { continue; }
            let a: [f64; 9] = std::array::from_fn(|i| if i % 4 == 0 { 1. } else { 0. } + d[i] * amount);
            m = std::array::from_fn(|i| (0..3).map(|k| a[i / 3 * 3 + k] * m[k * 3 + i % 3]).sum());
        }
    }
    std::array::from_fn(|i| std::array::from_fn(|j| m[i * 3 + j] as f32))
}

fn vib(v: f32, c: f32) -> f32 { v * (1. - c.max(1e-4).powf(v.abs())) }

impl Tone {
    /// `base` is the picture at the page's size: what reads its surroundings reads them there.
    fn of(e: &Edit, base: &RgbImage, film: Option<Film>) -> Self {
        let v = Values::of(e);
        let (c0, c1) = (CONTRAST as f32 * POWER, v.contrast as f32 * POWER);
        let (wb, ev) = (wb_gains(v.temperature, v.tint), v.exposure as f32 * 0.836);
        let (air, level) = if v.dehaze != 0. { ambient(base, c0) } else { ([1.; 3], 0.1) };
        let scene = |mut s: Soft| { s.map(|x| x.clamp(0., 1.)); s };
        let tint = v.shadow_tint as f32;
        let lift: V = if tint > 0. { [0.02, -0.0018, 0.0058] } else { [-0.0458, 0.0018, -0.0079] };
        Self {
            wb, ev, c0, c1, k1: k_of(c1).powf(c1), zones: v.zones.map(|z| z as f32),
            wide: (v.clarity != 0. || v.texture != 0.).then(|| scene(blurred(base, 16., 3.))),
            fine: (v.clarity != 0. || v.texture != 0. || v.dehaze != 0.).then(|| scene(blurred(base, 4., 1.5))),
            air, haze_min: (level * 0.5).powf(1.125 * 0.2).clamp(1. / 1024., 1.), dehaze: v.dehaze as f32 * 0.92, clarity: v.clarity as f32 * 0.7, detail: v.texture as f32 / 100. * 0.03,
            prim: v.primaries.as_ref().map(|p| mm(&FROM_2020, &mm(&primaries(p), &TO_2020))), lift: lift.map(|c| c * tint.abs()),
            halo: (v.halation > 0.).then(|| halo(base, wb, ev, c0)),
            curves: v.curve.as_ref().map_or(vec![], |c| c.iter().map(|p| (0..=256).map(|i| curve_at(p, i as f64 / 256.) as f32).collect()).collect()),
            film: film.zip(e.look.as_ref().map(|l| l.amount as f32 / 100.)).filter(|(_, a)| *a != 0.),
            lms_i: inv(&TO_LMS), lab_i: inv(&TO_LAB), grade_i: inv(&GRADE), lms06_i: inv(&LMS06), xyz_i: inv(&XYZ), v,
        }
    }
    fn curve_of(&self, x: f32, c: usize) -> f32 {
        let t = (x.max(0.) * 0.373).powf(1. / 3.337);
        let u = t.min(1.) * 256.;
        let i = u.floor().min(255.);
        let p = &self.curves[c];
        let mut y = mix(p[i as usize], p[i as usize + 1], u - i);
        if t > 1. { y *= t; }
        y.max(0.).powf(3.337) / 0.373
    }
    fn lab(&self, x: V) -> V { mul(&TO_LAB, mul(&TO_LMS, x.map(|v| v.max(0.))).map(|v| v.max(0.).cbrt())) }
    fn unlab(&self, l: V) -> V { mul(&self.lms_i, mul(&self.lab_i, l).map(|v| v * v * v)) }
    fn mixer(&self, m: &[[f64; 8]; 3], x: V) -> V {
        let lab = self.lab(x);
        let (mut ch, mut h) = (lab[1].hypot(lab[2]), lab[2].atan2(lab[1]).to_degrees());
        let (mut dh, mut ds, mut db, mut sum) = (0f32, 0f32, 0f32, 0f32);
        for i in 0..8 {
            let d = ((h - 24. - 45. * i as f32 + 540.).rem_euclid(360.) - 180.) / 45.;
            let w = (-0.5 * d * d / (0.48 * 0.48)).exp();
            sum += w;
            dh += w * m[0][i] as f32;
            ds += w * ((m[1][i] as f32).max(0.).powf(1.19) - 1.);
            let lb = (m[2][i] as f32).max(0.05).log2();
            db += w * lb * if lb < 0. { 1. } else { 2.09 };
        }
        let k = (1.15 / sum).min(1.) * smooth(0., 0.03, ch / lab[0].max(1e-4));
        h = (h + k * dh * 0.95).to_radians();
        let g = (k * db / 3.).exp2();
        ch *= (1. + k * ds).max(0.) * g;
        self.unlab([lab[0] * g, ch * h.cos(), ch * h.sin()])
    }
    fn balance(&self, mut x: V) -> V {
        let (chroma, vibrance, sat) = (self.v.chroma as f32, self.v.vibrance as f32, self.v.saturation as f32);
        if chroma != 0. || vibrance != 0. {
            let lms = mul(&LMS06, mul(&XYZ, x.map(|v| v.max(0.))));
            let a: f32 = lms.iter().sum();
            if a > 1e-7 {
                let g = mul(&GRADE, lms.map(|v| v / a));
                let d: V = std::array::from_fn(|i| g[i] - WHITE[i]);
                let f = (1. + chroma + vib(vibrance, d[0].hypot(d[1]))).max(0.);
                let l2 = mul(&self.grade_i, std::array::from_fn(|i| WHITE[i] + d[i] * f));
                let y = |l: V| l[0] * 0.689_902_7 + l[1] * 0.348_321_9;
                let k = y(lms) / y(l2).max(1e-7);
                x = mul(&self.xyz_i, mul(&self.lms06_i, l2.map(|v| v * k))).map(|v| v.max(0.));
            }
        }
        if sat != 0. {
            let mut lab = self.lab(x);
            let (c, k) = (lab[1].hypot(lab[2]), (1. + sat).max(0.));
            let c2 = c * k;
            lab[0] = (lab[0] * lab[0] - 2. * (c2 * c2 - c * c)).max(0.25 * lab[0] * lab[0]).sqrt();
            x = self.unlab([lab[0], lab[1] * k, lab[2] * k]).map(|v| v.max(0.));
        }
        x
    }
    /// A pixel of the base (sRGB, 0..1) at `u`, `v` of the whole picture, developed.
    fn pixel(&self, c: V, u: f32, v: f32) -> V {
        let c0 = self.c0;
        let scene = |s: V| s.map(|q| uncurve(to_lin(q), c0));
        let mut x = scene(c);
        if self.dehaze != 0. {
            let w = scene(self.fine.as_ref().expect("made for dehaze").at(u, v));
            let m = (w[0] / self.air[0]).min(w[1] / self.air[1]).min(w[2] / self.air[2]);
            let t = (1. - self.dehaze * m).max(self.haze_min);
            x = std::array::from_fn(|i| ((x[i] - self.air[i]) / t + self.air[i]).max(0.));
        }
        let ev = self.ev.exp2();
        let light = |s: V| -> V { std::array::from_fn(|i| s[i] * self.wb[i] * ev) };
        x = light(x);
        let y = luma(x);
        let e = (y.max(1e-6).log2() + 0.5625).clamp(-8., 0.) + 8.;
        let i = e.min(7.999).floor();
        let mut z = mix(self.zones[i as usize], self.zones[i as usize + 1], e - i);
        if let (Some(wide), Some(fine), true) = (&self.wide, &self.fine, self.clarity != 0. || self.detail != 0.) {
            let l = |s: &Soft| luma(light(scene(s.at(u, v)))).max(1e-6).log2();
            let ly = y.max(1e-6).log2();
            z += smooth(-9., -5., ly) * (1. - smooth(-0.5, 1.5, ly)) * (self.clarity * (ly - l(wide)) + self.detail * (ly - l(fine)));
        }
        let z = z.exp2();
        x = x.map(|v| v * z);
        if let Some(p) = &self.prim { x = mul(p, x); }
        x = std::array::from_fn(|i| (x[i] + self.lift[i]).max(0.));
        if let Some(m) = &self.v.mixer { x = self.mixer(m, x); }
        if !self.curves.is_empty() {
            let w = mul(&TO_2020, x).map(|v| v.max(0.));
            x = mul(&FROM_2020, if self.curves.len() == 1 {
                let l = (w[0] * 0.2627 + w[1] * 0.678 + w[2] * 0.0593).max(1e-7);
                let k = self.curve_of(l, 0) / l;
                w.map(|v| v * k)
            } else { std::array::from_fn(|i| self.curve_of(w[i], i)) });
        }
        x = self.balance(x);
        if let Some(s) = &self.halo {
            let h = s.at(u, v)[0].powi(2);
            let g = self.v.halation as f32 / 100. * 0.92 * h / (1. - h).max(0.004);
            x = [x[0] + g, x[1] + g * 0.218, x[2] + g * 0.124];
        }
        let s = x.map(|v| { let p = v.max(0.).powf(self.c1); to_srgb(p / (p + self.k1)) });
        match &self.film { Some((f, a)) => { let l = f.at(s); std::array::from_fn(|i| mix(s[i], l[i], *a).clamp(0., 1.)) } None => s }
    }
}

fn hash(x: f32, y: f32) -> f32 {
    let (mut a, mut b) = ((x * 443.897).rem_euclid(1.), (y * 441.423).rem_euclid(1.));
    let d = a * (b + 19.19) + b * (a + 19.19);
    a += d; b += d;
    ((a + b) * a).rem_euclid(1.)
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |f: f32| f * f * (3. - 2. * f);
    let (u, v) = (s(x - i), s(y - j));
    mix(mix(hash(i, j), hash(i + 1., j), u), mix(hash(i, j + 1.), hash(i + 1., j + 1.), u), v)
}

/// The size a picture of `w`×`h` has after the edit's turn and crop.
pub fn size_of(e: &Edit, w: u32, h: u32) -> (u32, u32) {
    let (w, h) = if e.turn % 2 == 1 { (h, w) } else { (w, h) };
    let c = e.crop.map_or((1., 1.), |c| (c.r - c.l, c.b - c.t));
    (((w as f64 * c.0).round() as u32).max(1), ((h as f64 * c.1).round() as u32).max(1))
}

fn cubic(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1., -1.5 * t3 + 2. * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2]
}

/// Develops `pic` with an edit. `base` is the same picture at the page's size; `pic` may be it.
/// `edge` is the long side at most, 0 for everything there is.
/// What a picture is counted in: 255 steps of a JPEG or 65535 of a RAW.
pub trait Depth: image::Primitive + Send + Sync + 'static { const TOP: f32; fn f(self) -> f32; }
impl Depth for u8 { const TOP: f32 = 255.; fn f(self) -> f32 { self as f32 } }
impl Depth for u16 { const TOP: f32 = 65535.; fn f(self) -> f32 { self as f32 } }

pub fn develop<T: Depth>(pic: &image::ImageBuffer<image::Rgb<T>, Vec<T>>, base: &RgbImage, e: &Edit, film: Option<Film>, edge: u32) -> RgbImage where image::Rgb<T>: image::Pixel<Subpixel = T> {
    let tone = Tone::of(e, base, film);
    let (bw, bh) = (pic.width() as f64, pic.height() as f64);
    let (tw, th) = if e.turn % 2 == 1 { (bh, bw) } else { (bw, bh) };
    let (fw, fh) = size_of(e, pic.width(), pic.height());
    let k = if edge > 0 { (edge as f64 / fw.max(fh) as f64).min(1.) } else { 1. };
    let (w, h) = (((fw as f64 * k).round() as u32).max(1), ((fh as f64 * k).round() as u32).max(1));
    let c = e.crop.map_or((0., 0.), |c| (c.l * tw, c.t * th));
    // without a tilt the crop begins at a whole pixel: nothing is read between two and softened
    let (cx, cy) = if e.angle == 0. && k == 1. { (c.0.round().min(tw - fw as f64), c.1.round().min(th - fh as f64)) } else { c };
    let t = e.angle.abs().to_radians();
    let grow = t.cos() + (tw / th).max(th / tw) * t.sin();
    let (sin, cos) = (e.turn as f64 * 90. + e.angle).to_radians().sin_cos();
    let (sx, sy) = (fw as f64 / w as f64, fh as f64 / h as f64);
    let raw = pic.as_raw();
    let (iw, ih) = (pic.width() as i64, pic.height() as i64);
    // smaller than the picture: every pixel is the mean of what it covers
    let n = (sx / grow).round().max(1.) as usize;
    let read = |x: f64, y: f64| -> V {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
        let g = |i: i64, j: i64| { let o = ((j.clamp(0, ih - 1) * iw + i.clamp(0, iw - 1)) * 3) as usize; [raw[o].f(), raw[o + 1].f(), raw[o + 2].f()] };
        if fx.min(1. - fx) < 1e-3 && fy.min(1. - fy) < 1e-3 { return g(x.round() as i64, y.round() as i64).map(|v| v / T::TOP); }
        let (kx, ky) = (cubic(fx), cubic(fy));
        let mut o = [0f32; 3];
        for (j, wy) in ky.iter().enumerate() { for (i, wx) in kx.iter().enumerate() {
            let p = g(x0 as i64 + i as i64 - 1, y0 as i64 + j as i64 - 1);
            for c in 0..3 { o[c] += p[c] * wx * wy; }
        } }
        o.map(|v| (v / T::TOP).clamp(0., 1.))
    };
    let (vig, grain) = (e.vignette as f32 / 100. * 1.3, e.grain as f32 / 100. * 0.26);
    let long = w.max(h) as f32;
    let cell = (long / 1600. * 2.).max(1.);
    let mut out = vec![0u8; (w * h * 3) as usize];
    out.par_chunks_mut(w as usize * 3).enumerate().for_each(|(j, row)| {
        for i in 0..w as usize {
            let mut p = [0f32; 3];
            let (mut u, mut v) = (0., 0.);
            for b in 0..n { for a in 0..n {
                let (px, py) = (cx + (i as f64 + (a as f64 + 0.5) / n as f64) * sx - tw / 2., cy + (j as f64 + (b as f64 + 0.5) / n as f64) * sy - th / 2.);
                let (x, y) = ((cos * px + sin * py) / grow + bw / 2., (-sin * px + cos * py) / grow + bh / 2.);
                let q = read(x - 0.5, y - 0.5);
                for c in 0..3 { p[c] += q[c] / (n * n) as f32; }
                u += x / bw / (n * n) as f64;
                v += y / bh / (n * n) as f64;
            } }
            let mut c = tone.pixel(p, u as f32, v as f32);
            if vig != 0. {
                let q = (((i as f32 + 0.5) / w as f32 - 0.5) * 2. * w as f32 / long).hypot(((j as f32 + 0.5) / h as f32 - 0.5) * 2. * h as f32 / long) / 1.4142;
                let f = (1. + vig * smooth(0.4, 1., q)).max(0.);
                c = c.map(|v| to_srgb(to_lin(v) * f));
            }
            if grain > 0. {
                let (x, y) = (i as f32 + 0.5, (h as usize - j) as f32 - 0.5);
                let m = luma(c);
                let g = grain * (noise(x / cell, y / cell) + noise(x / (cell * 2.3) + 17., y / (cell * 2.3) + 17.) - 1.) * (4. * m * (1. - m)).clamp(0., 1.).powf(0.7);
                c = c.map(|v| v + g);
            }
            for b in 0..3 { row[i * 3 + b] = (c[b].clamp(0., 1.) * 255. + 0.5) as u8; }
        }
    });
    RgbImage::from_raw(w, h, out).expect("three bytes a pixel")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pic(w: u32, h: u32) -> RgbImage { RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) * 7 % 256) as u8])) }

    #[test]
    fn grain_is_seen_and_does_not_shift_the_light() {
        let p = RgbImage::from_pixel(900, 600, image::Rgb([128, 128, 128]));
        let about = |g: f64| {
            let d = develop(&p, &p, &Edit { grain: g, ..Edit::default() }, None, 0);
            let v: Vec<f64> = d.pixels().map(|x| x[0] as f64).collect();
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            (mean, (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt())
        };
        let (soft, hard) = (about(20.), about(100.));
        assert!(soft.1 > 2.5 && hard.1 > 12., "{soft:?} {hard:?}");
        assert!((soft.0 - 128.).abs() < 1. && (hard.0 - 128.).abs() < 2., "{soft:?} {hard:?}");
    }
    #[test]
    fn no_edit_leaves_the_picture_as_it_is() {
        let p = pic(120, 80);
        let d = develop(&p, &p, &Edit::default(), None, 0);
        let worst = p.as_raw().iter().zip(d.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 2, "{worst}");
    }
    #[test]
    fn a_turn_and_a_crop_take_the_right_pixels() {
        let p = pic(120, 80);
        let e = Edit { turn: 1, crop: Some(crate::edit::Crop { l: 0.25, t: 0., r: 0.75, b: 0.5 }), ..Default::default() };
        let d = develop(&p, &p, &e, None, 0);
        assert_eq!(d.dimensions(), (40, 60));
        // clockwise: the left column of the picture becomes its top row, read from below
        let (a, b) = (d.get_pixel(0, 0), p.get_pixel(0, 80 - 1 - 20));
        assert!((0..3).all(|i| a[i].abs_diff(b[i]) <= 2), "{a:?} {b:?}");
    }
    #[test]
    fn exposure_lights_grey_stays_grey() {
        let p = RgbImage::from_pixel(32, 32, image::Rgb([90, 90, 90]));
        let d = develop(&p, &p, &Edit { exposure: 1., ..Default::default() }, None, 0);
        let c = d.get_pixel(5, 5);
        assert!(c[0] > 110 && c[0].abs_diff(c[1]) <= 1 && c[1].abs_diff(c[2]) <= 1, "{c:?}");
    }
}
