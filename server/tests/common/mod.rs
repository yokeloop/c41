#![allow(dead_code)]
use axum::{Router, body::Body, http::{Request, Response, header}};
use c41::{app::{App, router}, config::{Config, signup}};
use hmac::{Hmac, Mac};
use http_body_util::BodyExt;
use sha2::Sha256;
use sqlx::PgPool;
use std::{sync::Arc, time::{SystemTime, UNIX_EPOCH}};
use tower::ServiceExt;

pub const TOKEN: &str = "1:test";
pub const SECRET: &str = "a-secret-of-the-webhook-0123";

pub fn launch(id: i64) -> String {
    let h = |k: &[u8], d: &[u8]| { let mut m = Hmac::<Sha256>::new_from_slice(k).unwrap(); m.update(d); m.finalize().into_bytes() };
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs().to_string();
    let user = format!(r#"{{"id":{id},"first_name":"Ann"}}"#);
    let hash = hex::encode(h(&h(b"WebAppData", TOKEN.as_bytes()), format!("auth_date={at}\nuser={user}").as_bytes()));
    url::form_urlencoded::Serializer::new(String::new()).append_pair("auth_date", &at).append_pair("user", &user).append_pair("hash", &hash).finish()
}
pub fn site_at(db: &PgPool, mode: &str, allow: &str, data: std::path::PathBuf) -> Router {
    router(app_at(db, mode, allow, data))
}
pub fn app_at(db: &PgPool, mode: &str, allow: &str, data: std::path::PathBuf) -> App {
    App::new(db.clone(), Arc::new(Config { database_url: String::new(), public_url: "https://c41.test".into(), bot_token: TOKEN.into(), webhook_secret: SECRET.into(), signup: signup(mode, allow).unwrap(), web_dir: "../web/public".into(), data_dir: data, port: 0, telegram_api: std::env::var("TELEGRAM_TEST").unwrap_or_default() }))
}
pub async fn sign_in(s: &Router, id: i64) -> Response<Body> {
    let body = serde_json::json!({ "data": launch(id) }).to_string();
    s.clone().oneshot(Request::post("/api/auth/telegram").header(header::CONTENT_TYPE, "application/json").body(Body::from(body)).unwrap()).await.unwrap()
}
pub async fn with(s: &Router, method: &str, path: &str, cookie: &str) -> Response<Body> {
    s.clone().oneshot(Request::builder().method(method).uri(path).header(header::COOKIE, cookie).body(Body::empty()).unwrap()).await.unwrap()
}
pub fn key(r: &Response<Body>) -> String {
    r.headers()[header::SET_COOKIE].to_str().unwrap().split(';').next().unwrap().to_string()
}

pub fn site(db: &PgPool, mode: &str, allow: &str) -> Router {
    site_at(db, mode, allow, "/nowhere".into())
}
/// A database of its own for every test, made in the server TEST_DATABASE_URL names.
pub async fn database(name: &str) -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL is not set: server/test.sh sets it");
    let root = PgPool::connect(&url).await.unwrap();
    sqlx::query(&format!("create database {name}")).execute(&root).await.unwrap();
    let db = PgPool::connect(&format!("{}/{name}", url.rsplit_once('/').unwrap().0)).await.unwrap();
    sqlx::migrate!().run(&db).await.unwrap();
    db
}
pub async fn json(r: Response<Body>) -> serde_json::Value {
    serde_json::from_slice(&r.into_body().collect().await.unwrap().to_bytes()).unwrap()
}
pub async fn send(s: &Router, method: &str, path: &str, cookie: &str, body: serde_json::Value) -> Response<Body> {
    s.clone().oneshot(Request::builder().method(method).uri(path).header(header::COOKIE, cookie).header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())).unwrap()).await.unwrap()
}
pub async fn put(s: &Router, path: &str, cookie: &str, body: &[u8]) -> Response<Body> {
    s.clone().oneshot(Request::put(path).header(header::COOKIE, cookie).body(Body::from(body.to_vec())).unwrap()).await.unwrap()
}
pub async fn bytes(r: axum::response::Response) -> Vec<u8> {
    use http_body_util::BodyExt;
    assert_eq!(r.status(), axum::http::StatusCode::OK);
    r.into_body().collect().await.unwrap().to_bytes().to_vec()
}
