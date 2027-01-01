//! The whole way through the routes, against a real Postgres: TEST_DATABASE_URL (an empty database).
use axum::{Router, body::Body, http::{Request, Response, StatusCode, header}};
use c41::{app::{App, router}, config::{Config, signup}};
use hmac::{Hmac, Mac};
use http_body_util::BodyExt;
use sha2::Sha256;
use sqlx::PgPool;
use std::{sync::Arc, time::{SystemTime, UNIX_EPOCH}};
use tower::ServiceExt;

const TOKEN: &str = "1:test";
const SECRET: &str = "a-secret-of-the-webhook-0123";

fn launch(id: i64) -> String {
    let h = |k: &[u8], d: &[u8]| { let mut m = Hmac::<Sha256>::new_from_slice(k).unwrap(); m.update(d); m.finalize().into_bytes() };
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs().to_string();
    let user = format!(r#"{{"id":{id},"first_name":"Ann"}}"#);
    let hash = hex::encode(h(&h(b"WebAppData", TOKEN.as_bytes()), format!("auth_date={at}\nuser={user}").as_bytes()));
    url::form_urlencoded::Serializer::new(String::new()).append_pair("auth_date", &at).append_pair("user", &user).append_pair("hash", &hash).finish()
}
fn site(db: &PgPool, mode: &str, allow: &str) -> Router {
    router(App { db: db.clone(), cfg: Arc::new(Config { database_url: String::new(), public_url: "https://c41.test".into(), bot_token: TOKEN.into(), webhook_secret: SECRET.into(), signup: signup(mode, allow).unwrap(), web_dir: "/nowhere".into(), port: 0 }) })
}
async fn sign_in(s: &Router, id: i64) -> Response<Body> {
    let body = serde_json::json!({ "data": launch(id) }).to_string();
    s.clone().oneshot(Request::post("/api/auth/telegram").header(header::CONTENT_TYPE, "application/json").body(Body::from(body)).unwrap()).await.unwrap()
}
async fn with(s: &Router, method: &str, path: &str, cookie: &str) -> Response<Body> {
    s.clone().oneshot(Request::builder().method(method).uri(path).header(header::COOKIE, cookie).body(Body::empty()).unwrap()).await.unwrap()
}
fn key(r: &Response<Body>) -> String {
    r.headers()[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn people_come_in_and_go_out() {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL is not set: server/test.sh sets it");
    let db = PgPool::connect(&url).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    let closed = site(&db, "closed", "telegram:7");

    assert_eq!(with(&closed, "GET", "/healthz", "").await.status(), StatusCode::OK);
    assert_eq!(with(&closed, "GET", "/api/me", "").await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(with(&closed, "GET", "/api/me", "__Host-c41=made-up").await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(with(&closed, "GET", "/api/none", "").await.status(), StatusCode::NOT_FOUND);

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
