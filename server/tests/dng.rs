//! A DNG from a phone: loaded, edited, developed. Needs `dcraw_emu` (LibRaw), as the server does.
mod common;
use axum::http::StatusCode as S;
use common::*;
use serde_json::json;

/// A little DNG: a mosaic of 12 bits and the phone's own small picture, twice as bright and turned warm.
fn dng(w: u32, h: u32) -> Vec<u8> {
    let scene = |x: u32, y: u32| [0.05 + 0.35 * x as f32 / w as f32, 0.05 + 0.3 * y as f32 / h as f32, 0.2f32];
    let mosaic: Vec<u8> = (0..w * h).flat_map(|i| { let (x, y) = (i % w, i / w); let c = [[0, 1], [1, 2]][(y % 2) as usize][(x % 2) as usize]; ((scene(x, y)[c] * 3900.) as u16 + 64).to_le_bytes() }).collect();
    let small = image::RgbImage::from_fn(w / 2, h / 2, |x, y| { let p = scene(x * 2, y * 2); image::Rgb([1.2f32, 1., 0.7].iter().zip(p).map(|(k, v)| ((v * 2. * k).min(1.).powf(1. / 2.2) * 255.) as u8).collect::<Vec<_>>().try_into().unwrap()) });
    let mut jpg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 95).encode_image(&small).unwrap();
    // two directories; what does not fit into an entry lies behind them
    let (mut data, base) = (vec![], 8 + 2 * (2 + 20 * 12 + 4));
    let mut put = |b: &[u8]| { let at = base + data.len(); data.extend_from_slice(b); if data.len() % 2 == 1 { data.push(0); } at as u32 };
    let short = |v: &[u16]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let long = |v: &[u32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let (at_jpg, at_raw) = (put(&jpg), put(&mosaic));
    let sub = 8 + 2 + 20 * 12 + 4;
    let matrix: Vec<u32> = [3.2405f64, -1.5371, -0.4985, -0.9693, 1.876, 0.0416, 0.0556, -0.204, 1.0572].iter().flat_map(|v| [(v * 1e4) as i32 as u32, 10000]).collect();
    type E = (u16, u16, u32, Vec<u8>);
    let first: Vec<E> = vec![(254, 4, 1, long(&[1])), (256, 4, 1, long(&[w / 2])), (257, 4, 1, long(&[h / 2])), (258, 3, 3, short(&[8, 8, 8])), (259, 3, 1, short(&[7])), (262, 3, 1, short(&[6])), (271, 2, 5, b"Test\0".to_vec()), (272, 2, 6, b"Phone\0".to_vec()), (273, 4, 1, long(&[at_jpg])), (274, 3, 1, short(&[1])), (277, 3, 1, short(&[3])), (278, 4, 1, long(&[h / 2])), (279, 4, 1, long(&[jpg.len() as u32])), (306, 2, 20, b"2026:12:31 10:20:30\0".to_vec()), (330, 4, 1, long(&[sub])), (50706, 1, 4, vec![1, 4, 0, 0]), (50708, 2, 11, b"Test Phone\0".to_vec()), (50721, 10, 9, long(&matrix)), (50728, 5, 3, long(&[1, 1, 1, 1, 1, 1])), (50778, 3, 1, short(&[21]))];
    let second: Vec<E> = vec![(254, 4, 1, long(&[0])), (256, 4, 1, long(&[w])), (257, 4, 1, long(&[h])), (258, 3, 1, short(&[16])), (259, 3, 1, short(&[1])), (262, 3, 1, short(&[32803])), (273, 4, 1, long(&[at_raw])), (274, 3, 1, short(&[1])), (277, 3, 1, short(&[1])), (278, 4, 1, long(&[h])), (279, 4, 1, long(&[mosaic.len() as u32])), (284, 3, 1, short(&[1])), (33421, 3, 2, short(&[2, 2])), (33422, 1, 4, vec![0, 1, 1, 2]), (50714, 3, 1, short(&[64])), (50717, 4, 1, long(&[4095]))];
    let mut out = b"II*\0\x08\0\0\0".to_vec();
    for list in [first, second] {
        let begin = out.len();
        out.extend((list.len() as u16).to_le_bytes());
        for (tag, kind, n, v) in &list {
            out.extend(tag.to_le_bytes()); out.extend(kind.to_le_bytes()); out.extend(n.to_le_bytes());
            if v.len() <= 4 { let mut v = v.clone(); v.resize(4, 0); out.extend(v); } else { out.extend(put(v).to_le_bytes()); }
        }
        out.extend([0; 4]);
        out.resize(begin + 2 + 20 * 12 + 4, 0);
    }
    out.extend(data);
    out
}

