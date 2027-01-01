//! A photo as it came, a JPEG or the DNG of a phone: what it says about itself, and the two copies the page shows.
use chrono::NaiveDateTime;
use rayon::prelude::*;
use image::{DynamicImage, RgbImage, ImageDecoder, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType, metadata::Orientation};
use std::{fs::File, io::{BufReader, BufWriter, Write}, path::Path};

/// Long sides and qualities of the copies.
pub const SIZES: [(&str, u32, u8); 2] = [("m", 1600, 85), ("s", 400, 78)];
/// A frame of more pixels is refused: unpacked it would take the whole memory.
pub const MAX_PIXELS: u64 = 110_000_000;

/// A picture with all the tones a RAW gives.
pub type Wide = image::ImageBuffer<image::Rgb<u16>, Vec<u16>>;
/// The same for a screen.
pub fn narrow(p: &Wide) -> RgbImage {
    RgbImage::from_raw(p.width(), p.height(), p.as_raw().par_iter().map(|v| ((*v as u32 + 128) / 257) as u8).collect()).expect("as many")
}

#[derive(Debug, PartialEq)]
pub struct About {
    pub width: u32,
    pub height: u32,
    pub taken_at: Option<NaiveDateTime>,
    /// what the original is called on the disk
    pub file: &'static str,
    pub raw: bool,
}

#[derive(Debug, PartialEq)]
pub enum Bad {
    NotJpeg,
    TooLarge,
}

fn exif(file: &Path) -> (Orientation, Option<NaiveDateTime>) {
    let none = (Orientation::NoTransforms, None);
    let Ok(f) = File::open(file) else { return none };
    let Ok(x) = exif::Reader::new().continue_on_error(true).read_from_container(&mut BufReader::new(f)).or_else(|e| e.distill_partial_result(|_| {})) else { return none };
    let turn = x.get_field(exif::Tag::Orientation, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0)).and_then(|v| Orientation::from_exif(v as u8)).unwrap_or(Orientation::NoTransforms);
    let at = [exif::Tag::DateTimeOriginal, exif::Tag::DateTime].iter().find_map(|t| match &x.get_field(*t, exif::In::PRIMARY)?.value {
        exif::Value::Ascii(v) => NaiveDateTime::parse_from_str(std::str::from_utf8(v.first()?).ok()?.trim_end_matches('\0').trim(), "%Y:%m:%d %H:%M:%S").ok(),
        _ => None,
    });
    // "056" is 56 thousandths
    let part = x.get_field(exif::Tag::SubSecTimeOriginal, exif::In::PRIMARY).and_then(|f| match &f.value { exif::Value::Ascii(v) => format!("0.{}", std::str::from_utf8(v.first()?).ok()?.trim_end_matches('\0').trim()).parse::<f64>().ok(), _ => None }).unwrap_or(0.);
    let at = at.map(|a| a + chrono::TimeDelta::milliseconds((part * 1000.) as i64));
    (turn, at)
}

/// The whole picture, upright and in sRGB, and what it says about itself.
pub fn read(file: &Path) -> Result<(RgbImage, Option<NaiveDateTime>), Bad> {
    let mut r = ImageReader::open(file).map_err(|_| Bad::NotJpeg)?.with_guessed_format().map_err(|_| Bad::NotJpeg)?;
    if r.format() != Some(image::ImageFormat::Jpeg) {
        return Err(Bad::NotJpeg);
    }
    r.no_limits();
    let mut d = r.into_decoder().map_err(|_| Bad::NotJpeg)?;
    let (w, h) = d.dimensions();
    if w as u64 * h as u64 > MAX_PIXELS {
        return Err(Bad::TooLarge);
    }
    let icc = d.icc_profile().ok().flatten();
    let (turn, taken_at) = exif(file);
    let mut pic = DynamicImage::from_decoder(d).map_err(|_| Bad::NotJpeg)?.into_rgb8();
    if let Some(p) = icc {
        to_srgb(&mut pic, &p);
    }
    let mut pic = DynamicImage::ImageRgb8(pic);
    pic.apply_orientation(turn);
    Ok((pic.into_rgb8(), taken_at))
}

/// Phones write Display P3; the editor and everybody's screen mean sRGB. A profile nobody can read is left alone.
fn to_srgb(pic: &mut RgbImage, icc: &[u8]) {
    use moxcms::{ColorProfile, Layout, TransformOptions};
    let Ok(from) = ColorProfile::new_from_slice(icc) else { return };
    let Ok(t) = from.create_transform_8bit(Layout::Rgb, &ColorProfile::new_srgb(), Layout::Rgb, TransformOptions::default()) else { return };
    let row = pic.width() as usize * 3;
    pic.par_chunks_mut(row).for_each(|r| {
        let was = r.to_vec();
        let _ = t.transform(&was, r);
    });
}

