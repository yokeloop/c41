//! The edits of a roll, developing it, and taking the finished photos away.
use crate::{app::{App, Fail, Visitor}, edit::Edit, engine::{self, Film}, picture::{self, Original}, rolls::{Answer, NONE, Photo, disk, photo}};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use chrono::{DateTime, NaiveDateTime, Utc};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::PathBuf};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

/// What a print is made with: the same mark is the same picture. A photo whose JPEG gave way to its DNG is made anew.
pub fn mark(e: &Edit, raw: bool) -> String {
    let raw = if raw { "|raw" } else { "" };
    // the grain has a number of its own: a change of it does not ask for photos without any to be made again
    let grain = if e.grain > 0. { format!("|grain{}", engine::GRAIN) } else { String::new() };
    hex::encode(&Sha256::digest(format!("{}|{}{grain}{raw}", engine::ENGINE, serde_json::to_string(e).expect("an edit is text")))[..16])
}
fn edit_of(v: &Option<Value>) -> Edit {
    v.as_ref().and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
}

/// A roll as it stands now against its last finished version.
pub struct Now {
    pub photos: Vec<Photo>,
    /// the last finished version, 0 when there is none
    pub version: i32,
    /// a version in the making
    pub going: Option<i32>,
    /// kept photos the last version does not show as they are now
    pub changed: Vec<Uuid>,
}

pub async fn state(app: &App, roll: Uuid) -> sqlx::Result<Now> {
    let photos: Vec<Photo> = sqlx::query_as(concat!("select ", photo!(), " from photos p where p.roll_id = $1 order by p.taken_at nulls last, p.name, p.id")).bind(roll).fetch_all(&app.db).await?;
    let (version, going): (i32, Option<i32>) = sqlx::query_as("select coalesce(max(n) filter (where done_at is not null), 0), max(n) filter (where done_at is null) from versions where roll_id = $1").bind(roll).fetch_one(&app.db).await?;
    let shown: HashSet<(Uuid, String)> = sqlx::query_as("select q.photo_id, q.mark from versions v join version_prints w on w.version_id = v.id join prints q on q.id = w.print_id where v.roll_id = $1 and v.n = $2").bind(roll).bind(version).fetch_all(&app.db).await?.into_iter().collect();
    let changed = if version == 0 { vec![] } else {
        photos.iter().filter(|p| {
            let in_it = shown.contains(&(p.id, mark(&edit_of(&p.edit), p.raw)));
            let was = shown.iter().any(|(id, _)| *id == p.id);
            if p.keep { !in_it } else { was }
        }).map(|p| p.id).collect()
    };
    Ok(Now { photos, version, going, changed })
}

#[derive(Deserialize)]
struct Save {
    edit: Edit,
    label: String,
    since: Option<DateTime<Utc>>,
}

/// One more step of a photo's history.
async fn step(tx: &mut sqlx::PgConnection, id: Uuid, e: &Edit, since: Option<DateTime<Utc>>, own: bool, label: &str) -> sqlx::Result<i32> {
    let text = serde_json::to_value(e).expect("an edit is text");
    let (rev,): (i32,) = sqlx::query_as("update photos set edit = $2, rev = rev + 1, since = $3, own = $4 where id = $1 returning rev").bind(id).bind(&text).bind(since).bind(own).fetch_one(&mut *tx).await?;
    sqlx::query("insert into steps (photo_id, n, label, edit) values ($1, $2, $3, $4)").bind(id).bind(rev).bind(label.chars().take(200).collect::<String>()).bind(&text).execute(&mut *tx).await?;
    sqlx::query("delete from steps where photo_id = $1 and n <= $2 - 200").bind(id).bind(rev).execute(&mut *tx).await?;
    Ok(rev)
}

