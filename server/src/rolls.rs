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
/// Two small copies that differ by less are one shot.
const SAME: f32 = 7.;

pub(crate) type Answer<T = Json<Value>> = Result<T, Fail>;
pub(crate) const NONE: Fail = Fail(StatusCode::NOT_FOUND, "There is nothing here.");

fn bad(m: &'static str) -> Fail {
    Fail(StatusCode::BAD_REQUEST, m)
}
pub(crate) fn disk(e: std::io::Error) -> Fail {
    tracing::error!("disk: {e}");
    Fail(StatusCode::INTERNAL_SERVER_ERROR, "Something broke on our side. Try again.")
}

impl App {
    pub fn photo_dir(&self, id: Uuid) -> PathBuf {
        self.cfg.data_dir.join("photos").join(&id.simple().to_string()[..2]).join(id.to_string())
    }
    pub fn part(&self, id: Uuid) -> PathBuf {
        self.cfg.data_dir.join("parts").join(id.to_string())
    }
}

#[derive(Serialize, sqlx::FromRow, Clone)]
pub struct Photo {
    pub id: Uuid,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub keep: bool,
    pub size: i64,
    pub edit: Option<Value>,
    pub rev: i32,
    pub since: Option<chrono::DateTime<chrono::Utc>>,
    pub own: bool,
    /// made from a DNG
    pub raw: bool,
}
macro_rules! photo { () => { "p.id, p.name, p.width, p.height, p.keep, p.size, p.edit, p.rev, p.since, p.own, p.raw" } }
pub(crate) use photo;

