//! Loading a roll: in pieces, after a break, twice, by a stranger.
mod common;
use axum::http::StatusCode as S;
use common::*;
use serde_json::json;

/// A picture `w`×`h`, red at the left and blue at the right, that says «turn me» and when it was taken.
fn jpeg(w: u32, h: u32, orientation: u8, at: &str) -> Vec<u8> {
    let pic = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb([220, 20, 20]) } else { image::Rgb([20, 20, 220]) });
    let mut body = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut body, 90).encode_image(&pic).unwrap();
    // TIFF, little endian: orientation, then DateTime kept after the directory
    let mut t: Vec<u8> = b"II*\0\x08\0\0\0\x02\0".to_vec();
    t.extend([0x12, 0x01, 3, 0, 1, 0, 0, 0, orientation, 0, 0, 0]);
    t.extend([0x32, 0x01, 2, 0, 20, 0, 0, 0, 38, 0, 0, 0]);
    t.extend([0, 0, 0, 0]);
    t.extend(at.as_bytes());
    t.push(0);
    let mut out = body[..2].to_vec();
    out.extend([0xff, 0xe1]);
    out.extend(((t.len() + 8) as u16).to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(t);
    out.extend(&body[2..]);
    out
}

#[tokio::test]
async fn a_roll_is_loaded() {
    let db = database("rolls").await;
    let dir = std::env::temp_dir().join(format!("c41-test-{}", uuid::Uuid::new_v4()));
    for d in ["photos", "parts"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    let s = site_at(&db, "open", "", dir.clone());
    let (ann, bob) = (key(&sign_in(&s, 1).await), key(&sign_in(&s, 2).await));
    let roll = json(send(&s, "POST", "/api/rolls", &ann, json!({ "name": "  Saturday\n" })).await).await["id"].as_str().unwrap().to_string();
    let up = format!("/api/rolls/{roll}/uploads");
    let pic = jpeg(900, 600, 6, "2026:12:31 10:20:30");
    let begin = json!({ "key": "a", "name": "PICT0002.jpg", "size": pic.len() });

    // in pieces, with a break: the answer got lost and the same piece comes again
    let u = json(send(&s, "POST", &up, &ann, begin.clone()).await).await;
    let to = |at: usize| format!("/api/uploads/{}?at={at}", u["id"].as_str().unwrap());
    assert_eq!(json(put(&s, &to(0), &ann, &pic[..1000]).await).await["received"], 1000);
    let again = put(&s, &to(0), &ann, &pic[..1000]).await;
    assert_eq!(again.status(), S::CONFLICT);
    assert_eq!(json(again).await["received"], 1000);
    assert_eq!(json(send(&s, "POST", &up, &ann, begin.clone()).await).await["received"], 1000);
    assert_eq!(put(&s, &to(1000), &bob, &pic[1000..]).await.status(), S::NOT_FOUND);
    let done = json(put(&s, &to(1000), &ann, &pic[1000..]).await).await;
    let photo = done["photo"]["id"].as_str().unwrap().to_string();
    // it lay on its side: width and height are what one sees
    assert_eq!((done["photo"]["width"].as_i64(), done["photo"]["height"].as_i64()), (Some(600), Some(900)));

    // the copy stands upright: red on top
    let small = put_bytes(with(&s, "GET", &format!("/api/photos/{photo}/s"), &ann).await).await;
    let small = image::load_from_memory(&small).unwrap().into_rgb8();
    assert_eq!(small.height(), 400);
    assert!(small.get_pixel(130, 40)[0] > 150 && small.get_pixel(130, 360)[2] > 150);
    // the original is the very file
    assert_eq!(put_bytes(with(&s, "GET", &format!("/api/photos/{photo}/original"), &ann).await).await, pic);

    // the same file again is known by its mark; under another name by what is in it
    assert_eq!(json(send(&s, "POST", &up, &ann, begin).await).await["photo"]["id"], photo.as_str());
    let u2 = json(send(&s, "POST", &up, &ann, json!({ "key": "b", "name": "copy.jpg", "size": pic.len() })).await).await;
    let twin = json(put(&s, &format!("/api/uploads/{}?at=0", u2["id"].as_str().unwrap()), &ann, &pic).await).await;
    assert_eq!((&twin["twin"], &twin["photo"]["id"]), (&json!(true), &json!(photo)));

    // an earlier photo stands first, whatever its name
    let early = jpeg(300, 200, 1, "2026:12:30 09:00:00");
    let u3 = json(send(&s, "POST", &up, &ann, json!({ "key": "c", "name": "Z.jpg", "size": early.len() })).await).await;
    put(&s, &format!("/api/uploads/{}?at=0", u3["id"].as_str().unwrap()), &ann, &early).await;
    let r = json(with(&s, "GET", &format!("/api/rolls/{roll}"), &ann).await).await;
    assert_eq!((r["name"].as_str(), r["photos"][0]["name"].as_str(), r["photos"].as_array().unwrap().len()), (Some("Saturday"), Some("Z.jpg"), 2));

    // what is no photo is refused and leaves nothing behind
    let u4 = json(send(&s, "POST", &up, &ann, json!({ "key": "d", "name": "x.jpg", "size": 5 })).await).await;
    assert_eq!(put(&s, &format!("/api/uploads/{}?at=0", u4["id"].as_str().unwrap()), &ann, b"hello").await.status(), S::UNPROCESSABLE_ENTITY);
    assert_eq!(std::fs::read_dir(dir.join("parts")).unwrap().count(), 0);
    assert_eq!(send(&s, "POST", &up, &ann, json!({ "key": "e", "name": "x.jpg", "size": 60 << 20 })).await.status(), S::PAYLOAD_TOO_LARGE);

    // a stranger finds nothing of it
    for (m, p, b) in [("GET", format!("/api/rolls/{roll}"), json!(null)), ("PATCH", format!("/api/rolls/{roll}"), json!({ "name": "x" })), ("DELETE", format!("/api/rolls/{roll}"), json!(null)), ("POST", up.clone(), json!({ "key": "z", "name": "z", "size": 9 })), ("PATCH", format!("/api/photos/{photo}"), json!({ "keep": false })), ("GET", format!("/api/photos/{photo}/s"), json!(null)), ("GET", format!("/api/photos/{photo}/original"), json!(null))] {
        assert_eq!(send(&s, m, &p, &bob, b).await.status(), S::NOT_FOUND, "{m} {p}");
        assert_eq!(with(&s, m, &p, "").await.status(), if m == "GET" || m == "DELETE" { S::UNAUTHORIZED } else { S::UNAUTHORIZED }, "{m} {p}");
    }
    assert_eq!(json(with(&s, "GET", "/api/rolls", &bob).await).await, json!([]));

    // left out of the roll: still in it, no longer on its strip
    assert_eq!(send(&s, "PATCH", &format!("/api/photos/{photo}"), &ann, json!({ "keep": false })).await.status(), S::NO_CONTENT);
    let l = json(with(&s, "GET", "/api/rolls", &ann).await).await;
    assert_eq!((l[0]["photos"].as_i64(), l[0]["first"].as_array().unwrap().len()), (Some(2), 1));

    // no room left
    sqlx::query("update users set room_bytes = 1000").execute(&db).await.unwrap();
    assert_eq!(send(&s, "POST", &up, &ann, json!({ "key": "f", "name": "x.jpg", "size": 900 })).await.status(), S::INSUFFICIENT_STORAGE);

    // the roll goes away with its files
    assert_eq!(with(&s, "DELETE", &format!("/api/rolls/{roll}"), &ann).await.status(), S::NO_CONTENT);
    assert_eq!(with(&s, "GET", &format!("/api/photos/{photo}/s"), &ann).await.status(), S::NOT_FOUND);
    assert!(std::fs::read_dir(dir.join("photos")).unwrap().all(|d| std::fs::read_dir(d.unwrap().path()).unwrap().count() == 0));
    std::fs::remove_dir_all(dir).unwrap();
}

async fn put_bytes(r: axum::response::Response) -> Vec<u8> {
    use http_body_util::BodyExt;
    assert_eq!(r.status(), S::OK);
    r.into_body().collect().await.unwrap().to_bytes().to_vec()
}