#[tokio::test]
async fn a_dng_becomes_a_photo() {
    let db = database("dng").await;
    let dir = std::env::temp_dir().join(format!("c41-test-{}", uuid::Uuid::new_v4()));
    for d in ["photos", "parts"] { std::fs::create_dir_all(dir.join(d)).unwrap(); }
    let app = app_at(&db, "open", "", dir.clone());
    let s = c41::app::router(app.clone());
    let ann = key(&sign_in(&s, 1).await);
    let roll = json(send(&s, "POST", "/api/rolls", &ann, json!({ "name": "Raw" })).await).await["id"].as_str().unwrap().to_string();
    let r = format!("/api/rolls/{roll}");
    let load = |name: &'static str, b: Vec<u8>| { let (s, ann, r) = (s.clone(), ann.clone(), r.clone()); async move {
        let u = json(send(&s, "POST", &format!("{r}/uploads"), &ann, json!({ "key": name, "name": name, "size": b.len() })).await).await;
        put(&s, &format!("/api/uploads/{}?at=0", u["id"].as_str().unwrap()), &ann, &b).await
    } };
    let whole = dng(800, 600);
    // a broken one is refused and leaves nothing
    assert_eq!(load("broken.dng", whole[..2000].to_vec()).await.status(), S::UNPROCESSABLE_ENTITY);
    assert_eq!(load("PXL.dng", whole).await.status(), S::OK);
    let p = json(with(&s, "GET", &r, &ann).await).await["photos"].as_array().unwrap().clone();
    assert_eq!(p.len(), 1);
    let id = p[0]["id"].as_str().unwrap().to_string();
    let (w, h) = (p[0]["width"].as_u64().unwrap() as u32, p[0]["height"].as_u64().unwrap() as u32);
    assert!(w.abs_diff(800) < 20 && h.abs_diff(600) < 20, "{w} {h}");

    // it begins with the light and colour of the phone's own picture, not with the sensor's
    let m = image::load_from_memory(&bytes(with(&s, "GET", &format!("/api/photos/{id}/m"), &ann).await).await).unwrap().into_rgb8();
    let phone = |x: f32, y: f32| [(0.05 + 0.35 * x, 1.2f32), (0.05 + 0.3 * y, 1.), (0.2, 0.7)].map(|(v, k)| ((v * 2. * k).min(1.).powf(1. / 2.2) * 255.) as i32);
    for (x, y) in [(0.25, 0.25), (0.5, 0.5), (0.75, 0.3), (0.3, 0.8)] {
        let c = m.get_pixel((x * m.width() as f32) as u32, (y * m.height() as f32) as u32).0;
        for (a, b) in c.iter().zip(phone(x, y)) { assert!((*a as i32 - b).abs() < 9, "at {x} {y}: {c:?}, the phone {:?}", phone(x, y)); }
    }

    assert_eq!(json(send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await).await["n"], 1);
    while c41::studio::next(&app).await.unwrap() {}
    let v = json(with(&s, "GET", &format!("{r}/versions/1"), &ann).await).await;
    assert_eq!((v["done"].as_bool(), v["prints"][0]["width"].as_u64()), (Some(true), Some(w as u64)));
    assert!(v["prints"][0]["name"].as_str().unwrap().ends_with(".jpg"));
    let _ = std::fs::remove_dir_all(dir);
}

/// The JPEG the phone writes next to `dng()`: the same scene in its own light, a date of the same second.
fn beside(w: u32, h: u32, at: &str, flip: bool) -> Vec<u8> {
    let pic = image::RgbImage::from_fn(w, h, |x, y| { let x = if flip { w - 1 - x } else { x }; let y = if flip { h - 1 - y } else { y }; let p = [0.05 + 0.35 * x as f32 / w as f32, 0.05 + 0.3 * y as f32 / h as f32, 0.2f32]; image::Rgb(std::array::from_fn(|c| ((p[c] * 2. * [1.2f32, 1., 0.7][c]).min(1.).powf(1. / 2.2) * 255.) as u8)) });
    let f = std::env::temp_dir().join(format!("c41-{}.jpg", uuid::Uuid::new_v4()));
    let at = chrono::NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M:%S").unwrap();
    c41::picture::write(&pic, &f, 92, Some(c41::picture::when(at))).unwrap();
    let b = std::fs::read(&f).unwrap();
    std::fs::remove_file(f).unwrap();
    b
}

