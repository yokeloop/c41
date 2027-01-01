//! What goes through the chat with the bot: photos in, finished photos out, and the door of the browser.
use crate::{app::{App, Fail, Visitor, set_cookie}, people::{self, Entry}, rolls::{self, Answer, NONE}, studio, telegram};
use axum::{Json, Router, extract::{Path, State}, http::StatusCode, response::{IntoResponse, Response}, routing::{get, post}};
use rand::{Rng, RngCore, seq::SliceRandom};
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use uuid::Uuid;

/// The most a bot may fetch and send: https://core.telegram.org/bots/api
const FETCH: i64 = 20 << 20;
const SEND: i64 = 49 << 20;

/// A call of the Bot API; waits when Telegram asks to slow down. The address holds the key and never gets into an error.
async fn call(app: &App, method: &str, form: impl Fn() -> reqwest::RequestBuilder) -> Result<Value, String> {
    for _ in 0..5 {
        let r: Value = form().send().await.map_err(|e| e.without_url().to_string())?.json().await.map_err(|e| e.without_url().to_string())?;
        if r["ok"] == true {
            return Ok(r["result"].clone());
        }
        match r["parameters"]["retry_after"].as_u64() {
            Some(s) => tokio::time::sleep(Duration::from_secs(s.min(60) + 1)).await,
            None => return Err(format!("{method}: {}", r["description"].as_str().unwrap_or("no answer"))),
        }
    }
    let _ = app;
    Err(format!("{method}: Telegram asks to wait"))
}
fn at(app: &App, method: &str) -> String {
    format!("{}/bot{}/{method}", app.cfg.telegram_api, app.cfg.bot_token)
}
async fn tell(app: &App, chat: i64, text: &str, button: Option<(&str, String)>) -> Result<Value, String> {
    let mut b = json!({ "chat_id": chat, "text": text });
    if let Some((t, url)) = button {
        b["reply_markup"] = json!({ "inline_keyboard": [[{ "text": t, "web_app": { "url": url } }]] });
    }
    call(app, "sendMessage", || app.http.post(at(app, "sendMessage")).json(&b)).await
}

/// An update of Telegram: the answer is a method the webhook's own reply carries.
pub async fn update(app: &App, u: &Value) -> sqlx::Result<Option<Value>> {
    if let Some(q) = u.get("callback_query") {
        return pressed(app, q).await;
    }
    let Some(m) = u.get("message") else { return Ok(None) };
    let (Some(chat), Some(from)) = (m["chat"]["id"].as_i64(), m["from"]["id"].as_i64()) else { return Ok(None) };
    if m["chat"]["type"] != "private" {
        return Ok(None);
    }
    let say = |t: &str| Some(json!({ "method": "sendMessage", "chat_id": chat, "text": t }));
    if let Some(ask) = m["text"].as_str().and_then(|t| t.strip_prefix("/start in_")) {
        return door(app, chat, ask).await;
    }
    let file = if m["document"].is_object() { Some((&m["document"], false)) } else { m["photo"].as_array().and_then(|p| p.last()).map(|p| (p, true)) };
    if let Some((f, packed)) = file {
        let Entry::In(user) = people::enter(&app.db, &app.cfg.signup, "telegram", &from.to_string(), &name_of(&m["from"])).await? else { return Ok(telegram::answer(u, false, "")) };
        let what = json!({ "once": format!("{chat}:{}", m["message_id"]), "file": f["file_id"], "name": f["file_name"].as_str().unwrap_or("photo.jpg"), "size": f["file_size"].as_i64().unwrap_or(0), "packed": packed });
        sqlx::query("insert into chats (user_id, chat, way, what) values ($1, $2, 'in', $3) on conflict do nothing").bind(user).bind(chat).bind(what).execute(&app.db).await?;
        app.post.notify_one();
        return Ok(None);
    }
    if m["video"].is_object() {
        return Ok(say("c41 takes photos only, as JPEG."));
    }
    Ok(telegram::answer(u, app.cfg.signup.takes(&format!("telegram:{from}")), &app.cfg.public_url))
}
fn name_of(from: &Value) -> String {
    [&from["first_name"], &from["last_name"]].iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" ")
}

// --- the door: the page shows a number, the person presses the same one here ---

