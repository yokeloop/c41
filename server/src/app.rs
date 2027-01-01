//! The routes. Whatever needs a person takes `Visitor`, which no request without a visit can make.
use crate::{bot, config::Config, people::{self, Entry}, rolls, studio, telegram};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequestParts, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{sync::Arc, time::{SystemTime, UNIX_EPOCH}};
use subtle::ConstantTimeEq;
use tower_http::{services::{ServeDir, ServeFile}, set_header::SetResponseHeaderLayer};
use uuid::Uuid;

const COOKIE: &str = "__Host-c41";

#[derive(Clone)]
pub struct App {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    /// how many large pictures are unpacked at once
    pub hands: Arc<tokio::sync::Semaphore>,
    /// how many previews are made at once
    pub eyes: Arc<tokio::sync::Semaphore>,
    /// there is something to develop; there is something for the chat
    pub work: Arc<tokio::sync::Notify>,
    pub post: Arc<tokio::sync::Notify>,
    pub http: reqwest::Client,
    /// the bot's own name, once Telegram has told it
    pub bot: Arc<std::sync::OnceLock<String>>,
}

impl App {
    pub fn new(db: PgPool, cfg: Arc<Config>) -> Self {
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(300)).connect_timeout(std::time::Duration::from_secs(15)).build().expect("a client");
        let one = |n| Arc::new(tokio::sync::Semaphore::new(n));
        Self { db, cfg, hands: one(2), eyes: one(3), work: Arc::default(), post: Arc::default(), http, bot: Arc::default() }
    }
}

pub struct Fail(pub StatusCode, pub &'static str);

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<sqlx::Error> for Fail {
    fn from(e: sqlx::Error) -> Self {
        tracing::error!("database: {e}");
        Fail(StatusCode::INTERNAL_SERVER_ERROR, "Something broke on our side. Try again.")
    }
}

fn cookie(h: &HeaderMap) -> Option<&str> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|p| p.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

pub fn set_cookie(key: &str, age: i64) -> [(HeaderName, String); 1] {
    [(header::SET_COOKIE, format!("{COOKIE}={key}; Path=/; Max-Age={age}; Secure; HttpOnly; SameSite=Lax"))]
}

pub struct Visitor {
    pub id: Uuid,
    pub name: String,
}

impl FromRequestParts<App> for Visitor {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, app: &App) -> Result<Self, Fail> {
        let out = Fail(StatusCode::UNAUTHORIZED, "Sign in first.");
        let bearer = p.headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
        let found = if let Some(key) = bearer.or_else(|| cookie(&p.headers)) {
            people::visitor(&app.db, key).await?
        } else if let Some(k) = view_of(p) {
            people::viewer(&app.db, &k).await?
        } else {
            None
        };
        found.map(|(id, name)| Visitor { id, name }).ok_or(out)
    }
}

/// `?k=` opens pictures and nothing else: an address is seen in more places than a header.
fn view_of(p: &Parts) -> Option<String> {
    let path = p.uri.path();
    if p.method != axum::http::Method::GET || !(path.starts_with("/api/photos/") || path.starts_with("/api/prints/")) || path.ends_with("/steps") {
        return None;
    }
    url::form_urlencoded::parse(p.uri.query()?.as_bytes()).find(|(k, _)| k == "k").map(|(_, v)| v.into_owned())
}

async fn healthz(State(app): State<App>) -> Result<&'static str, Fail> {
    sqlx::query("select 1").execute(&app.db).await?;
    Ok("ok")
}

#[derive(Deserialize)]
struct Launch {
    data: String,
    /// the cookie did not hold: give the key to the page
    #[serde(default)]
    bare: bool,
}

async fn sign_in_telegram(State(app): State<App>, Json(l): Json<Launch>) -> Result<Response, Fail> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let u = telegram::launch_user(&l.data, &app.cfg.bot_token, now).ok_or(Fail(StatusCode::UNAUTHORIZED, "Telegram did not confirm this visit. Close c41 and open it again."))?;
    match people::enter(&app.db, &app.cfg.signup, "telegram", &u.id.to_string(), &u.name()).await? {
        Entry::In(id) => {
            let key = people::open_visit(&app.db, id).await?;
            if l.bare {
                let view = people::allow_view(&app.db, &key).await?;
                return Ok(([(header::CACHE_CONTROL, "no-store")], Json(json!({ "key": key, "view": view }))).into_response());
            }
            Ok((set_cookie(&key, people::VISIT_DAYS as i64 * 86400), StatusCode::NO_CONTENT).into_response())
        }
        Entry::Closed => Err(Fail(StatusCode::FORBIDDEN, "c41 is not open to everybody yet.")),
        Entry::Blocked => Err(Fail(StatusCode::FORBIDDEN, "This account is closed.")),
    }
}