#[tokio::test]
async fn a_jpeg_and_a_dng_of_one_shot_are_one_photo() {
    let db = database("pairs").await;
    let dir = std::env::temp_dir().join(format!("c41-test-{}", uuid::Uuid::new_v4()));
    for d in ["photos", "parts"] { std::fs::create_dir_all(dir.join(d)).unwrap(); }
    let app = app_at(&db, "open", "", dir.clone());
    let s = c41::app::router(app.clone());
    let ann = key(&sign_in(&s, 1).await);
    let new = || { let (s, ann) = (s.clone(), ann.clone()); async move { format!("/api/rolls/{}", json(send(&s, "POST", "/api/rolls", &ann, json!({ "name": "Pairs" })).await).await["id"].as_str().unwrap()) } };
    let load = |r: &str, name: &'static str, b: Vec<u8>| { let (s, ann, r) = (s.clone(), ann.clone(), r.to_string()); async move {
        let u = json(send(&s, "POST", &format!("{r}/uploads"), &ann, json!({ "key": name, "name": name, "size": b.len() })).await).await;
        json(put(&s, &format!("/api/uploads/{}?at=0", u["id"].as_str().unwrap()), &ann, &b).await).await["photo"].clone()
    } };
    let see = |r: &str| { let (s, ann, r) = (s.clone(), ann.clone(), r.to_string()); async move { json(with(&s, "GET", &r, &ann).await).await } };
    let (raw, jpg) = (dng(800, 600), |at: &str| beside(800, 600, at, false));

    // the JPEG first, edited and developed; then its DNG, a second apart by the clock
    let r = new().await;
    let p = load(&r, "1.jpg", jpg("2026-12-31 10:20:31")).await;
    let id = p["id"].as_str().unwrap().to_string();
    send(&s, "PUT", &format!("/api/photos/{id}/edit"), &ann, json!({ "edit": { "exposure": 1, "turn": 1 }, "label": "x", "since": null })).await;
    send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await;
    while c41::studio::next(&app).await.unwrap() {}
    assert_eq!(see(&r).await["changed"], json!([]));
    let q = load(&r, "2.dng", raw.clone()).await;
    assert_eq!((q["id"].as_str().unwrap(), q["raw"].as_bool(), q["name"].as_str()), (&id[..], Some(true), Some("2.dng")));
    let now = see(&r).await;
    assert_eq!(now["photos"].as_array().unwrap().len(), 1);
    assert_eq!((now["photos"][0]["edit"]["exposure"].as_f64(), now["photos"][0]["edit"]["turn"].as_u64()), (Some(1.), Some(1)), "the edit stays");
    assert_eq!(now["changed"], json!([id]), "the next version is made from the DNG");
    let old = bytes(with(&s, "GET", &format!("/api/photos/{id}/original"), &ann).await).await;
    assert!(c41::raw::is_tiff(&old) && std::fs::read_dir(app.photo_dir(id.parse().unwrap())).unwrap().all(|f| f.unwrap().file_name() != "original.jpg"));
    send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await;
    while c41::studio::next(&app).await.unwrap() {}
    assert_eq!((see(&r).await["version"].as_i64(), see(&r).await["changed"].clone()), (Some(2), json!([])));
    // its pair is complete: the next JPEG of that moment is another shot
    load(&r, "3.jpg", beside(810, 608, "2026-12-31 10:20:30", false)).await;
    assert_eq!(see(&r).await["photos"].as_array().unwrap().len(), 2);

    // the DNG first; beside it another scene of the same second and the same scene of another minute
    let r = new().await;
    let id = load(&r, "2.dng", raw.clone()).await["id"].clone();
    load(&r, "other.jpg", beside(800, 600, "2026-12-31 10:20:30", true)).await;
    load(&r, "later.jpg", jpg("2026-12-31 10:21:30")).await;
    assert_eq!(see(&r).await["photos"].as_array().unwrap().len(), 3);
    assert_eq!(load(&r, "1.jpg", jpg("2026-12-31 10:20:30")).await["id"], id);
    assert_eq!(see(&r).await["photos"].as_array().unwrap().len(), 3);

    // both at once, as the page sends them
    let r = new().await;
    tokio::join!(load(&r, "1.jpg", jpg("2026-12-31 10:20:30")), load(&r, "2.dng", raw));
    let now = see(&r).await;
    assert_eq!((now["photos"].as_array().unwrap().len(), now["photos"][0]["raw"].as_bool()), (1, Some(true)));
    let _ = std::fs::remove_dir_all(dir);
}
