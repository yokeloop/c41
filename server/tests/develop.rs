//! An edit, a version, the next one, and taking the photos away: as an archive and through the chat.
mod common;
use axum::{Json, Router, http::StatusCode as S, routing::any};
use common::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn jpeg(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let pic = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 200 / w) as u8 + 20, (y * 200 / h) as u8 + 20, (seed * 40) as u8]));
    let mut b = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 92).encode_image(&pic).unwrap();
    b
}

/// A stand-in for Telegram: remembers what it was told, hands out one file.
async fn telegram(file: Vec<u8>) -> (String, Arc<Mutex<Vec<(String, String)>>>) {
    let heard = Arc::new(Mutex::new(vec![]));
    let h = heard.clone();
    let app = Router::new()
        .route("/file/{bot}/{*path}", any(move || { let f = file.clone(); async move { f } }))
        .route("/{bot}/{method}", any(move |axum::extract::Path((_, m)): axum::extract::Path<(String, String)>, b: axum::body::Bytes| {
            h.lock().unwrap().push((m.clone(), String::from_utf8_lossy(&b).into_owned()));
            async move { Json(json!({ "ok": true, "result": { "file_path": "documents/a.jpg" } })) }
        }))
        .layer(axum::extract::DefaultBodyLimit::max(100 << 20));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (at, heard)
}

