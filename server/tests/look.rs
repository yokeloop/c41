//! The look of a roll: who wears it, who does not, and who comes back to it.
mod common;
use axum::http::StatusCode as S;
use common::*;
use serde_json::{Value, json};

fn jpeg(seed: u32) -> Vec<u8> {
    let pic = image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(x / 2) as u8, y as u8, (seed * 40) as u8]));
    let mut b = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 92).encode_image(&pic).unwrap();
    b
}

#[tokio::test]
async fn a_roll_has_a_look() {
    let db = database("look").await;
    let dir = std::env::temp_dir().join(format!("c41-test-{}", uuid::Uuid::new_v4()));
    for d in ["photos", "parts"] { std::fs::create_dir_all(dir.join(d)).unwrap(); }
    let s = site_at(&db, "open", "", dir.clone());
    let (ann, bob) = (key(&sign_in(&s, 1).await), key(&sign_in(&s, 2).await));
    let roll = json(send(&s, "POST", "/api/rolls", &ann, json!({ "name": "Noon" })).await).await["id"].as_str().unwrap().to_string();
    let r = format!("/api/rolls/{roll}");
    let load = |i: u32| { let (s, ann, r) = (s.clone(), ann.clone(), r.clone()); async move {
        let b = jpeg(i);
        let u = json(send(&s, "POST", &format!("{r}/uploads"), &ann, json!({ "key": format!("{i}"), "name": format!("P{i}.jpg"), "size": b.len() })).await).await;
        put(&s, &format!("/api/uploads/{}?at=0", u["id"].as_str().unwrap()), &ann, &b).await;
    } };
    for i in 0..4 { load(i).await; }
    let roll_now = || { let (s, ann, r) = (s.clone(), ann.clone(), r.clone()); async move { json(with(&s, "GET", &r, &ann).await).await } };
    let first = roll_now().await;
    let id = |i: usize| first["photos"][i]["id"].as_str().unwrap().to_string();
    let save = |i: usize, e: Value| { let (s, ann, p) = (s.clone(), ann.clone(), id(i)); async move { assert_eq!(send(&s, "PUT", &format!("/api/photos/{p}/edit"), &ann, json!({ "edit": e, "label": "x", "since": null })).await.status(), S::OK) } };
    let look = |who: &str, l: Value| { let (s, who, r) = (s.clone(), who.to_string(), r.clone()); async move { send(&s, "PUT", &format!("{r}/look"), &who, json!({ "look": l, "since": "2027-01-01T10:00:00Z" })).await } };
    // exposure, turn and whether the settings are its own, of every photo
    let stand = || async { roll_now().await["photos"].as_array().unwrap().iter().map(|p| (p["edit"]["exposure"].as_f64().unwrap_or(0.), p["edit"]["turn"].as_u64().unwrap_or(0), p["own"].as_bool().unwrap())).collect::<Vec<_>>() };

    save(0, json!({ "exposure": 1 })).await;
    save(1, json!({ "turn": 1 })).await;
    assert_eq!(stand().await, [(1., 0, true), (0., 1, false), (0., 0, false), (0., 0, false)], "a turn is not a setting");

    assert_eq!(look(&bob, json!({ "exposure": 2 })).await.status(), S::NOT_FOUND);
    assert_eq!(look(&ann, json!({ "exposure": 99 })).await.status(), S::BAD_REQUEST);
    // the crop of the photo it was taken from does not come along
    assert_eq!(json(look(&ann, json!({ "exposure": 2, "turn": 3 })).await).await["photos"], 3);
    assert_eq!(stand().await, [(1., 0, true), (2., 1, false), (2., 0, false), (2., 0, false)]);
    assert_eq!(json(look(&ann, json!({ "exposure": 2 })).await).await["photos"], 0, "the same again changes nothing");

    // touched: its own from now on; turned: still the roll's
    save(2, json!({ "exposure": 2.5 })).await;
    save(3, json!({ "exposure": 2, "turn": 2 })).await;
    look(&ann, json!({ "exposure": 3 })).await;
    assert_eq!(stand().await, [(1., 0, true), (3., 1, false), (2.5, 0, true), (3., 2, false)]);

    // given the roll's settings again it follows the roll; one that had them before, by hand, stays when only turned
    save(2, json!({ "exposure": 3 })).await;
    look(&ann, json!({ "exposure": 1 })).await;
    save(0, json!({ "exposure": 1, "turn": 1 })).await;
    look(&ann, json!({ "exposure": 4 })).await;
    assert_eq!(stand().await, [(1., 1, true), (4., 1, false), (4., 0, false), (4., 2, false)]);

    // a photo that comes later wears it at once, with a history of its own
    load(5).await;
    let late = roll_now().await["photos"][4].clone();
    assert_eq!((late["edit"]["exposure"].as_f64(), late["rev"].as_i64(), late["own"].as_bool()), (Some(4.), Some(1), Some(false)));
    let steps = json(with(&s, "GET", &format!("/api/photos/{}/steps", late["id"].as_str().unwrap()), &ann).await).await;
    assert_eq!(steps[0]["label"], "Roll look");
    save(3, json!({ "turn": 2 })).await;

    // off: the turns stay; what was made plain by hand is its own and stays plain under the next one
    look(&ann, json!(null)).await;
    assert_eq!(roll_now().await["look"], json!(null));
    look(&ann, json!({ "exposure": 5 })).await;
    assert_eq!(stand().await, [(1., 1, true), (5., 1, false), (5., 0, false), (0., 2, true), (5., 0, false)]);

    // what was used is offered for the next roll, each once, the newest first, to its owner only
    let used = json(with(&s, "GET", "/api/looks", &ann).await).await;
    assert_eq!(used.as_array().unwrap().iter().map(|l| (l["edit"]["exposure"].as_f64().unwrap(), l["photos"].as_u64().unwrap())).collect::<Vec<_>>(), [(5., 3), (1., 1)]);
    assert_eq!(json(with(&s, "GET", "/api/looks", &bob).await).await, json!([]));
    let _ = std::fs::remove_dir_all(dir);
}