async fn knock(State(app): State<App>) -> Answer {
    sqlx::query("delete from doors where expires_at < now()").execute(&app.db).await?;
    let (open,): (i64,) = sqlx::query_as("select count(*) from doors").fetch_one(&app.db).await?;
    if open > 500 {
        return Err(Fail(StatusCode::TOO_MANY_REQUESTS, "Too many people at the door. Try again in a minute."));
    }
    let (mut k, mut a) = ([0u8; 32], [0u8; 12]);
    rand::rng().fill_bytes(&mut k);
    rand::rng().fill_bytes(&mut a);
    let (key, ask, number) = (hex::encode(k), hex::encode(a), rand::rng().random_range(10..100));
    sqlx::query("insert into doors (key_hash, ask, number, expires_at) values ($1, $2, $3, now() + interval '5 minutes')").bind(Sha256::digest(&key).to_vec()).bind(&ask).bind(number).execute(&app.db).await?;
    Ok(Json(json!({ "key": key, "number": number, "link": format!("https://t.me/{}?start=in_{ask}", app.bot.get().map_or("c41app", |s| s)) })))
}

async fn door(app: &App, chat: i64, ask: &str) -> sqlx::Result<Option<Value>> {
    let Some((number,)): Option<(i32,)> = sqlx::query_as("select number from doors where ask = $1 and expires_at > now() and user_id is null").bind(ask).fetch_optional(&app.db).await? else {
        return Ok(Some(json!({ "method": "sendMessage", "chat_id": chat, "text": "This sign-in is over. Begin again on the page." })));
    };
    let mut three = vec![number];
    {
        let mut r = rand::rng();
        while three.len() < 3 {
            let n = r.random_range(10..100);
            if !three.contains(&n) { three.push(n); }
        }
        three.shuffle(&mut r);
    }
    let row: Vec<Value> = three.iter().map(|n| json!({ "text": n.to_string(), "callback_data": format!("in:{ask}:{n}") })).collect();
    Ok(Some(json!({ "method": "sendMessage", "chat_id": chat, "text": "Somebody signs in to c41 in a browser. If it is you, press the number you see on that page. If not, do nothing.", "reply_markup": { "inline_keyboard": [row] } })))
}

async fn pressed(app: &App, q: &Value) -> sqlx::Result<Option<Value>> {
    let mut d = q["data"].as_str().unwrap_or_default().split(':');
    let (Some("in"), Some(ask), Some(Ok(n)), Some(chat), Some(from)) = (d.next(), d.next(), d.next().map(str::parse::<i32>), q["message"]["chat"]["id"].as_i64(), q["from"]["id"].as_i64()) else { return Ok(None) };
    let text = {
        let right: Option<(i32,)> = sqlx::query_as("select number from doors where ask = $1 and expires_at > now() and user_id is null").bind(ask).fetch_optional(&app.db).await?;
        match right {
            None => "This sign-in is over. Begin again on the page.",
            // one wrong number shuts the door
            Some((r,)) if r != n => {
                sqlx::query("delete from doors where ask = $1").bind(ask).execute(&app.db).await?;
                "That was not the number. Nobody was let in; begin again on the page."
            }
            Some(_) => match people::enter(&app.db, &app.cfg.signup, "telegram", &from.to_string(), &name_of(&q["from"])).await? {
                Entry::In(user) => {
                    sqlx::query("update doors set user_id = $2 where ask = $1").bind(ask).bind(user).execute(&app.db).await?;
                    "Signed in. Go back to the page."
                }
                Entry::Closed => "c41 is not open to everybody yet.",
                Entry::Blocked => "This account is closed.",
            },
        }
    };
    Ok(Some(json!({ "method": "editMessageText", "chat_id": chat, "message_id": q["message"]["message_id"], "text": text })))
}

#[derive(Deserialize)]
struct Key { key: String }

async fn wait(State(app): State<App>, Json(k): Json<Key>) -> Answer<Response> {
    let hash = Sha256::digest(&k.key).to_vec();
    let (user,): (Option<Uuid>,) = sqlx::query_as("select user_id from doors where key_hash = $1 and expires_at > now()").bind(&hash).fetch_optional(&app.db).await?.ok_or(Fail(StatusCode::GONE, "The time is over."))?;
    let Some(user) = user else { return Ok(StatusCode::ACCEPTED.into_response()) };
    if sqlx::query("delete from doors where key_hash = $1").bind(&hash).execute(&app.db).await?.rows_affected() == 0 {
        return Err(Fail(StatusCode::GONE, "The time is over."));
    }
    let key = people::open_visit(&app.db, user).await?;
    Ok((set_cookie(&key, people::VISIT_DAYS as i64 * 86400), StatusCode::NO_CONTENT).into_response())
}

