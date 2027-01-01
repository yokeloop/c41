//! A DNG of a phone. LibRaw turns the sensor's mosaic into a picture; noise is taken out here; then light
//! and colour are fitted to the small picture the phone itself put into the file, part by part of the frame
//! and of the tones. So a RAW begins as the phone shows it, but with all the tones the sensor gave.
use crate::picture::{Bad, MAX_PIXELS, Wide};
use image::{RgbImage, metadata::Orientation};
use rayon::prelude::*;
use std::{fs::File, io::{BufReader, Read, Seek, SeekFrom}, path::Path, process::Command};

pub fn is_tiff(head: &[u8]) -> bool {
    head.starts_with(b"II*\0") || head.starts_with(b"MM\0*")
}

/// The phone's own rendering, upright.
fn preview(file: &Path) -> Option<RgbImage> {
    let x = exif::Reader::new().continue_on_error(true).read_from_container(&mut BufReader::new(File::open(file).ok()?)).or_else(|e| e.distill_partial_result(|_| {})).ok()?;
    let n = |t| x.get_field(t, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0));
    let (at, size) = (n(exif::Tag::StripOffsets)?, n(exif::Tag::StripByteCounts)?);
    if n(exif::Tag::Compression)? != 7 || size > 20 << 20 { return None; }
    let mut f = File::open(file).ok()?;
    f.seek(SeekFrom::Start(at as u64)).ok()?;
    let mut b = vec![0; size as usize];
    f.read_exact(&mut b).ok()?;
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(b), image::ImageFormat::Jpeg);
    let mut l = image::Limits::default();
    (l.max_image_width, l.max_image_height) = (Some(6000), Some(6000));
    r.limits(l);
    let mut p = r.decode().ok()?;
    p.apply_orientation(n(exif::Tag::Orientation).and_then(|v| Orientation::from_exif(v as u8)).unwrap_or(Orientation::NoTransforms));
    Some(p.into_rgb8())
}