pub fn write(pic: &RgbImage, file: &Path, quality: u8, exif: Option<Vec<u8>>) -> std::io::Result<()> {
    let mut out = BufWriter::new(File::create(file)?);
    let mut e = JpegEncoder::new_with_quality(&mut out, quality);
    if let Some(x) = exif {
        let _ = image::ImageEncoder::set_exif_metadata(&mut e, x);
    }
    e.encode_image(pic).map_err(std::io::Error::other)?;
    out.flush()
}

pub fn fit(pic: &RgbImage, edge: u32) -> RgbImage {
    let (w, h) = pic.dimensions();
    if w.max(h) <= edge {
        return pic.clone();
    }
    let k = edge as f64 / w.max(h) as f64;
    image::imageops::resize(pic, ((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1), FilterType::CatmullRom)
}

/// The two copies beside a picture: `<stem>m.jpg` and `<stem>s.jpg`.
pub fn small(pic: &RgbImage, dir: &Path, stem: &str) -> std::io::Result<()> {
    let mut p = None;
    for (name, edge, quality) in SIZES {
        let q = fit(p.as_ref().unwrap_or(pic), edge);
        write(&q, &dir.join(format!("{stem}{name}.jpg")), quality, None)?;
        p = Some(q);
    }
    Ok(())
}

/// A photo as it was loaded.
pub enum Original {
    Jpeg(RgbImage),
    Raw(Wide),
}
impl Original {
    pub fn read(file: &Path) -> Result<(Self, Option<NaiveDateTime>), Bad> {
        let mut head = [0; 4];
        File::open(file).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).map_err(|_| Bad::NotJpeg)?;
        if crate::raw::is_tiff(&head) {
            return Ok((Self::Raw(crate::raw::read(file)?), exif(file).1));
        }
        read(file).map(|(p, at)| (Self::Jpeg(p), at))
    }
    /// The same for a screen: what the page edits on.
    pub fn plain(&self) -> std::borrow::Cow<'_, RgbImage> {
        match self { Self::Jpeg(p) => std::borrow::Cow::Borrowed(p), Self::Raw(p) => std::borrow::Cow::Owned(narrow(p)) }
    }
}

/// Looks at an original and writes its copies.
pub fn copies(original: &Path, dir: &Path) -> Result<About, Bad> {
    let (pic, taken_at) = Original::read(original)?;
    let raw = matches!(pic, Original::Raw(_));
    let file = if raw { "original.dng" } else { "original.jpg" };
    let pic = pic.plain();
    small(&pic, dir, "").map_err(|_| Bad::NotJpeg)?;
    Ok(About { width: pic.width(), height: pic.height(), taken_at, file, raw })
}

/// The original in a photo's folder; where both are, the DNG has just taken the JPEG's place.
pub fn original(dir: &Path) -> Option<std::path::PathBuf> {
    ["original.dng", "original.jpg"].map(|n| dir.join(n)).into_iter().find(|f| f.exists())
}

/// How far two small copies are from being one shot: the mean difference of their brightness, of 255.
pub fn apart(a: &Path, b: &Path) -> Option<f32> {
    let look = |p: &Path| { let p = read(p).ok()?.0; Some((p.width() as f32 / p.height() as f32, image::imageops::grayscale(&image::imageops::resize(&p, 48, 48, FilterType::Triangle)))) };
    let ((ra, a), (rb, b)) = (look(a)?, look(b)?);
    ((ra / rb - 1.).abs() < 0.03).then(|| a.iter().zip(b.iter()).map(|(x, y)| x.abs_diff(*y) as f32).sum::<f32>() / 2304.)
}

/// The only thing a finished photo says about itself: when it was taken. No place, no camera.
pub fn when(at: NaiveDateTime) -> Vec<u8> {
    let text = at.format("%Y:%m:%d %H:%M:%S\0").to_string();
    // little endian TIFF: a directory that leads to the Exif directory, and the date there
    let mut t = b"II*\0\x08\0\0\0\x01\0\x69\x87\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0".to_vec();
    t.extend(b"\x01\0\x03\x90\x02\0\x14\0\0\0\x2c\0\0\0\0\0\0\0");
    t.extend(text.as_bytes());
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_print_says_when_and_nothing_else() {
        let f = std::env::temp_dir().join(format!("c41-{}.jpg", uuid::Uuid::new_v4()));
        let at = NaiveDateTime::parse_from_str("2026-12-31 10:20:30", "%Y-%m-%d %H:%M:%S").unwrap();
        write(&RgbImage::new(8, 8), &f, 90, Some(when(at))).unwrap();
        let x = exif::Reader::new().read_from_container(&mut BufReader::new(File::open(&f).unwrap())).unwrap();
        assert_eq!(x.fields().count(), 1);
        assert_eq!(read(&f).unwrap().1, Some(at));
        std::fs::remove_file(f).unwrap();
    }
}