async fn save(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>, Json(s): Json<Save>) -> Answer {
    s.edit.check().map_err(|m| Fail(StatusCode::BAD_REQUEST, m))?;
    let mut tx = app.db.begin().await?;
    // the roll before the photo, as everywhere: two at once do not wait for each other
    let (look,): (Option<Value>,) = sqlx::query_as("select r.look from rolls r where r.id = (select roll_id from photos where id = $1) and r.user_id = $2 for share").bind(id).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    let (was, own): (Option<Value>, bool) = sqlx::query_as("select edit, own from photos where id = $1 for update").bind(id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    // other settings than before are the photo's own, unless they are the roll's: then it follows the roll again
    let now = s.edit.settings();
    let own = if now == edit_of(&was).settings() { own } else { now != edit_of(&look).settings() };
    let rev = step(&mut tx, id, &s.edit, s.since, own, &s.label).await?;
    tx.commit().await?;
    Ok(Json(json!({ "rev": rev })))
}

#[derive(Deserialize)]
struct Dress {
    look: Option<Edit>,
    since: Option<DateTime<Utc>>,
}

/// The look of a roll: every photo without settings of its own changes into it, the others stay as they are.
async fn dress(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>, Json(d): Json<Dress>) -> Answer {
    let look = d.look.unwrap_or_default();
    look.check().map_err(|m| Fail(StatusCode::BAD_REQUEST, m))?;
    let look = look.settings();
    let some = look != Edit::default();
    let since = d.since.filter(|_| some);
    let mut tx = app.db.begin().await?;
    sqlx::query("select 1 from rolls where id = $1 and user_id = $2 for update").bind(id).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    sqlx::query("update rolls set look = $2, look_since = $3 where id = $1").bind(id).bind(some.then(|| serde_json::to_value(&look).expect("an edit is text"))).bind(since).execute(&mut *tx).await?;
    let photos: Vec<(Uuid, Option<Value>)> = sqlx::query_as("select id, edit from photos where roll_id = $1 and not own order by id for update").bind(id).fetch_all(&mut *tx).await?;
    let mut n = 0;
    for (p, was) in photos {
        let was = edit_of(&was);
        let e = was.wearing(&look);
        if e != was {
            step(&mut tx, p, &e, since, false, if some { "Roll look" } else { "Roll look off" }).await?;
            n += 1;
        }
    }
    tx.commit().await?;
    Ok(Json(json!({ "photos": n })))
}

/// The settings a person used last, the newest first, each once: what a new roll can begin with.
async fn recent(State(app): State<App>, v: Visitor) -> Answer {
    let rows: Vec<(Value, DateTime<Utc>)> = sqlx::query_as("select p.edit, s.at from photos p join rolls r on r.id = p.roll_id join steps s on s.photo_id = p.id and s.n = p.rev where r.user_id = $1 and p.keep and p.edit is not null order by s.at desc limit 500").bind(v.id).fetch_all(&app.db).await?;
    let mut out: Vec<(Edit, DateTime<Utc>, usize)> = vec![];
    for (e, at) in rows {
        let e = edit_of(&Some(e)).settings();
        if e == Edit::default() { continue; }
        match out.iter_mut().find(|o| o.0 == e) {
            Some(o) => o.2 += 1,
            None => out.push((e, at, 1)),
        }
    }
    Ok(Json(out.into_iter().take(24).map(|(edit, at, n)| json!({ "edit": edit, "at": at, "photos": n })).collect()))
}

async fn steps(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>) -> Answer {
    let rows: Vec<(i32, String, Value, DateTime<Utc>)> = sqlx::query_as("select s.n, s.label, s.edit, s.at from steps s join photos p on p.id = s.photo_id join rolls r on r.id = p.roll_id where p.id = $1 and r.user_id = $2 order by s.n desc").bind(id).bind(v.id).fetch_all(&app.db).await?;
    Ok(Json(rows.into_iter().map(|(n, label, edit, at)| json!({ "n": n, "label": label, "edit": edit, "at": at })).collect()))
}

/// The table of an edit's film, from the page's own files.
fn film(dir: &str, e: &Edit) -> Option<Film> {
    let name = e.look.as_ref()?.key.strip_prefix("film:")?;
    ["open", "noncommercial"].iter().find_map(|d| image::open(format!("{dir}/films/{d}/{name}.png")).ok()).and_then(|p| Film::of(&p.into_rgb8()))
}

fn jpeg(bytes: Vec<u8>) -> Response {
    ([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=31536000, immutable")], Body::from(bytes)).into_response()
}

/// The photo with its edit, small: what the roll shows before it is developed. Made when asked for.
async fn now(State(app): State<App>, v: Visitor, Path((id, size)): Path<(Uuid, String)>) -> Answer<Response> {
    let Some((name, edge, quality)) = picture::SIZES.into_iter().find(|s| s.0 == size) else { return Err(NONE) };
    let (edit, raw): (Option<Value>, bool) = sqlx::query_as("select p.edit, p.raw from photos p join rolls r on r.id = p.roll_id where p.id = $1 and r.user_id = $2").bind(id).bind(v.id).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let (e, dir) = (edit_of(&edit), app.photo_dir(id).join("now"));
    let file = dir.join(format!("{}{name}.jpg", mark(&e, raw)));
    if let Ok(b) = tokio::fs::read(&file).await {
        return Ok(jpeg(b));
    }
    let _turn = app.eyes.acquire().await.expect("never closed");
    let (web, photo) = (app.cfg.web_dir.clone(), app.photo_dir(id));
    tokio::task::spawn_blocking(move || -> std::io::Result<Vec<u8>> {
        let base = picture::read(&photo.join("m.jpg")).map_err(|_| std::io::Error::other("no copy"))?.0;
        let pic = engine::develop(&base, &base, &e, film(&web, &e), edge);
        // of the earlier edits nothing is kept
        let stem = mark(&e, raw);
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if !f.file_name().to_string_lossy().starts_with(&stem) { let _ = std::fs::remove_file(f.path()); }
        }
        std::fs::create_dir_all(&dir)?;
        let part = file.with_extension(format!("{}.part", Uuid::new_v4()));
        picture::write(&pic, &part, quality, None)?;
        std::fs::rename(&part, &file)?;
        std::fs::read(&file)
    }).await.map_err(|_| Fail(StatusCode::INTERNAL_SERVER_ERROR, "The preview broke."))?.map(jpeg).map_err(disk)
}

/// `Night ride` → `night-ride`; a name without Latin letters → `roll`.
pub fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    let s = s.split_whitespace().take(6).collect::<Vec<_>>().join("-");
    if s.is_empty() { "roll".into() } else { s }
}

/// Begins the next version: the kept photos with the edits they have at this moment.
async fn develop(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>) -> Answer {
    let mut tx = app.db.begin().await?;
    let (name,): (String,) = sqlx::query_as("select name from rolls where id = $1 and user_id = $2 for update").bind(id).bind(v.id).fetch_optional(&mut *tx).await?.ok_or(NONE)?;
    let going: Option<(i32,)> = sqlx::query_as("select n from versions where roll_id = $1 and done_at is null").bind(id).fetch_optional(&mut *tx).await?;
    if let Some((n,)) = going {
        return Ok(Json(json!({ "n": n })));
    }
    let photos: Vec<(Uuid, Option<Value>, bool)> = sqlx::query_as("select id, edit, raw from photos where roll_id = $1 and keep order by taken_at nulls last, name, id").bind(id).fetch_all(&mut *tx).await?;
    if photos.is_empty() {
        return Err(Fail(StatusCode::BAD_REQUEST, "There is no photo to develop in this roll."));
    }
    let (version, n): (Uuid, i32) = sqlx::query_as("insert into versions (roll_id, n) values ($1, (select coalesce(max(n), 0) + 1 from versions where roll_id = $1)) returning id, n").bind(id).fetch_one(&mut *tx).await?;
    let wide = photos.len().to_string().len().max(2);
    for (i, (photo, edit, raw)) in photos.iter().enumerate() {
        let e = edit_of(edit);
        let (print,): (Uuid,) = sqlx::query_as("insert into prints (photo_id, mark, edit) values ($1, $2, $3) on conflict (photo_id, mark) do update set state = case when prints.state = 'bad' then 'wait' else prints.state end returning id")
            .bind(photo).bind(mark(&e, *raw)).bind(serde_json::to_value(&e).expect("an edit is text")).fetch_one(&mut *tx).await?;
        sqlx::query("insert into version_prints (version_id, print_id, pos, name) values ($1, $2, $3, $4)").bind(version).bind(print).bind(i as i32).bind(format!("{}-{:0wide$}.jpg", slug(&name), i + 1)).execute(&mut *tx).await?;
    }
    finish(&mut tx).await?;
    tx.commit().await?;
    app.work.notify_one();
    Ok(Json(json!({ "n": n })))
}

/// Versions whose prints are all there are done.
async fn finish(tx: &mut sqlx::PgConnection) -> sqlx::Result<()> {
    sqlx::query("update versions v set done_at = now() where done_at is null and not exists (select 1 from version_prints w join prints q on q.id = w.print_id where w.version_id = v.id and q.state <> 'done')").execute(tx).await.map(|_| ())
}

/// Gives a version in the making up; what is ready is used by the next one.
async fn stop(State(app): State<App>, v: Visitor, Path(id): Path<Uuid>) -> Answer<StatusCode> {
    sqlx::query("delete from versions v using rolls r where r.id = v.roll_id and v.roll_id = $1 and r.user_id = $2 and v.done_at is null").bind(id).bind(v.id).execute(&app.db).await?;
    sqlx::query("delete from prints q where q.state <> 'done' and not exists (select 1 from version_prints w where w.print_id = q.id)").execute(&app.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn version(State(app): State<App>, v: Visitor, Path((id, n)): Path<(Uuid, i32)>) -> Answer {
    let (version, at): (Uuid, Option<DateTime<Utc>>) = sqlx::query_as("select v.id, v.done_at from versions v join rolls r on r.id = v.roll_id where r.id = $1 and r.user_id = $2 and v.n = $3").bind(id).bind(v.id).bind(n).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let rows: Vec<(Uuid, Uuid, String, String, i32, i32, i64)> = sqlx::query_as("select q.id, q.photo_id, w.name, q.state, q.width, q.height, q.size from version_prints w join prints q on q.id = w.print_id where w.version_id = $1 order by w.pos").bind(version).fetch_all(&app.db).await?;
    Ok(Json(json!({ "n": n, "done": at.is_some(), "at": at.map(|a| a.timestamp()), "prints": rows.into_iter().map(|(id, photo, name, state, w, h, size)| json!({ "id": id, "photo": photo, "name": name, "state": state, "width": w, "height": h, "size": size })).collect::<Vec<_>>() })))
}

/// Makes the prints that wait, one after another, for as long as the server runs.
pub async fn work(app: App) {
    loop {
        match next(&app).await {
            Ok(true) => {}
            Ok(false) => { let _ = tokio::time::timeout(std::time::Duration::from_secs(30), app.work.notified()).await; }
            Err(e) => {
                tracing::error!("developing: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        }
    }
}

pub async fn next(app: &App) -> sqlx::Result<bool> {
    let job: Option<(Uuid, Uuid, String, Option<Value>, Option<NaiveDateTime>)> = sqlx::query_as(
        "select q.id, q.photo_id, q.mark, q.edit, p.taken_at from prints q join photos p on p.id = q.photo_id left join version_prints w on w.print_id = q.id where q.state = 'wait' order by q.created_at, w.pos limit 1",
    ).fetch_optional(&app.db).await?;
    let Some((id, photo, mark, edit, taken)) = job else { return Ok(false) };
    let (dir, web) = (app.photo_dir(photo), app.cfg.web_dir.clone());
    let made = {
        let _turn = app.hands.acquire().await.expect("never closed");
        tokio::task::spawn_blocking(move || -> Result<(u32, u32, i64, i64), String> {
            let e = edit_of(&edit);
            let original = picture::original(&dir).ok_or("the original is gone")?;
            let pic = Original::read(&original).map_err(|e| format!("{e:?}"))?.0;
            let base = picture::fit(&pic.plain(), 1600);
            // of a RAW every tone goes into the finished photo
            let out = match &pic {
                Original::Jpeg(p) => engine::develop(p, &base, &e, film(&web, &e), 0),
                Original::Raw(p) => engine::develop(p, &base, &e, film(&web, &e), 0),
            };
            drop(pic);
            let to = dir.join("prints");
            let save = || -> std::io::Result<(i64, i64)> {
                std::fs::create_dir_all(&to)?;
                let part = to.join(format!("{mark}.part"));
                picture::write(&out, &part, 93, taken.map(picture::when))?;
                picture::small(&out, &to, &mark)?;
                let bytes = std::fs::read(&part)?;
                std::fs::rename(&part, to.join(format!("{mark}.jpg")))?;
                Ok((bytes.len() as i64, crc32fast::hash(&bytes) as i64))
            };
            let (size, crc) = save().map_err(|e| e.to_string())?;
            Ok((out.width(), out.height(), size, crc))
        }).await.unwrap_or_else(|e| Err(e.to_string()))
    };
    let mut tx = app.db.begin().await?;
    match made {
        Ok((w, h, size, crc)) => { sqlx::query("update prints set state = 'done', width = $2, height = $3, size = $4, crc = $5 where id = $1").bind(id).bind(w as i32).bind(h as i32).bind(size).bind(crc).execute(&mut *tx).await?; }
        Err(e) => {
            tracing::error!("print {id}: {e}");
            sqlx::query("update prints set state = 'bad' where id = $1").bind(id).execute(&mut *tx).await?;
        }
    }
    finish(&mut tx).await?;
    tx.commit().await?;
    Ok(true)
}

async fn again(State(app): State<App>, v: Visitor, Path((id, n)): Path<(Uuid, i32)>) -> Answer<StatusCode> {
    sqlx::query("update prints q set state = 'wait' from version_prints w, versions v, rolls r where w.print_id = q.id and v.id = w.version_id and r.id = v.roll_id and r.id = $1 and r.user_id = $2 and v.n = $3 and q.state = 'bad'").bind(id).bind(v.id).bind(n).execute(&app.db).await?;
    app.work.notify_one();
    Ok(StatusCode::NO_CONTENT)
}

/// A finished photo on the disk.
pub struct Print { pub file: PathBuf, pub name: String, pub size: i64, pub crc: u32, pub at: DateTime<Utc> }

/// The finished photos of `ids` that are this person's, in the order of their version.
pub async fn prints(app: &App, user: Uuid, ids: &[Uuid]) -> sqlx::Result<Vec<Print>> {
    let rows: Vec<(Uuid, String, String, i64, i64, DateTime<Utc>)> = sqlx::query_as(
        "select distinct on (q.id) q.photo_id, q.mark, w.name, q.size, q.crc, q.created_at from prints q join version_prints w on w.print_id = q.id join versions v on v.id = w.version_id join rolls r on r.id = v.roll_id
         where q.id = any($1) and r.user_id = $2 and q.state = 'done' order by q.id, v.n desc").bind(ids).bind(user).fetch_all(&app.db).await?;
    let mut out: Vec<Print> = rows.into_iter().map(|(photo, mark, name, size, crc, at)| Print { file: app.photo_dir(photo).join("prints").join(format!("{mark}.jpg")), name, size, crc: crc as u32, at }).collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[derive(Deserialize)]
struct Want { #[serde(default)] save: bool }

async fn print(State(app): State<App>, v: Visitor, Path((id, size)): Path<(Uuid, String)>, Query(w): Query<Want>) -> Answer<Response> {
    let p = prints(&app, v.id, &[id]).await?.pop().ok_or(NONE)?;
    let stem = p.file.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
    let file = match size.as_str() { "s" | "m" => p.file.with_file_name(format!("{stem}{size}.jpg")), "full" => p.file.clone(), _ => return Err(NONE) };
    let mut r = jpeg(tokio::fs::read(file).await.map_err(disk)?);
    if w.save {
        r.headers_mut().insert(header::CONTENT_DISPOSITION, attachment(&p.name));
    }
    Ok(r)
}
fn attachment(name: &str) -> header::HeaderValue {
    header::HeaderValue::from_str(&format!("attachment; filename=\"{}\"", name.replace(|c: char| !c.is_ascii_alphanumeric() && !"-_.".contains(c), "-"))).expect("plain letters")
}

#[derive(Deserialize)]
struct Take { prints: Vec<Uuid>, #[serde(default)] zip: bool }

/// An address for an hour that opens without the cookie: programs that download by themselves have none.
async fn link(State(app): State<App>, v: Visitor, Json(t): Json<Take>) -> Answer {
    let p = prints(&app, v.id, &t.prints).await?;
    if p.is_empty() || (p.len() > 1 && !t.zip) {
        return Err(NONE);
    }
    if p.iter().map(|p| p.size).sum::<i64>() > 3_900_000_000 {
        return Err(Fail(StatusCode::BAD_REQUEST, "More than 3.9 GB at once. Take the photos in parts."));
    }
    let name = if t.zip { format!("{}.zip", p[0].name.rsplit_once('-').map_or("roll", |x| x.0)) } else { p[0].name.clone() };
    let mut b = [0u8; 24];
    rand::rng().fill_bytes(&mut b);
    let key = hex::encode(b);
    sqlx::query("delete from links where expires_at < now()").execute(&app.db).await?;
    sqlx::query("insert into links (key_hash, user_id, name, prints, zip, expires_at) values ($1, $2, $3, $4, $5, now() + interval '1 hour')").bind(Sha256::digest(&key).to_vec()).bind(v.id).bind(&name).bind(&t.prints).bind(t.zip).execute(&app.db).await?;
    Ok(Json(json!({ "url": format!("{}/d/{key}/{name}", app.cfg.public_url), "name": name })))
}

async fn taken_away(State(app): State<App>, Path((key, _)): Path<(String, String)>) -> Answer<Response> {
    let (user, name, ids, zip): (Uuid, String, Vec<Uuid>, bool) = sqlx::query_as("select user_id, name, prints, zip from links where key_hash = $1 and expires_at > now()").bind(Sha256::digest(&key).to_vec()).fetch_optional(&app.db).await?.ok_or(NONE)?;
    let p = prints(&app, user, &ids).await?;
    let head = |kind: &str, size: i64| [(header::CONTENT_TYPE, header::HeaderValue::from_str(kind).expect("a type")), (header::CONTENT_LENGTH, size.into()), (header::CONTENT_DISPOSITION, attachment(&name)), (header::ACCESS_CONTROL_ALLOW_ORIGIN, header::HeaderValue::from_static("https://web.telegram.org")), (header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"))];
    if !zip {
        let p = p.first().ok_or(NONE)?;
        let f = tokio::fs::File::open(&p.file).await.map_err(disk)?;
        return Ok((head("image/jpeg", p.size), Body::from_stream(tokio_util::io::ReaderStream::new(f))).into_response());
    }
    if p.is_empty() {
        return Err(NONE);
    }
    let size = p.iter().map(|p| p.size + 2 * p.name.len() as i64 + 30 + 46).sum::<i64>() + 22;
    let (mut to, from) = tokio::io::duplex(1 << 18);
    tokio::spawn(async move { if let Err(e) = zipped(&p, &mut to).await { tracing::info!("an archive was not taken whole: {e}"); } });
    Ok((head("application/zip", size), Body::from_stream(tokio_util::io::ReaderStream::new(from))).into_response())
}

/// An archive without packing: photos are packed already.
async fn zipped(p: &[Print], to: &mut (impl AsyncWriteExt + Unpin)) -> std::io::Result<()> {
    use chrono::{Datelike, Timelike};
    let (mut end, mut at) = (vec![], 0u32);
    for f in p {
        let (d, t) = ((f.at.year() - 1980) as u16 * 512 + f.at.month() as u16 * 32 + f.at.day() as u16, f.at.hour() as u16 * 2048 + f.at.minute() as u16 * 32 + f.at.second() as u16 / 2);
        let mut c = vec![];
        for v in [20u16, 0x800, 0, t, d] { c.extend(v.to_le_bytes()); }
        for v in [f.crc, f.size as u32, f.size as u32] { c.extend(v.to_le_bytes()); }
        c.extend((f.name.len() as u16).to_le_bytes());
        c.extend([0, 0]);
        to.write_all(b"PK\x03\x04").await?;
        to.write_all(&c).await?;
        to.write_all(f.name.as_bytes()).await?;
        tokio::io::copy(&mut tokio::fs::File::open(&f.file).await?, to).await?;
        end.extend(b"PK\x01\x02\x14\0");
        end.extend(&c);
        end.extend([0u8; 10]);
        end.extend(at.to_le_bytes());
        end.extend(f.name.as_bytes());
        at += 30 + f.name.len() as u32 + f.size as u32;
    }
    let n = (p.len() as u16).to_le_bytes();
    to.write_all(&end).await?;
    to.write_all(b"PK\x05\x06\0\0\0\0").await?;
    to.write_all(&[n, n].concat()).await?;
    to.write_all(&(end.len() as u32).to_le_bytes()).await?;
    to.write_all(&at.to_le_bytes()).await?;
    to.write_all(&[0, 0]).await?;
    to.shutdown().await
}

pub fn routes() -> Router<App> {
    Router::new()
        .route("/api/photos/{id}/edit", put(save))
        .route("/api/rolls/{id}/look", put(dress))
        .route("/api/looks", get(recent))
        .route("/api/photos/{id}/steps", get(steps))
        .route("/api/photos/{id}/now/{size}", get(now))
        .route("/api/rolls/{id}/develop", post(develop).delete(stop))
        .route("/api/rolls/{id}/versions/{n}", get(version))
        .route("/api/rolls/{id}/versions/{n}/again", post(again))
        .route("/api/prints/{id}/{size}", get(print))
        .route("/api/links", post(link))
        .route("/d/{key}/{name}", get(taken_away))
}