/// Linear light in sRGB, as the camera measured it, upright.
fn linear(file: &Path) -> Result<(usize, usize, Vec<[f32; 3]>), Bad> {
    // a process of its own, short of memory and time: a broken file brings down nothing but itself
    let out = Command::new("sh").arg("-c").arg("ulimit -v 2500000; exec timeout 60 dcraw_emu -w -o 1 -6 -g 1 1 -H 0 -W -Z - \"$1\"").arg("sh").arg(file).output().map_err(|e| { tracing::error!("dcraw_emu: {e}"); Bad::NotJpeg })?;
    let b = out.stdout;
    let head: Vec<&[u8]> = b.splitn(4, |c| *c == b'\n').collect();
    let size: Vec<usize> = head.get(1).and_then(|l| std::str::from_utf8(l).ok()).map(|l| l.split(' ').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
    let (Some(b"P6"), &[w, h], Some(px)) = (head.first().copied(), &size[..], head.get(3)) else {
        tracing::warn!("a DNG was not read: {}", String::from_utf8_lossy(&out.stderr).chars().take(200).collect::<String>());
        return Err(Bad::NotJpeg);
    };
    if (w * h) as u64 > MAX_PIXELS { return Err(Bad::TooLarge); }
    if w < 64 || h < 64 || px.len() < w * h * 6 { return Err(Bad::NotJpeg); }
    Ok((w, h, px[..w * h * 6].par_chunks_exact(6).map(|p| std::array::from_fn(|c| u16::from_be_bytes([p[c * 2], p[c * 2 + 1]]) as f32 / 65535.)).collect()))
}

/// Each pixel with its neighbours, weights 1 2 1.
fn soft<const N: usize>(a: &[[f32; N]], w: usize, h: usize) -> Vec<[f32; N]> {
    (0..w * h).into_par_iter().with_min_len(4096).map(|i| {
        let (x, y) = (i % w, i / w);
        let (l, r, u, d) = (x.saturating_sub(1), (x + 1).min(w - 1), y.saturating_sub(1) * w, (y + 1).min(h - 1) * w);
        let m = y * w;
        std::array::from_fn(|c| (a[u + l][c] + a[u + r][c] + a[d + l][c] + a[d + r][c] + 2. * (a[u + x][c] + a[d + x][c] + a[m + l][c] + a[m + r][c]) + 4. * a[i][c]) / 16.)
    }).collect()
}

/// Edge-avoiding wavelets: what differs from a pixel by less than the noise is averaged with it, near and then far.
/// What is alike is judged by the surroundings of a pixel: a speck alone is not an edge.
fn calm<const N: usize>(a: &mut Vec<[f32; N]>, w: usize, h: usize, steps: &[usize], sigma: &(dyn Fn(f32) -> f32 + Sync), keep: f32) {
    const K: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    for &s in steps {
        let src = &*a;
        let like = soft(src, w, h);
        let next: Vec<[f32; N]> = (0..w * h).into_par_iter().with_min_len(4096).map(|i| {
            let (x, y, me) = (i % w, i / w, like[i]);
            // the noise that is left in the surroundings
            let q = 1. / (sigma(me[0]) * 0.6).powi(2);
            let (mut sum, mut all) = ([0f32; N], 0f32);
            for (j, kj) in K.iter().enumerate() {
                let yy = (y + j * s).saturating_sub(2 * s).min(h - 1);
                for (l, kl) in K.iter().enumerate() {
                    let n = yy * w + (x + l * s).saturating_sub(2 * s).min(w - 1);
                    let (v, b) = (src[n], like[n]);
                    // colours that are clearly not the same do not mix either
                    let far = (b[0] - me[0]).powi(2) + (1..N).map(|c| (b[c] - me[c]).powi(2)).sum::<f32>() * 0.12;
                    let g = kj * kl / (1. + far * q).powi(2);
                    for c in 0..N { sum[c] += v[c] * g; }
                    all += g;
                }
            }
            std::array::from_fn(|c| sum[c] / all)
        }).collect();
        *a = if keep > 0. { next.par_iter().zip(src).map(|(n, o)| std::array::from_fn(|c| n[c] + (o[c] - n[c]) * keep)).collect() } else { next };
    }
}

/// How much neighbours differ where nothing is drawn, for sixteen steps of brightness.
fn noise(y: &[f32], w: usize, h: usize) -> [f32; 16] {
    let mut bins: Vec<Vec<f32>> = vec![vec![]; 16];
    for j in (4..h - 4).step_by(5) { for i in (4..w - 4).step_by(5) {
        // four second differences around: the median of a patch is its noise, the low quarter of patches is flat ground
        let at = |x: usize, z: usize| y[z * w + x];
        let mut d = [(0, 0), (2, 0), (0, 2), (2, 2), (1, 1)].map(|(a, b)| { let (x, z) = (i + a, j + b); (at(x, z) - at(x + 1, z) - at(x, z + 1) + at(x + 1, z + 1)).abs() / 2. });
        d.sort_by(f32::total_cmp);
        bins[((at(i, j) * 16.) as usize).min(15)].push(d[2] * 1.48);
    } }
    let mut s: [f32; 16] = std::array::from_fn(|i| { let b = &mut bins[i]; if b.len() < 200 { return 0.; } let k = b.len() / 3; *b.select_nth_unstable_by(k, f32::total_cmp).1 });
    let known = s.iter().copied().find(|v| *v > 0.).unwrap_or(0.004);
    let mut last = known;
    for v in &mut s { if *v == 0. { *v = last; } last = *v; }
    // towards black noise only grows; what is cut off at zero makes it look smaller than it is
    for i in (0..10).rev() { s[i] = s[i].max(s[i + 1] * if i < 3 { 1.25 } else { 1. }); }
    s.map(|v| v.clamp(0.0005, 0.12))
}

fn luma(p: [f32; 3]) -> f32 { p[0] * 0.25 + p[1] * 0.6 + p[2] * 0.15 }

/// Colour noise goes, the grain of the light is softened, edges are drawn a little firmer.
fn clean(px: &mut [[f32; 3]], w: usize, h: usize) {
    let mut y: Vec<[f32; 1]> = px.par_iter().map(|p| [luma(*p)]).collect();
    let s = noise(y.as_flattened(), w, h);
    let of = move |v: f32| { let x = (v * 16. - 0.5).clamp(0., 15.); let i = (x as usize).min(14); s[i] + (s[i + 1] - s[i]) * (x - i as f32) };
    // colour at half the size: brightness says where it may flow
    let (cw, ch) = (w / 2, h / 2);
    let mut c: Vec<[f32; 3]> = (0..cw * ch).into_par_iter().map(|i| {
        let (x, z) = (i % cw * 2, i / cw * 2);
        let mut o = [0f32; 3];
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let p = px[(z + b) * w + x + a]; let l = luma(p); o[0] += l / 4.; o[1] += (p[0] - l) / 4.; o[2] += (p[2] - l) / 4.; }
        o
    }).collect();
    calm(&mut c, cw, ch, &[1, 2, 4, 8], &|v| of(v) * 2.2, 0.);
    let was = y.clone();
    calm(&mut y, w, h, &[1, 2, 4], &|v| of(v) * 1.6, 0.12);
    // the colour each pixel has with its neighbours: one alone is noise
    let own: Vec<[f32; 2]> = px.par_iter().zip(&was).map(|(p, l)| [p[0] - l[0], p[2] - l[0]]).collect();
    let own = soft(&soft(&own, w, h), w, h);
    px.par_iter_mut().enumerate().for_each(|(i, p)| {
        let (x, z) = (i % w, i / w);
        // firmer: what the light differs by from its neighbours, only where that is more than noise
        let at = |a: usize, b: usize| y[b.min(h - 1) * w + a.min(w - 1)][0];
        let d = y[i][0] - (at(x.saturating_sub(1), z) + at(x + 1, z) + at(x, z.saturating_sub(1)) + at(x, z + 1)) / 4.;
        let n = of(y[i][0]);
        let l = y[i][0] + d * 1.5 * (d * d / (d * d + n * n));
        let (fx, fy) = (((x as f32 - 0.5) / 2.).max(0.), ((z as f32 - 0.5) / 2.).max(0.));
        let (x0, y0) = ((fx as usize).min(cw - 1), (fy as usize).min(ch - 1));
        let mut col = [0f32; 2];
        let mut all = 1e-6;
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x1, y1) = ((x0 + a).min(cw - 1), (y0 + b).min(ch - 1));
            let q = c[y1 * cw + x1];
            let g = (1. - (fx - x1 as f32).abs()).max(0.01) * (1. - (fy - y1 as f32).abs()).max(0.01) / (1. + ((q[0] - was[i][0]) / (n * 2.5)).powi(2));
            col[0] += q[1] * g; col[1] += q[2] * g; all += g;
        }
        // a colour edge finer than the half size: where the pixel's own colour is further off than noise, it stays
        let own = own[i];
        let near = col.map(|v| v / all);
        let off = (own[0] - near[0]).powi(2) + (own[1] - near[1]).powi(2);
        let t = (off / (off + (n * 6.).powi(2))).powi(2);
        let [r, b] = [0, 1].map(|c| l + near[c] + (own[c] - near[c]) * t);
        *p = [r, (l - 0.25 * r - 0.15 * b) / 0.6, b];
    });
}

