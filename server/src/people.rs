//! Accounts and visits.
use crate::config::Signup;
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

pub const VISIT_DAYS: i32 = 60;

#[derive(Debug, PartialEq)]
pub enum Entry {
    In(Uuid),
    /// Nobody new gets in now.
    Closed,
    Blocked,
}

/// The account behind a way of signing in; the first time makes it, when sign-up allows.
pub async fn enter(db: &PgPool, signup: &Signup, provider: &str, subject: &str, name: &str) -> sqlx::Result<Entry> {
    let mut tx = db.begin().await?;
    // two first visits at once must not make two accounts
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))").bind(format!("{provider}:{subject}")).execute(&mut *tx).await?;
    let known: Option<(Uuid, bool)> =
        sqlx::query_as("select u.id, u.blocked_at is not null from identities i join users u on u.id = i.user_id where i.provider = $1 and i.subject = $2")
            .bind(provider).bind(subject).fetch_optional(&mut *tx).await?;
    if let Some((id, blocked)) = known {
        return Ok(if blocked { Entry::Blocked } else { Entry::In(id) });
    }
    if !signup.takes(&format!("{provider}:{subject}")) {
        return Ok(Entry::Closed);
    }
    let (id,): (Uuid,) = sqlx::query_as("insert into users (name) values ($1) returning id").bind(name).fetch_one(&mut *tx).await?;
    sqlx::query("insert into identities (provider, subject, user_id) values ($1, $2, $3)").bind(provider).bind(subject).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Entry::In(id))
}

fn digest(key: &str) -> Vec<u8> {
    Sha256::digest(key.as_bytes()).to_vec()
}

/// A new visit; the key goes into the cookie and is kept nowhere.
pub async fn open_visit(db: &PgPool, user: Uuid) -> sqlx::Result<String> {
    let mut b = [0u8; 32];
    rand::rng().fill_bytes(&mut b);
    let key = hex::encode(b);
    sqlx::query("insert into sessions (key_hash, user_id, expires_at) values ($1, $2, now() + make_interval(days => $3))").bind(digest(&key)).bind(user).bind(VISIT_DAYS).execute(db).await?;
    sqlx::query("delete from sessions where expires_at < now()").execute(db).await?;
    Ok(key)
}

/// The key that opens pictures only, made of the key of the visit: one cannot go back from it.
pub fn view_key(key: &str) -> String {
    hex::encode(digest(&format!("view|{key}")))
}
pub async fn allow_view(db: &PgPool, key: &str) -> sqlx::Result<String> {
    let view = view_key(key);
    sqlx::query("update sessions set view_hash = $2 where key_hash = $1").bind(digest(key)).bind(digest(&view)).execute(db).await?;
    Ok(view)
}

pub async fn viewer(db: &PgPool, view: &str) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as("select u.id, u.name from sessions s join users u on u.id = s.user_id where s.view_hash = $1 and s.expires_at > now() and u.blocked_at is null").bind(digest(view)).fetch_optional(db).await
}

pub async fn visitor(db: &PgPool, key: &str) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as("select u.id, u.name from sessions s join users u on u.id = s.user_id where s.key_hash = $1 and s.expires_at > now() and u.blocked_at is null").bind(digest(key)).fetch_optional(db).await
}

pub async fn close_visit(db: &PgPool, key: &str) -> sqlx::Result<()> {
    sqlx::query("delete from sessions where key_hash = $1").bind(digest(key)).execute(db).await.map(|_| ())
}
