//! Signing in and out, against a real Postgres.
mod common;
use axum::{body::Body, http::{Request, StatusCode, header}};
use common::*;
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn people_come_in_and_go_out() {
    let db = database("visit").await;
    let closed = site(&db, "closed", "telegram:7");

    assert_eq!(with(&closed, "GET", "/healthz", "").await.status(), StatusCode::OK);
    assert_eq!(with(&closed, "GET", "/api/me", "").await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(with(&closed, "GET", "/api/me", "__Host-c41=made-up").await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(with(&closed, "GET", "/api/none", "").await.status(), StatusCode::NOT_FOUND);
    // the page is never taken from a browser's memory, and a file that is not there is not remembered
    assert_eq!(with(&closed, "GET", "/mark.svg", "").await.headers()[header::CACHE_CONTROL], "no-cache");
    let gone = with(&closed, "GET", "/assets/index-old.js", "").await;
    assert_eq!((gone.status(), &gone.headers()[header::CACHE_CONTROL]), (StatusCode::NOT_FOUND, &header::HeaderValue::from_static("no-store")));

    // somebody not on the list leaves no trace
    assert_eq!(sign_in(&closed, 8).await.status(), StatusCode::FORBIDDEN);
    let count = || async { sqlx::query_as::<_, (i64,)>("select count(*) from users").fetch_one(&db).await.unwrap().0 };
    assert_eq!(count().await, 0);

    // the same person twice, also at once, is one account with two visits
    let (a, b) = tokio::join!(sign_in(&closed, 7), sign_in(&closed, 7));
    assert_eq!((a.status(), b.status()), (StatusCode::NO_CONTENT, StatusCode::NO_CONTENT));
    assert_eq!(count().await, 1);
    let (a, b) = (key(&a), key(&b));
    assert_ne!(a, b);
    let me = with(&closed, "GET", "/api/me", &a).await;
    let me: serde_json::Value = serde_json::from_slice(&me.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(me["name"], "Ann");

    // out on one device, still in on the other
    assert_eq!(with(&closed, "POST", "/api/auth/out", &a).await.status(), StatusCode::NO_CONTENT);
    assert_eq!(with(&closed, "GET", "/api/me", &a).await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(with(&closed, "GET", "/api/me", &b).await.status(), StatusCode::OK);

    // a window that keeps no cookies: the key goes in a header, pictures open with a key of their own
    let bare = json(send(&closed, "POST", "/api/auth/telegram", "", serde_json::json!({ "data": launch(7), "bare": true })).await).await;
    let (k, view) = (bare["key"].as_str().unwrap(), bare["view"].as_str().unwrap());
    let head = |path: String, auth: String| { let s = closed.clone(); async move { s.oneshot(Request::get(path).header(header::AUTHORIZATION, auth).body(Body::empty()).unwrap()).await.unwrap().status() } };
    assert_eq!(head("/api/me".into(), format!("Bearer {k}")).await, StatusCode::OK);
    assert_eq!(head("/api/me".into(), format!("Bearer {view}")).await, StatusCode::UNAUTHORIZED);
    let none = "00000000-0000-0000-0000-000000000000";
    for (path, want) in [(format!("/api/me?k={view}"), 401), (format!("/api/rolls?k={view}"), 401), (format!("/api/photos/{none}/steps?k={view}"), 401), (format!("/api/photos/{none}/s?k={k}"), 401), (format!("/api/photos/{none}/s?k={view}"), 404)] {
        assert_eq!(with(&closed, "GET", &path, "").await.status().as_u16(), want, "{path}");
    }

    // open sign-up takes anybody; a blocked account is out at once
    let open = site(&db, "open", "");
    let c = sign_in(&open, 8).await;
    assert_eq!(c.status(), StatusCode::NO_CONTENT);
    let c = key(&c);
    sqlx::query("update users set blocked_at = now() where id = (select user_id from identities where subject = '8')").execute(&db).await.unwrap();
    assert_eq!(with(&open, "GET", "/api/me", &c).await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(sign_in(&open, 8).await.status(), StatusCode::FORBIDDEN);

    // the webhook hears only Telegram
    let hook = |secret: &str| closed.clone().oneshot(Request::post("/bot/webhook").header("x-telegram-bot-api-secret-token", secret).header(header::CONTENT_TYPE, "application/json").body(Body::from(r#"{"message":{"from":{"id":7},"chat":{"id":7,"type":"private"},"text":"/start"}}"#)).unwrap());
    assert_eq!(hook("wrong").await.unwrap().status(), StatusCode::NOT_FOUND);
    let r = hook(SECRET).await.unwrap().into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&r).contains("https://c41.test"));
}