// --- photos out and in ---

#[derive(Deserialize)]
struct Send { prints: Vec<Uuid> }

async fn send(State(app): State<App>, v: Visitor, Json(s): Json<Send>) -> Answer {
    let (chat,): (String,) = sqlx::query_as("select subject from identities where user_id = $1 and provider = 'telegram'").bind(v.id).fetch_optional(&app.db).await?.ok_or(Fail(StatusCode::BAD_REQUEST, "This account has no Telegram."))?;
    let p = studio::prints(&app, v.id, &s.prints).await?;
    if p.is_empty() {
        return Err(NONE);
    }
    if p.iter().any(|p| p.size > SEND) {
        return Err(Fail(StatusCode::BAD_REQUEST, "A bot cannot send a photo larger than 49 MB. Save it instead."));
    }
    let (id,): (i64,) = sqlx::query_as("insert into chats (user_id, chat, way, what) values ($1, $2, 'out', $3) returning id").bind(v.id).bind(chat.parse::<i64>().unwrap_or(0)).bind(json!({ "prints": s.prints, "sent": 0 })).fetch_one(&app.db).await?;
    app.post.notify_one();
    Ok(Json(json!({ "id": id, "photos": p.len() })))
}

async fn sent(State(app): State<App>, v: Visitor, Path(id): Path<i64>) -> Answer {
    let (state, error): (String, Option<String>) = sqlx::query_as("select state, error from chats where id = $1 and user_id = $2 and way = 'out'").bind(id).bind(v.id).fetch_optional(&app.db).await?.ok_or(NONE)?;
    Ok(Json(json!({ "state": state, "error": error })))
}

