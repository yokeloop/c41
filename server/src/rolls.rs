//! Rolls, loading and the photos in them. Every query names the person: what is someone else's is not there.
use crate::{app::{App, Fail, Visitor}, picture::{self, Bad}};
use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use uuid::Uuid;

pub const MAX_FILE: i64 = 50 << 20;
/// The page sends pieces of 2 MB.
pub const MAX_PIECE: usize = 4 << 20;
const MAX_PHOTOS: i64 = 1000;

type Answer<T = Json<Value>> = Result<T, Fail>;
const NONE: Fail = Fail(StatusCode::NOT_FOUND, "There is nothing here.");

fn bad(m: &'static str) -> Fail {
    Fail(StatusCode::BAD_REQUEST, m)
}
fn disk(e: std::io::Error) -> Fail {
    tracing::error!("disk: {e}");
    Fail(StatusCode::INTERNAL_SERVER_ERROR, "Something broke on our side. Try again.")
}

impl App {
    fn photo_dir(&self, id: Uuid) -> PathBuf {
        self.cfg.data_dir.join("photos").join(&id.simple().to_string()[..2]).join(id.to_string())
    }
    fn part(&self, id: Uuid) -> PathBuf {
        self.cfg.data_dir.join("parts").join(id.to_string())
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Photo {
    id: Uuid,
    name: String,
    width: i32,
    height: i32,
    keep: bool,
    size: i64,
}
const PHOTO: &str = "p.id, p.name, p.width, p.height, p.keep, p.size";

fn name_of(s: &str, otherwise: &str) -> String {
    let n: String = s.chars().filter(|c| !c.is_control()).take(120).collect();
    if n.trim().is_empty() { otherwise.into() } else { n.trim().into() }
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

async fn list(State(app): State<App>, v: Visitor) -> Answer {
    let rows: Vec<(Uuid, String, i64, i64, Vec<Uuid>)> = sqlx::query_as(
        "select r.id, r.name, extract(epoch from r.created_at)::bigint, count(p.id),
           coalesce((array_agg(p.id order by p.taken_at nulls last, p.name, p.id) filter (where p.keep))[1:6], '{}')
         from rolls r left join photos p on p.roll_id = r.id where r.user_id = $1 group by r.id order by r.created_at desc",
    ).bind(v.id).fetch_all(&app.db).await?;
    Ok(Json(rows.into_iter().map(|(id, name, at, photos, first)| json!({ "id": id, "name": name, "at": at, "photos": photos, "first": first })).collect()))
}

async fn create(State(app): State<App>, v: Visitor, Json(n): Json<Named>) -> Answer {
    let (id,): (Uuid,) = sqlx::query_as("insert into rolls (user_id, name) values ($1, $2) returning id").bind(v.id).bind(name_of(&n.name, "New roll")).fetch_one(&app.db).await?;
    Ok(Json(json!({ "id": id })))
}

async fn one(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>) -> Answer {
    let (name,): (String,) = sqlx::query_as("select name from rolls where id = $1 and user_id = $2").bind(id).bind(v.id).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let photos: Vec<Photo> = sqlx::query_as(&format!("select {PHOTO} from photos p where p.roll_id = $1 order by p.taken_at nulls last, p.name, p.id")).bind(id).fetch_all(&app.db).await?;
    Ok(Json(json!({ "id": id, "name": name, "photos": photos })))
}

async fn rename(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>, Json(n): Json<Named>) -> Answer<StatusCode> {
    let r = sqlx::query("update rolls set name = $3 where id = $1 and user_id = $2").bind(id).bind(v.id).bind(name_of(&n.name, "New roll")).execute(&app.db).await?;
    if r.rows_affected() == 0 { Err(NONE) } else { Ok(StatusCode::NO_CONTENT) }
}

async fn remove(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>) -> Answer<StatusCode> {
    let mut tx = app.db.begin().await?;
    sqlx::query("select 1 from rolls where id = $1 and user_id = $2 for update").bind(id).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    let photos: Vec<(Uuid,)> = sqlx::query_as("select id from photos where roll_id = $1").bind(id).fetch_all(&mut *tx).await?;
    let parts: Vec<(Uuid,)> = sqlx::query_as("select id from uploads where roll_id = $1").bind(id).fetch_all(&mut *tx).await?;
    sqlx::query("delete from rolls where id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    // the rows are gone first: a file that stays behind is seen by nobody
    for (p,) in photos {
        let _ = tokio::fs::remove_dir_all(app.photo_dir(p)).await;
    }
    for (p,) in parts {
        let _ = tokio::fs::remove_file(app.part(p)).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct NewFile {
    key: String,
    name: String,
    size: i64,
}

/// Begins a file, or says how much of it is here already.
async fn begin(State(app): State<App>, v: Visitor, Path(roll): Path<Uuid>, Json(f): Json<NewFile>) -> Answer {
    if f.size < 1 || f.key.is_empty() || f.key.len() > 400 {
        return Err(bad("This is not a photo."));
    }
    if f.size > MAX_FILE {
        return Err(Fail(StatusCode::PAYLOAD_TOO_LARGE, "Larger than 50 MB."));
    }
    let mut tx = app.db.begin().await?;
    // one at a time for a person: the room is counted with every file that is on its way
    let (room,): (i64,) = sqlx::query_as("select room_bytes from users where id = $1 for update").bind(v.id).fetch_one(&mut *tx).await?;
    sqlx::query("select 1 from rolls where id = $1 and user_id = $2").bind(roll).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    let here: Option<Photo> = sqlx::query_as(&format!("select {PHOTO} from photos p where p.roll_id = $1 and p.key = $2 limit 1")).bind(roll).bind(&f.key).fetch_optional(&mut *tx).await?;
    if let Some(p) = here {
        return Ok(Json(json!({ "photo": p })));
    }
    let begun: Option<(Uuid, i64)> = sqlx::query_as("select id, received from uploads where roll_id = $1 and key = $2 and size = $3").bind(roll).bind(&f.key).bind(f.size).fetch_optional(&mut *tx).await?;
    if let Some((id, received)) = begun {
        return Ok(Json(json!({ "id": id, "received": received })));
    }
    let (used, photos): (i64, i64) = sqlx::query_as(
        "select (coalesce((select sum(p.size) from photos p join rolls r on r.id = p.roll_id where r.user_id = $1), 0) + coalesce((select sum(u.size) from uploads u join rolls r on r.id = u.roll_id where r.user_id = $1), 0))::bigint,
           (select count(*) from photos where roll_id = $2) + (select count(*) from uploads where roll_id = $2)",
    ).bind(v.id).bind(roll).fetch_one(&mut *tx).await?;
    if used + f.size > room {
        return Err(Fail(StatusCode::INSUFFICIENT_STORAGE, "There is no room left. Delete a roll you no longer need."));
    }
    if photos >= MAX_PHOTOS {
        return Err(bad("A roll holds 1000 photos. Start another one."));
    }
    let (id,): (Uuid,) = sqlx::query_as("insert into uploads (roll_id, key, name, size) values ($1, $2, $3, $4) on conflict (roll_id, key) do update set size = excluded.size, received = 0 returning id")
        .bind(roll).bind(&f.key).bind(name_of(&f.name, "photo.jpg")).bind(f.size).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "received": 0 })))
}

#[derive(Deserialize)]
struct At {
    at: i64,
}

/// The next piece. A piece that does not begin where the last one ended changes nothing and says where to go on.
async fn piece(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>, Query(q): Query<At>, body: Bytes) -> Response {
    // the work goes on when the phone hangs up in the middle of it
    match tokio::spawn(async move { take(app, v, id, q.at, body).await }).await {
        Ok(Ok(r)) => r.into_response(),
        Ok(Err(e)) => e.into_response(),
        Err(_) => Fail(StatusCode::INTERNAL_SERVER_ERROR, "Something broke on our side. Try again.").into_response(),
    }
}

async fn take(app: App, v: Visitor, id: Uuid, at: i64, body: Bytes) -> Answer<(StatusCode, Json<Value>)> {
    let mut tx = app.db.begin().await?;
    let (roll, key, name, size, received): (Uuid, String, String, i64, i64) =
        sqlx::query_as("select u.roll_id, u.key, u.name, u.size, u.received from uploads u join rolls r on r.id = u.roll_id where u.id = $1 and r.user_id = $2 for update of u").bind(id).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    let end = received + body.len() as i64;
    if at != received || end > size {
        return Ok((StatusCode::CONFLICT, Json(json!({ "received": received }))));
    }
    let part = app.part(id);
    let mut f = tokio::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part).await.map_err(disk)?;
    // what was written but not counted before a break is written again
    f.set_len(received as u64).await.map_err(disk)?;
    f.seek(std::io::SeekFrom::Start(received as u64)).await.map_err(disk)?;
    f.write_all(&body).await.map_err(disk)?;
    f.sync_data().await.map_err(disk)?;
    if end < size {
        sqlx::query("update uploads set received = $2, touched_at = now() where id = $1").bind(id).bind(end).execute(&mut *tx).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(json!({ "received": end }))));
    }

    // whole: look at it, make the copies, let it in
    f.seek(std::io::SeekFrom::Start(0)).await.map_err(disk)?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        let n = f.read(&mut buf).await.map_err(disk)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    drop(f);
    let sha = h.finalize().to_vec();
    sqlx::query("delete from uploads where id = $1").bind(id).execute(&mut *tx).await?;
    let twin: Option<Photo> = sqlx::query_as(&format!("select {PHOTO} from photos p where p.roll_id = $1 and p.sha256 = $2")).bind(roll).bind(&sha).fetch_optional(&mut *tx).await?;
    if let Some(p) = twin {
        tx.commit().await?;
        let _ = tokio::fs::remove_file(&part).await;
        return Ok((StatusCode::OK, Json(json!({ "photo": p, "twin": true }))));
    }
    let new = Uuid::new_v4();
    let dir = app.photo_dir(new);
    tokio::fs::create_dir_all(&dir).await.map_err(disk)?;
    let about = {
        let _turn = app.hands.acquire().await.expect("never closed");
        let (p, d) = (part.clone(), dir.clone());
        tokio::task::spawn_blocking(move || picture::copies(&p, &d)).await.unwrap_or(Err(Bad::NotJpeg))
    };
    let about = match about {
        Ok(a) => a,
        Err(e) => {
            tx.commit().await?;
            let _ = tokio::fs::remove_file(&part).await;
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(Fail(StatusCode::UNPROCESSABLE_ENTITY, if e == Bad::TooLarge { "More than 110 megapixels." } else { "Not a JPEG, or a broken one." }));
        }
    };
    tokio::fs::rename(&part, dir.join("original.jpg")).await.map_err(disk)?;
    let p: Option<Photo> = sqlx::query_as(
        "insert into photos as p (id, roll_id, key, name, size, sha256, width, height, taken_at) values ($1, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (roll_id, sha256) do nothing
         returning p.id, p.name, p.width, p.height, p.keep, p.size",
    ).bind(new).bind(roll).bind(key).bind(name).bind(size).bind(&sha).bind(about.width as i32).bind(about.height as i32).bind(about.taken_at).fetch_optional(&mut *tx).await?;
    let (p, twin) = match p {
        Some(p) => (p, false),
        None => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            (sqlx::query_as(&format!("select {PHOTO} from photos p where p.roll_id = $1 and p.sha256 = $2")).bind(roll).bind(&sha).fetch_one(&mut *tx).await?, true)
        }
    };
    tx.commit().await?;
    Ok((StatusCode::OK, Json(json!({ "photo": p, "twin": twin }))))
}