#[tokio::test]
async fn a_roll_is_developed_twice() {
    let db = database("develop").await;
    let dir = std::env::temp_dir().join(format!("c41-test-{}", uuid::Uuid::new_v4()));
    for d in ["photos", "parts"] { std::fs::create_dir_all(dir.join(d)).unwrap(); }
    let (at, heard) = telegram(jpeg(320, 240, 5)).await;
    let mut app = app_at(&db, "open", "", dir.clone());
    let mut cfg = (*app.cfg).clone();
    cfg.telegram_api = at;
    app.cfg = Arc::new(cfg);
    let s = c41::app::router(app.clone());
    let (ann, bob) = (key(&sign_in(&s, 1).await), key(&sign_in(&s, 2).await));
    let roll = json(send(&s, "POST", "/api/rolls", &ann, json!({ "name": "Night ride" })).await).await["id"].as_str().unwrap().to_string();
    let r = format!("/api/rolls/{roll}");
    assert_eq!(send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await.status(), S::BAD_REQUEST);
    for i in 0..3u32 {
        let b = jpeg(600, 400, i);
        let u = json(send(&s, "POST", &format!("{r}/uploads"), &ann, json!({ "key": format!("{i}"), "name": format!("P{i}.jpg"), "size": b.len() })).await).await;
        put(&s, &format!("/api/uploads/{}?at=0", u["id"].as_str().unwrap()), &ann, &b).await;
    }
    let photos = json(with(&s, "GET", &r, &ann).await).await["photos"].clone();
    let p = |i: usize| photos[i]["id"].as_str().unwrap().to_string();

    // an edit: kept with its history, seen in the small copy, refused when it is nonsense or a stranger's
    let edit = json!({ "turn": 1, "crop": { "l": 0, "t": 0, "r": 1, "b": 0.5 }, "exposure": 1, "look": { "key": "film:gravel", "amount": 100 } });
    let save = |who: &str, id: String, e: Value| { let (s, who) = (s.clone(), who.to_string()); async move { send(&s, "PUT", &format!("/api/photos/{id}/edit"), &who, json!({ "edit": e, "label": "Crop", "since": null })).await } };
    assert_eq!(json(save(&ann, p(0), edit.clone()).await).await["rev"], 1);
    assert_eq!(save(&ann, p(0), json!({ "exposure": 99 })).await.status(), S::BAD_REQUEST);
    assert_eq!(save(&bob, p(0), edit.clone()).await.status(), S::NOT_FOUND);
    let steps = json(with(&s, "GET", &format!("/api/photos/{}/steps", p(0)), &ann).await).await;
    assert_eq!((steps[0]["label"].as_str(), steps[0]["edit"]["exposure"].as_f64()), (Some("Crop"), Some(1.)));
    let small = image::load_from_memory(&bytes(with(&s, "GET", &format!("/api/photos/{}/now/s", p(0)), &ann).await).await).unwrap().into_rgb8();
    assert_eq!(small.dimensions(), (400, 300));
    let c = small.get_pixel(50, 50);
    assert!(c[0].abs_diff(c[1]) < 6 && c[1].abs_diff(c[2]) < 6, "a black and white film: {c:?}");

    // version 1, without the photo that is left out
    send(&s, "PATCH", &format!("/api/photos/{}", p(2)), &ann, json!({ "keep": false })).await;
    assert_eq!(json(send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await).await["n"], 1);
    assert_eq!(json(with(&s, "GET", &r, &ann).await).await["going"], 1);
    while c41::studio::next(&app).await.unwrap() {}
    let now = json(with(&s, "GET", &r, &ann).await).await;
    assert_eq!((&now["version"], &now["going"], now["changed"].as_array().unwrap().len()), (&json!(1), &json!(null), 0));
    let v1 = json(with(&s, "GET", &format!("{r}/versions/1"), &ann).await).await;
    assert_eq!((v1["done"].as_bool(), v1["prints"].as_array().unwrap().len(), v1["prints"][0]["name"].as_str()), (Some(true), 2, Some("night-ride-01.jpg")));
    // the full size: a picture of 600 × 400 turned and cut in half
    let full = bytes(with(&s, "GET", &format!("/api/prints/{}/full", v1["prints"][0]["id"].as_str().unwrap()), &ann).await).await;
    assert_eq!(image::load_from_memory(&full).unwrap().into_rgb8().dimensions(), (400, 300));

    // one more edit: only that photo is made again, version 1 stays as it was
    save(&ann, p(1), json!({ "exposure": -1 })).await;
    assert_eq!(json(with(&s, "GET", &r, &ann).await).await["changed"], json!([p(1)]));
    send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await;
    assert!(c41::studio::next(&app).await.unwrap());
    assert!(!c41::studio::next(&app).await.unwrap(), "the other print is used again");
    let v2 = json(with(&s, "GET", &format!("{r}/versions/2"), &ann).await).await;
    assert_eq!(v2["prints"][0]["id"], v1["prints"][0]["id"]);
    assert_ne!(v2["prints"][1]["id"], v1["prints"][1]["id"]);
    assert_eq!(json(with(&s, "GET", &format!("{r}/versions/1"), &ann).await).await["prints"], v1["prints"]);
    // nothing has changed: the next version needs no work at all
    send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await;
    assert_eq!(json(with(&s, "GET", &r, &ann).await).await["version"], 3);
    // and one that is given up leaves no trace
    save(&ann, p(1), json!({ "exposure": -2 })).await;
    send(&s, "POST", &format!("{r}/develop"), &ann, json!(null)).await;
    assert_eq!(with(&s, "DELETE", &format!("{r}/develop"), &ann).await.status(), S::NO_CONTENT);
    assert!(!c41::studio::next(&app).await.unwrap());

    // the archive opens without the cookie, holds both photos, and a stranger cannot ask for it
    let ids = json!([v2["prints"][0]["id"], v2["prints"][1]["id"]]);
    assert_eq!(send(&s, "POST", "/api/links", &bob, json!({ "prints": ids, "zip": true })).await.status(), S::NOT_FOUND);
    let l = json(send(&s, "POST", "/api/links", &ann, json!({ "prints": ids, "zip": true })).await).await;
    assert_eq!(l["name"], "night-ride.zip");
    let z = with(&s, "GET", l["url"].as_str().unwrap().strip_prefix("https://c41.test").unwrap(), "").await;
    let said: usize = z.headers()["content-length"].to_str().unwrap().parse().unwrap();
    let z = bytes(z).await;
    assert_eq!(z.len(), said);
    let f = dir.join("a.zip");
    std::fs::write(&f, &z).unwrap();
    let t = std::process::Command::new("python3").args(["-c", "import zipfile,sys; z=zipfile.ZipFile(sys.argv[1]); assert z.testzip() is None; print(','.join(z.namelist()))"]).arg(&f).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&t.stdout).trim(), "night-ride-01.jpg,night-ride-02.jpg", "{}", String::from_utf8_lossy(&t.stderr));
    assert_eq!(with(&s, "GET", "/d/made-up/night-ride.zip", "").await.status(), S::NOT_FOUND);

    // into the chat, as files
    assert_eq!(send(&s, "POST", "/api/sends", &bob, json!({ "prints": ids })).await.status(), S::NOT_FOUND);
    let id = json(send(&s, "POST", "/api/sends", &ann, json!({ "prints": ids })).await).await["id"].clone();
    while c41::bot::next(&app).await.unwrap() {}
    assert_eq!(json(with(&s, "GET", &format!("/api/sends/{id}"), &ann).await).await["state"], "done");
    { let h = heard.lock().unwrap(); let (m, b) = h.last().unwrap(); assert!(m == "sendMediaGroup" && b.contains("night-ride-02.jpg") && b.contains("\"document\"")); }

    // a pack from the chat: one roll, Telegram repeating itself changes nothing, one message about it all
    let hook = |u: Value| { let s = s.clone(); async move {
        use tower::ServiceExt;
        s.oneshot(axum::http::Request::post("/bot/webhook").header("x-telegram-bot-api-secret-token", SECRET).header("content-type", "application/json").body(axum::body::Body::from(u.to_string())).unwrap()).await.unwrap()
    } };
    let doc = |n: i64, size: i64| json!({ "message": { "message_id": n, "from": { "id": 2, "first_name": "Bob" }, "chat": { "id": 2, "type": "private" }, "document": { "file_id": format!("f{n}"), "file_name": format!("PICT{n}.jpg"), "file_size": size } } });
    for u in [doc(1, 5000), doc(1, 5000), doc(2, 30 << 20)] { assert_eq!(hook(u).await.status(), S::OK); }
    while c41::bot::next(&app).await.unwrap() {}
    assert!(c41::bot::tell_loaded(&app).await.unwrap(), "waits for the pack to end");
    sqlx::query("update chats set at = at - interval '5 seconds'").execute(&db).await.unwrap();
    assert!(!c41::bot::tell_loaded(&app).await.unwrap());
    { let h = heard.lock().unwrap(); let (m, b) = h.last().unwrap(); assert!(m == "sendMessage" && b.contains("1 photo loaded.") && b.contains("PICT2.jpg: larger than 20 MB") && b.contains("/r/"), "{b}"); }
    let l = json(with(&s, "GET", "/api/rolls", &bob).await).await;
    assert!(l[0]["name"].as_str().unwrap().starts_with("From Telegram") && l[0]["photos"] == 1);

    // the door of a browser: the right number lets in once, a wrong one shuts it
    for right in [true, false] {
        let d = json(send(&s, "POST", "/api/auth/door", "", json!(null)).await).await;
        let ask = d["link"].as_str().unwrap().rsplit_once("in_").unwrap().1.to_string();
        let wait = || send(&s, "POST", "/api/auth/door/wait", "", json!({ "key": d["key"] }));
        assert_eq!(wait().await.status(), S::ACCEPTED);
        let q = json(hook(json!({ "message": { "message_id": 9, "from": { "id": 1 }, "chat": { "id": 1, "type": "private" }, "text": format!("/start in_{ask}") } })).await).await;
        let n = d["number"].as_i64().unwrap();
        assert!(q["reply_markup"]["inline_keyboard"][0].as_array().unwrap().iter().any(|b| b["text"] == n.to_string()));
        hook(json!({ "callback_query": { "id": "1", "from": { "id": 1, "first_name": "Ann" }, "message": { "message_id": 10, "chat": { "id": 1 } }, "data": format!("in:{ask}:{}", if right { n } else { n + 1 }) } })).await;
        let w = wait().await;
        assert_eq!(w.status(), if right { S::NO_CONTENT } else { S::GONE });
        if right { assert_eq!(json(with(&s, "GET", "/api/me", &key(&w)).await).await["name"], "Ann"); assert_eq!(wait().await.status(), S::GONE); }
    }

    // the account goes with everything it had
    assert_eq!(with(&s, "DELETE", "/api/account", &ann).await.status(), S::NO_CONTENT);
    assert_eq!(with(&s, "GET", "/api/me", &ann).await.status(), S::UNAUTHORIZED);
    let (left,): (i64,) = sqlx::query_as("select (select count(*) from photos) + (select count(*) from prints) + (select count(*) from versions)").fetch_one(&db).await.unwrap();
    assert_eq!(left, 1, "only Bob's photo");
    std::fs::remove_dir_all(dir).unwrap();
}

async fn bytes(r: axum::response::Response) -> Vec<u8> {
    use http_body_util::BodyExt;
    assert_eq!(r.status(), S::OK);
    r.into_body().collect().await.unwrap().to_bytes().to_vec()
}