const GX: usize = 16;
const GY: usize = 12;
const GZ: usize = 10;
type Cell = [[f32; 4]; 3];

/// Least squares kept in a small room: how much one colour turns into another around one place and one brightness.
#[derive(Clone, Copy)]
struct Sums { a: [[f64; 4]; 4], b: [[f64; 4]; 3] }
impl Sums {
    const NONE: Self = Self { a: [[0.; 4]; 4], b: [[0.; 4]; 3] };
    fn add(&mut self, o: &Self, k: f64) {
        for i in 0..4 { for j in 0..4 { self.a[i][j] += o.a[i][j] * k; } }
        for i in 0..3 { for j in 0..4 { self.b[i][j] += o.b[i][j] * k; } }
    }
    fn solve(&self) -> Cell {
        let mut m = [[0f64; 7]; 4];
        for i in 0..4 { for j in 0..4 { m[i][j] = self.a[i][j]; } for c in 0..3 { m[i][4 + c] = self.b[c][i]; } m[i][i] += 1e-6 * self.a[3][3].max(1e-9); }
        for i in 0..4 {
            let p = (i..4).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).expect("four rows");
            m.swap(i, p);
            let d = m[i][i];
            for v in &mut m[i] { *v /= d; }
            for r in 0..4 { if r != i { let (k, row) = (m[r][i], m[i]); for (v, x) in m[r].iter_mut().zip(row) { *v -= k * x; } } }
        }
        std::array::from_fn(|c| std::array::from_fn(|i| m[i][4 + c] as f32))
    }
}

/// Where a pixel lies between the cells: eight of them and their shares.
fn near(x: f32, y: f32, z: f32) -> [(usize, f32); 8] {
    let part = |v: f32, n: usize| { let p = (v * n as f32 - 0.5).clamp(0., n as f32 - 1.); let i = (p as usize).min(n - 2); (i, p - i as f32) };
    let ((i, fx), (j, fy), (k, fz)) = (part(x, GX), part(y, GY), part(z, GZ));
    std::array::from_fn(|n| {
        let (a, b, c) = (n & 1, n >> 1 & 1, n >> 2);
        let s = |f: f32, one: usize| if one == 1 { f } else { 1. - f };
        (((k + c) * GY + j + b) * GX + i + a, s(fx, a) * s(fy, b) * s(fz, c))
    })
}