async fn sign_out(State(app): State<App>, h: HeaderMap) -> Result<Response, Fail> {
    if let Some(k) = cookie(&h) {
        people::close_visit(&app.db, k).await?;
    }
    Ok((set_cookie("", 0), StatusCode::NO_CONTENT).into_response())
}

async fn me(v: Visitor) -> Json<Value> {
    Json(json!({ "id": v.id, "name": v.name }))
}

async fn webhook(State(app): State<App>, h: HeaderMap, Json(update): Json<Value>) -> Response {
    let given = h.get("x-telegram-bot-api-secret-token").map(|v| v.as_bytes()).unwrap_or_default();
    if !bool::from(given.ct_eq(app.cfg.webhook_secret.as_bytes())) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match bot::update(&app, &update).await {
        Ok(Some(a)) => Json(a).into_response(),
        Ok(None) => StatusCode::OK.into_response(),
        Err(e) => {
            // Telegram sends it again
            tracing::error!("the webhook: {e}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn out_everywhere(State(app): State<App>, v: Visitor) -> Result<Response, Fail> {
    sqlx::query("delete from sessions where user_id = $1").bind(v.id).execute(&app.db).await?;
    Ok((set_cookie("", 0), StatusCode::NO_CONTENT).into_response())
}

async fn account(State(app): State<App>, v: Visitor) -> Result<Json<Value>, Fail> {
    let (room, used) = rolls::taken(&mut *app.db.acquire().await?, v.id).await?;
    Ok(Json(json!({ "name": v.name, "room": room, "used": used })))
}

/// The account, its rolls and their files, for good.
async fn farewell(State(app): State<App>, v: Visitor) -> Result<Response, Fail> {
    let photos: Vec<(Uuid,)> = sqlx::query_as("select p.id from photos p join rolls r on r.id = p.roll_id where r.user_id = $1").bind(v.id).fetch_all(&app.db).await?;
    let parts: Vec<(Uuid,)> = sqlx::query_as("select u.id from uploads u join rolls r on r.id = u.roll_id where r.user_id = $1").bind(v.id).fetch_all(&app.db).await?;
    sqlx::query("delete from users where id = $1").bind(v.id).execute(&app.db).await?;
    for (p,) in photos {
        let _ = tokio::fs::remove_dir_all(app.photo_dir(p)).await;
    }
    for (p,) in parts {
        let _ = tokio::fs::remove_file(app.part(p)).await;
    }
    Ok((set_cookie("", 0), StatusCode::NO_CONTENT).into_response())
}

pub fn router(app: App) -> Router {
    let dir = &app.cfg.web_dir;
    let page = ServeDir::new(dir).fallback(ServeFile::new(format!("{dir}/index.html")));
    // a file of the build carries its own mark in its name and never changes
    let built = Router::new().fallback_service(ServeDir::new(format!("{dir}/assets"))).layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, |r: &axum::http::Response<axum::body::Body>| Some(HeaderValue::from_static(if r.status().is_success() { "public, max-age=31536000, immutable" } else { "no-store" }))));
    let fixed = |n: &'static str, v: &'static str| SetResponseHeaderLayer::if_not_present(HeaderName::from_static(n), HeaderValue::from_static(v));
    Router::new()
        // the installed app catches this itself; a phone that lost its part of c41 is led on
        .route("/share", post(|| async { axum::response::Redirect::to("/share") }).get_service(ServeFile::new(format!("{dir}/index.html"))))
        .route("/healthz", get(healthz))
        .route("/api/auth/telegram", post(sign_in_telegram))
        .route("/api/auth/out", post(sign_out))
        .route("/api/me", get(me))
        .route("/api/auth/out-everywhere", post(out_everywhere))
        .route("/api/account", get(account).delete(farewell))
        .merge(rolls::routes())
        .merge(studio::routes())
        .merge(bot::routes())
        .route("/api/{*rest}", axum::routing::any(|| async { Fail(StatusCode::NOT_FOUND, "There is nothing here.") }))
        .route("/bot/webhook", post(webhook))
        .layer(DefaultBodyLimit::max(256 << 10))
        .nest("/assets", built)
        .fallback_service(page)
        // whatever says nothing itself, the page first of all, is asked for anew
        .layer(fixed("cache-control", "no-cache"))
        .layer(fixed("x-content-type-options", "nosniff"))
        .layer(fixed("referrer-policy", "same-origin"))
        .layer(fixed("content-security-policy", "default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'self' https://web.telegram.org"))
        .with_state(app)
}