pub(crate) fn name_of(s: &str, otherwise: &str) -> String {
    let n: String = s.chars().filter(|c| !c.is_control()).take(120).collect();
    if n.trim().is_empty() { otherwise.into() } else { n.trim().into() }
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

async fn list(State(app): State<App>, v: Visitor) -> Answer {
    let rolls: Vec<(Uuid, String, i64)> = sqlx::query_as("select id, name, extract(epoch from created_at)::bigint from rolls where user_id = $1 order by created_at desc").bind(v.id).fetch_all(&app.db).await?;
    let mut out = vec![];
    for (id, name, at) in rolls {
        let s = crate::studio::state(&app, id).await?;
        let first: Vec<Value> = s.photos.iter().filter(|p| p.keep).take(8).map(|p| json!({ "id": p.id, "rev": p.rev })).collect();
        out.push(json!({ "id": id, "name": name, "at": at, "photos": s.photos.len(), "first": first, "version": s.version, "going": s.going, "changed": s.changed.len() }));
    }
    Ok(Json(out.into()))
}

async fn create(State(app): State<App>, v: Visitor, Json(n): Json<Named>) -> Answer {
    let (id,): (Uuid,) = sqlx::query_as("insert into rolls (user_id, name) values ($1, $2) returning id").bind(v.id).bind(name_of(&n.name, "New roll")).fetch_one(&app.db).await?;
    Ok(Json(json!({ "id": id })))
}

async fn one(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>) -> Answer {
    let (name, look, since): (String, Option<Value>, Option<chrono::DateTime<chrono::Utc>>) = sqlx::query_as("select name, look, look_since from rolls where id = $1 and user_id = $2").bind(id).bind(v.id).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let s = crate::studio::state(&app, id).await?;
    let versions: Vec<(i32, i64)> = sqlx::query_as("select n, extract(epoch from done_at)::bigint from versions where roll_id = $1 and done_at is not null order by n desc").bind(id).fetch_all(&app.db).await?;
    Ok(Json(json!({ "id": id, "name": name, "look": look, "lookSince": since, "photos": s.photos, "version": s.version, "going": s.going, "changed": s.changed, "versions": versions.iter().map(|(n, at)| json!({ "n": n, "at": at })).collect::<Vec<_>>() })))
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
    sqlx::query("select 1 from users where id = $1 for update").bind(v.id).execute(&mut *tx).await?;
    sqlx::query("select 1 from rolls where id = $1 and user_id = $2").bind(roll).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    let here: Option<Photo> = sqlx::query_as(concat!("select ", photo!(), " from photos p where p.roll_id = $1 and p.key = $2 limit 1")).bind(roll).bind(&f.key).fetch_optional(&mut *tx).await?;
    if let Some(p) = here {
        return Ok(Json(json!({ "photo": p })));
    }
    let begun: Option<(Uuid, i64)> = sqlx::query_as("select id, received from uploads where roll_id = $1 and key = $2 and size = $3").bind(roll).bind(&f.key).bind(f.size).fetch_optional(&mut *tx).await?;
    if let Some((id, received)) = begun {
        return Ok(Json(json!({ "id": id, "received": received })));
    }
    let (photos,): (i64,) = sqlx::query_as("select (select count(*) from photos where roll_id = $1) + (select count(*) from uploads where roll_id = $1)").bind(roll).fetch_one(&mut *tx).await?;
    room(&mut tx, v.id, f.size).await?;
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

    drop(f);
    sqlx::query("delete from uploads where id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    let (p, twin) = admit(&app, roll, &key, &name, &part).await?;
    Ok((StatusCode::OK, Json(json!({ "photo": p, "twin": twin }))))
}

/// Lets a whole file into a roll: looks at it, makes the copies. The file is taken away in any case.
pub async fn admit(app: &App, roll: Uuid, key: &str, name: &str, part: &std::path::Path) -> Answer<(Photo, bool)> {
    let r = admitted(app, roll, key, name, part).await;
    let _ = tokio::fs::remove_file(part).await;
    r
}

async fn admitted(app: &App, roll: Uuid, key: &str, name: &str, part: &std::path::Path) -> Answer<(Photo, bool)> {
    let mut f = tokio::fs::File::open(part).await.map_err(disk)?;
    let (mut h, mut buf, mut size) = (Sha256::new(), vec![0u8; 1 << 16], 0i64);
    loop {
        let n = f.read(&mut buf).await.map_err(disk)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        size += n as i64;
    }
    let sha = h.finalize().to_vec();
    let twin = || sqlx::query_as::<_, Photo>(concat!("select ", photo!(), " from photos p where p.roll_id = $1 and p.sha256 = $2")).bind(roll).bind(sha.clone());
    if let Some(p) = twin().fetch_optional(&app.db).await? {
        return Ok((p, true));
    }
    let new = Uuid::new_v4();
    let dir = app.photo_dir(new);
    tokio::fs::create_dir_all(&dir).await.map_err(disk)?;
    let about = {
        let _turn = app.hands.acquire().await.expect("never closed");
        let (p, d) = (part.to_path_buf(), dir.clone());
        tokio::task::spawn_blocking(move || picture::copies(&p, &d)).await.unwrap_or(Err(Bad::NotJpeg))
    };
    let about = match about {
        Ok(a) => a,
        Err(e) => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(Fail(StatusCode::UNPROCESSABLE_ENTITY, if e == Bad::TooLarge { "More than 110 megapixels." } else { "Neither a JPEG nor a DNG c41 can read, or a broken one." }));
        }
    };
    tokio::fs::rename(part, dir.join(about.file)).await.map_err(disk)?;
    let made = async {
        let mut tx = app.db.begin().await?;
        // it comes in wearing the look of the roll; a change of that look waits for it or comes first
        let (look, since): (Option<Value>, Option<chrono::DateTime<chrono::Utc>>) = sqlx::query_as("select look, look_since from rolls where id = $1 for update").bind(roll).fetch_optional(&mut *tx).await?.unwrap_or_default();
        // a phone writes a JPEG and a DNG of one shot: together they are one photo, made from the DNG
        if let Some(at) = about.taken_at {
            let near: Vec<(Uuid,)> = sqlx::query_as("select id from photos where roll_id = $1 and raw <> $2 and not paired and taken_at between $3 - interval '2 seconds' and $3 + interval '2 seconds' order by abs(extract(epoch from taken_at - $3)) limit 8").bind(roll).bind(about.raw).bind(at).fetch_all(&mut *tx).await?;
            for (other,) in near {
                let (a, b) = (dir.join("s.jpg"), app.photo_dir(other).join("s.jpg"));
                if !tokio::task::spawn_blocking(move || picture::apart(&a, &b)).await.ok().flatten().is_some_and(|d| d < SAME) { continue; }
                if !about.raw {
                    let p = sqlx::query_as::<_, Photo>(concat!("update photos p set paired = true where p.id = $1 returning ", photo!())).bind(other).fetch_one(&mut *tx).await?;
                    tx.commit().await?;
                    return Ok(Some((p, true)));
                }
                // the DNG takes the JPEG's place: its edit, history and versions stay with the photo
                let p = sqlx::query_as::<_, Photo>(concat!("update photos p set paired = true, raw = true, key = $2, name = $3, size = $4, sha256 = $5, width = $6, height = $7, taken_at = $8 where p.id = $1 returning ", photo!()))
                    .bind(other).bind(key).bind(name).bind(size).bind(&sha).bind(about.width as i32).bind(about.height as i32).bind(at).fetch_one(&mut *tx).await?;
                let to = app.photo_dir(other);
                for f in ["original.dng", "m.jpg", "s.jpg"] { tokio::fs::rename(dir.join(f), to.join(f)).await?; }
                tx.commit().await?;
                let _ = tokio::fs::remove_file(to.join("original.jpg")).await;
                return Ok(Some((p, true)));
            }
        }
        let p = sqlx::query_as::<_, Photo>(concat!(
            "insert into photos as p (id, roll_id, key, name, size, sha256, width, height, taken_at, edit, since, rev, raw) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) on conflict (roll_id, sha256) do nothing returning ", photo!()
        )).bind(new).bind(roll).bind(key).bind(name).bind(size).bind(&sha).bind(about.width as i32).bind(about.height as i32).bind(about.taken_at).bind(&look).bind(since).bind(look.is_some() as i32).bind(about.raw).fetch_optional(&mut *tx).await?;
        if let (Some(_), Some(look)) = (&p, &look) {
            sqlx::query("insert into steps (photo_id, n, label, edit) values ($1, 1, 'Roll look', $2)").bind(new).bind(look).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok::<_, sqlx::Error>(p.map(|p| (p, false)))
    }.await;
    // its twin came in a moment before, or the roll was deleted meanwhile
    if !matches!(made, Ok(Some((_, false)))) {
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
    Ok(match made? {
        Some(p) => p,
        None => (twin().fetch_one(&app.db).await?, true),
    })
}

/// Is there room for `more` bytes?
pub async fn room(tx: &mut sqlx::PgConnection, user: Uuid, more: i64) -> Answer<()> {
    let (room, used) = taken(tx, user).await?;
    if used + more > room { Err(Fail(StatusCode::INSUFFICIENT_STORAGE, "There is no room left. Delete a roll you no longer need.")) } else { Ok(()) }
}
/// The room a person has and how much of it is taken, files on their way included.
pub async fn taken(tx: &mut sqlx::PgConnection, user: Uuid) -> sqlx::Result<(i64, i64)> {
    sqlx::query_as(
        "select u.room_bytes, (coalesce((select sum(p.size) from photos p join rolls r on r.id = p.roll_id where r.user_id = u.id), 0)
           + coalesce((select sum(q.size) from prints q join photos p on p.id = q.photo_id join rolls r on r.id = p.roll_id where r.user_id = u.id), 0)
           + coalesce((select sum(w.size) from uploads w join rolls r on r.id = w.roll_id where r.user_id = u.id), 0))::bigint from users u where u.id = $1 for update of u",
    ).bind(user).fetch_one(tx).await
}

async fn file(State(app): State<App>, v: Visitor, Path((id, size)): Path<(Uuid, String)>) -> Answer<Response> {
    if !["s", "m", "original"].contains(&size.as_str()) {
        return Err(NONE);
    }
    sqlx::query("select 1 from photos p join rolls r on r.id = p.roll_id where p.id = $1 and r.user_id = $2").bind(id).bind(v.id).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let dir = app.photo_dir(id);
    let file = if size == "original" { picture::original(&dir).ok_or(NONE)? } else { dir.join(format!("{size}.jpg")) };
    let kind = if file.extension().is_some_and(|e| e == "dng") { "image/x-adobe-dng" } else { "image/jpeg" };
    let bytes = tokio::fs::read(file).await.map_err(disk)?;
    // a photo never changes under its address; only this browser may keep it
    Ok(([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], Body::from(bytes)).into_response())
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