/// The change from the sensor's picture to the phone's, for every cell.
fn fitted(px: &[[f32; 3]], w: usize, h: usize, to: &RgbImage) -> Vec<Cell> {
    let long = 320.;
    let k = long / w.max(h) as f32;
    let (sw, sh) = (((w as f32 * k) as usize).max(8), ((h as f32 * k) as usize).max(8));
    let small = image::imageops::resize(to, sw as u32, sh as u32, image::imageops::FilterType::Triangle);
    let mut cells = vec![Sums::NONE; GX * GY * GZ];
    for j in 0..sh { for i in 0..sw {
        let (x0, x1, y0, y1) = (i * w / sw, (i + 1) * w / sw, j * h / sh, (j + 1) * h / sh);
        let (mut p, mut n) = ([0f32; 3], 0f32);
        for y in (y0..y1).step_by(2) { for x in (x0..x1).step_by(2) { for c in 0..3 { p[c] += px[y * w + x][c]; } n += 1.; } }
        let p = p.map(|v| v / n);
        let t = small.get_pixel(i as u32, j as u32).0.map(|v| v as f32 / 255.);
        // what the phone burnt out says nothing about the tones above
        let trust = if t.iter().any(|v| *v > 0.985) { 0.05 } else { 1. };
        let v = [p[0] as f64, p[1] as f64, p[2] as f64, 1.];
        for (c, g) in near((i as f32 + 0.5) / sw as f32, (j as f32 + 0.5) / sh as f32, luma(p)) {
            let g = g as f64 * trust;
            let s = &mut cells[c];
            for a in 0..4 { for b in 0..4 { s.a[a][b] += v[a] * v[b] * g; } for c in 0..3 { s.b[c][a] += v[a] * t[c] as f64 * g; } }
        }
    } }
    // neighbours lend to each other, in place and in brightness
    for (step, n) in [(1, GX), (GX, GY), (GX * GY, GZ)] {
        let was = cells.clone();
        for (i, c) in cells.iter_mut().enumerate() {
            let at = i / step % n;
            if at > 0 { c.add(&was[i - step], 0.5); }
            if at + 1 < n { c.add(&was[i + step], 0.5); }
        }
    }
    // where little is known: what holds for this brightness anywhere, and for the whole picture
    let mut whole = Sums::NONE;
    let mut level = vec![Sums::NONE; GZ];
    for (i, c) in cells.iter().enumerate() { level[i / (GX * GY)].add(c, 1.); whole.add(c, 1.); }
    let mean = whole.a[3][3] / cells.len() as f64;
    for l in &mut level { l.add(&whole, 0.02 * mean / whole.a[3][3] * GX as f64); }
    cells.iter().enumerate().map(|(i, c)| {
        let (mut c, l) = (*c, &level[i / (GX * GY)]);
        c.add(l, 0.06 * mean / l.a[3][3].max(1e-9));
        c.solve()
    }).collect()
}

pub fn read(file: &Path) -> Result<Wide, Bad> {
    let (w, h, mut px) = linear(file)?;
    let phone = preview(file).filter(|p| { let (a, b) = (p.width() as f32 / p.height() as f32, w as f32 / h as f32); (a / b - 1.).abs() < 0.03 });
    let middle = |mut v: Vec<f32>| { let k = v.len() / 2; *v.select_nth_unstable_by(k, f32::total_cmp).1 };
    let ours = middle(px.iter().step_by(97).map(|p| luma(*p)).collect()).max(1e-4);
    let theirs = phone.as_ref().map_or(0.18, |p| middle(p.pixels().step_by(13).map(|c| luma(c.0.map(|v| (v as f32 / 255.).powf(2.2)))).collect())).max(0.01);
    let gain = (theirs / ours).clamp(0.25, 32.);
    // as the eye counts: the noise is then about the same everywhere, and the fit is nearly straight.
    // By black the scale is straight: a bare power would blow up every pixel that noise took to zero
    let toe = (0.004 * gain).clamp(0.004, 0.06);
    let (g, low) = (1. / 2.2f32, toe.powf(1. / 2.2));
    let coded = |v: f32| ((v * gain).max(0.) + toe).powf(g) - low;
    px.par_iter_mut().for_each(|p| *p = p.map(coded));
    clean(&mut px, w, h);
    let cells = phone.map(|p| fitted(&px, w, h, &p));
    let mut out = vec![0u16; w * h * 3];
    out.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let p = px[y * w + x];
            let mut o = p;
            if let Some(cells) = &cells {
                let mut m = [[0f32; 4]; 3];
                for (c, g) in near((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32, luma(p)) { for a in 0..3 { for b in 0..4 { m[a][b] += cells[c][a][b] * g; } } }
                o = m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
            }
            for c in 0..3 {
                // what is brighter than white bends under it and stays there to be brought back
                let v = if o[c] > 0.9 { 0.9 + 0.1 * (1. - (-(o[c] - 0.9) / 0.1).exp()) } else { o[c] };
                row[x * 3 + c] = (v.clamp(0., 1.) * 65535. + 0.5) as u16;
            }
        }
    });
    Wide::from_raw(w as u32, h as u32, out).ok_or(Bad::NotJpeg)
}