/// Carries what waits, one after another, for as long as the server runs.
pub async fn work(app: App) {
    loop {
        match next(&app).await {
            Ok(true) => {}
            Ok(false) => { let _ = tokio::time::timeout(Duration::from_secs(if matches!(tell_loaded(&app).await, Ok(true)) { 1 } else { 30 }), app.post.notified()).await; }
            Err(e) => {
                tracing::error!("the chat: {e}");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

pub async fn next(app: &App) -> sqlx::Result<bool> {
    let job: Option<(i64, Uuid, i64, String, Value)> = sqlx::query_as("select id, user_id, chat, way, what from chats where state = 'wait' order by id limit 1").fetch_optional(&app.db).await?;
    let Some((id, user, chat, way, what)) = job else { return Ok(false) };
    let r = if way == "out" { carry_out(app, id, user, chat, &what).await } else { carry_in(app, id, user, &what).await };
    match r {
        Ok(()) => sqlx::query("update chats set state = 'done' where id = $1").bind(id).execute(&app.db).await?,
        Err(e) => {
            tracing::warn!("the chat, {way}: {e}");
            sqlx::query("update chats set state = 'bad', error = $2 where id = $1").bind(id).bind(e).execute(&app.db).await?
        }
    };
    Ok(true)
}

async fn carry_out(app: &App, id: i64, user: Uuid, chat: i64, what: &Value) -> Result<(), String> {
    let ids: Vec<Uuid> = serde_json::from_value(what["prints"].clone()).map_err(|e| e.to_string())?;
    let all = studio::prints(app, user, &ids).await.map_err(|e| e.to_string())?;
    // after a restart it goes on from the pack that was not sent
    let mut done = what["sent"].as_u64().unwrap_or(0) as usize;
    while done < all.len() {
        let (mut n, mut size) = (0, 0);
        while done + n < all.len() && n < 10 && (n == 0 || size + all[done + n].size <= SEND) {
            size += all[done + n].size;
            n += 1;
        }
        let mut files = vec![];
        for p in &all[done..done + n] {
            files.push((p.name.clone(), tokio::fs::read(&p.file).await.map_err(|e| e.to_string())?));
        }
        let part = |i: usize| Part::bytes(files[i].1.clone()).file_name(files[i].0.clone()).mime_str("image/jpeg").expect("a type");
        if n == 1 {
            call(app, "sendDocument", || app.http.post(at(app, "sendDocument")).multipart(Form::new().text("chat_id", chat.to_string()).part("document", part(0)))).await?;
        } else {
            let media: Vec<Value> = (0..n).map(|i| json!({ "type": "document", "media": format!("attach://f{i}") })).collect();
            call(app, "sendMediaGroup", || {
                let f = Form::new().text("chat_id", chat.to_string()).text("media", serde_json::to_string(&media).expect("text"));
                app.http.post(at(app, "sendMediaGroup")).multipart((0..n).fold(f, |f, i| f.part(format!("f{i}"), part(i))))
            }).await?;
        }
        done += n;
        sqlx::query("update chats set what = jsonb_set(what, '{sent}', to_jsonb($2::int)) where id = $1").bind(id).bind(done as i32).execute(&app.db).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

async fn carry_in(app: &App, id: i64, user: Uuid, what: &Value) -> Result<(), String> {
    let text = |k: &str| what[k].as_str().unwrap_or_default().to_string();
    let (name, size) = (text("name"), what["size"].as_i64().unwrap_or(0));
    if size > FETCH {
        return Err("larger than 20 MB: load it in the app".into());
    }
    let mut c = app.db.acquire().await.map_err(|e| e.to_string())?;
    rolls::room(&mut c, user, size).await.map_err(|e| e.1.to_string())?;
    drop(c);
    let file = call(app, "getFile", || app.http.get(at(app, "getFile")).query(&[("file_id", text("file"))])).await?;
    let path = file["file_path"].as_str().ok_or("Telegram gave no file")?;
    let bytes = app.http.get(format!("{}/file/bot{}/{path}", app.cfg.telegram_api, app.cfg.bot_token)).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?.bytes().await.map_err(|e| e.without_url().to_string())?;
    // what came within a quarter of an hour goes into one roll
    let roll: Option<(Uuid,)> = sqlx::query_as("select roll_id from chats where user_id = $1 and way = 'in' and roll_id is not null and at > now() - interval '15 minutes' order by id desc limit 1").bind(user).fetch_optional(&app.db).await.map_err(|e| e.to_string())?;
    let (roll,) = match roll {
        Some(r) => r,
        None => sqlx::query_as("insert into rolls (user_id, name) values ($1, 'From Telegram, ' || to_char(now(), 'FMDD FMMonth')) returning id").bind(user).fetch_one(&app.db).await.map_err(|e| e.to_string())?,
    };
    sqlx::query("update chats set roll_id = $2 where id = $1").bind(id).bind(roll).execute(&app.db).await.map_err(|e| e.to_string())?;
    let part = app.part(Uuid::new_v4());
    tokio::fs::write(&part, &bytes).await.map_err(|e| e.to_string())?;
    rolls::admit(app, roll, &format!("telegram|{}", text("once")), &rolls::name_of(&name, "photo.jpg"), &part).await.map(|_| ()).map_err(|e| e.1.to_string())
}

/// One message for a pack, once it is quiet; true while one is still to come.
pub async fn tell_loaded(app: &App) -> sqlx::Result<bool> {
    let packs: Vec<(Uuid, i64, bool)> = sqlx::query_as("select user_id, chat, max(at) < now() - interval '3 seconds' and bool_and(state <> 'wait') from chats where way = 'in' and not told group by 1, 2").fetch_all(&app.db).await?;
    let mut more = false;
    for (user, chat, quiet) in packs {
        if !quiet {
            more = true;
            continue;
        }
        let rows: Vec<(String, Option<String>, Option<Uuid>, Value)> = sqlx::query_as("update chats set told = true where user_id = $1 and chat = $2 and way = 'in' and not told and state <> 'wait' returning state, error, roll_id, what").bind(user).bind(chat).fetch_all(&app.db).await?;
        let (good, bad): (Vec<_>, Vec<_>) = rows.iter().partition(|r| r.0 == "done");
        let many = |n: usize| if n == 1 { "1 photo".to_string() } else { format!("{n} photos") };
        let mut t = vec![];
        if !good.is_empty() { t.push(format!("{} loaded.", many(good.len()))); }
        for b in bad.iter().take(5) { t.push(format!("{}: {}", b.3["name"].as_str().unwrap_or("A file"), b.1.as_deref().unwrap_or("did not load"))); }
        if good.iter().any(|r| r.3["packed"] == true) { t.push("Telegram makes photos smaller. Send them as files to keep the full size.".into()); }
        let button = good.iter().rev().find_map(|r| r.2).map(|r| ("Open the roll", format!("{}/r/{r}", app.cfg.public_url)));
        if let Err(e) = tell(app, chat, &t.join("\n"), button).await { tracing::warn!("the chat: {e}"); }
    }
    Ok(more)
}

pub fn routes() -> Router<App> {
    Router::new().route("/api/auth/door", post(knock)).route("/api/auth/door/wait", post(wait)).route("/api/sends", post(send)).route("/api/sends/{id}", get(sent))
}