async fn file(State(app): State<App>, v: Visitor, Path((id, size)): Path<(Uuid, String)>) -> Answer<Response> {
    if !["s", "m", "original"].contains(&size.as_str()) {
        return Err(NONE);
    }
    sqlx::query("select 1 from photos p join rolls r on r.id = p.roll_id where p.id = $1 and r.user_id = $2").bind(id).bind(v.id).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let bytes = tokio::fs::read(app.photo_dir(id).join(format!("{size}.jpg"))).await.map_err(disk)?;
    // a photo never changes under its address; only this browser may keep it
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], Body::from(bytes)).into_response())
}

#[derive(Deserialize)]
struct Decision {
    keep: bool,
}

async fn decide(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>, Json(d): Json<Decision>) -> Answer<StatusCode> {
    let r = sqlx::query("update photos p set keep = $3 from rolls r where r.id = p.roll_id and p.id = $1 and r.user_id = $2").bind(id).bind(v.id).bind(d.keep).execute(&app.db).await?;
    if r.rows_affected() == 0 { Err(NONE) } else { Ok(StatusCode::NO_CONTENT) }
}

/// Files begun and left for a week go away.
pub async fn sweep(app: &App) -> sqlx::Result<()> {
    let old: Vec<(Uuid,)> = sqlx::query_as("delete from uploads where touched_at < now() - interval '7 days' returning id").fetch_all(&app.db).await?;
    for (id,) in old {
        let _ = tokio::fs::remove_file(app.part(id)).await;
    }
    Ok(())
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/rolls", get(list).post(create))
        .route("/api/rolls/{id}", get(one).patch(rename).delete(remove))
        .route("/api/rolls/{id}/uploads", post(begin))
        .route("/api/uploads/{id}", put(piece).layer(DefaultBodyLimit::max(MAX_PIECE)))
        .route("/api/photos/{id}", patch(decide))
        .route("/api/photos/{id}/{size}", get(file))
}
