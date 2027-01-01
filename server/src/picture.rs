//! A JPEG as it came: what it says about itself, and the two copies the page shows.
use chrono::NaiveDateTime;
use image::{DynamicImage, ImageDecoder, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType, metadata::Orientation};
use std::{fs::File, io::{BufReader, BufWriter, Write}, path::Path};

/// Long sides and qualities of the copies.
pub const SIZES: [(&str, u32, u8); 2] = [("m", 1600, 85), ("s", 400, 78)];
/// A frame of more pixels is refused: unpacked it would take the whole memory.
pub const MAX_PIXELS: u64 = 110_000_000;

#[derive(Debug, PartialEq)]
pub struct About {
    pub width: u32,
    pub height: u32,
    pub taken_at: Option<NaiveDateTime>,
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
    (turn, at)
}

/// Reads the whole picture and writes `m.jpg` and `s.jpg` beside it, upright, in the colour space of the original.
pub fn copies(original: &Path, dir: &Path) -> Result<About, Bad> {
    let mut r = ImageReader::open(original).map_err(|_| Bad::NotJpeg)?.with_guessed_format().map_err(|_| Bad::NotJpeg)?;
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
    let (turn, taken_at) = exif(original);
    let mut pic = DynamicImage::from_decoder(d).map_err(|_| Bad::NotJpeg)?;
    for (name, edge, quality) in SIZES {
        // each copy is made of the one before it: the large picture is read once and let go
        if pic.width().max(pic.height()) > edge {
            pic = if name == "m" { pic.resize(edge, edge, FilterType::CatmullRom) } else { pic.resize(edge, edge, FilterType::Lanczos3) };
        }
        if name == "m" {
            pic = DynamicImage::ImageRgb8(pic.into_rgb8());
            pic.apply_orientation(turn);
        }
        let mut out = BufWriter::new(File::create(dir.join(format!("{name}.jpg"))).map_err(|_| Bad::NotJpeg)?);
        let mut e = JpegEncoder::new_with_quality(&mut out, quality);
        if let Some(p) = &icc {
            let _ = image::ImageEncoder::set_icc_profile(&mut e, p.clone());
        }
        e.encode_image(&pic).map_err(|_| Bad::NotJpeg)?;
        out.flush().map_err(|_| Bad::NotJpeg)?;
    }
    let lies = matches!(turn, Orientation::Rotate90 | Orientation::Rotate270 | Orientation::Rotate90FlipH | Orientation::Rotate270FlipH);
    Ok(if lies { About { width: h, height: w, taken_at } } else { About { width: w, height: h, taken_at } })
}
