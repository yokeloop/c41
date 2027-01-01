//! Telegram: who opens the Mini App, and the bot.
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Launch data older than this opens nothing.
pub const MAX_AGE: i64 = 24 * 3600;

#[derive(Deserialize, Debug, PartialEq)]
pub struct TgUser {
    pub id: i64,
    pub first_name: String,
    #[serde(default)]
    pub last_name: Option<String>,
}

impl TgUser {
    pub fn name(&self) -> String {
        match &self.last_name {
            Some(l) if !l.is_empty() => format!("{} {l}", self.first_name),
            _ => self.first_name.clone(),
        }
    }
}

fn hmac(key: &[u8], data: &[u8]) -> HmacSha256 {
    let mut m = HmacSha256::new_from_slice(key).expect("HMAC takes a key of any length");
    m.update(data);
    m
}

/// The user of Mini App launch data, when Telegram signed it with this bot's key and it is fresh.
/// https://core.telegram.org/bots/webapps#validating-data-received-via-the-mini-app
pub fn launch_user(init_data: &str, bot_token: &str, now: i64) -> Option<TgUser> {
    let mut pairs: Vec<(String, String)> = url::form_urlencoded::parse(init_data.as_bytes()).into_owned().collect();
    let hash = pairs.iter().position(|(k, _)| k == "hash").map(|i| pairs.remove(i).1)?;
    // the same key twice: what was signed and what is read could differ
    pairs.sort();
    if pairs.windows(2).any(|w| w[0].0 == w[1].0) {
        return None;
    }
    let check = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
    let secret = hmac(b"WebAppData", bot_token.as_bytes()).finalize().into_bytes();
    hmac(&secret, check.as_bytes()).verify_slice(&hex::decode(hash).ok()?).ok()?;
    let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let at: i64 = get("auth_date")?.parse().ok()?;
    if at > now + 60 || now - at > MAX_AGE {
        return None;
    }
    serde_json::from_str(get("user")?).ok()
}

/// What the bot answers to an update: the method's body for `sendMessage`, sent as the reply to the webhook itself.
pub fn answer(update: &Value, allowed: bool, public_url: &str) -> Option<Value> {
    let m = update.get("message")?;
    if m["chat"]["type"] != "private" {
        return None;
    }
    let chat = m["chat"]["id"].as_i64()?;
    Some(if allowed {
        json!({
            "method": "sendMessage", "chat_id": chat, "text": "Your rolls are in the app. Photos sent here as files go into a new roll.",
            "reply_markup": { "inline_keyboard": [[{ "text": "Open c41", "web_app": { "url": public_url } }]] },
        })
    } else {
        json!({ "method": "sendMessage", "chat_id": chat, "text": "c41 edits photos like film. It is not open to everybody yet." })
    })
}

/// Tells Telegram where the bot lives: the webhook and the Open button beside the text field.
pub async fn register(api: &str, token: &str, public_url: &str, secret: &str) -> anyhow::Result<String> {
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build()?;
    for (method, body) in [
        ("setWebhook", json!({ "url": format!("{public_url}/bot/webhook"), "secret_token": secret, "allowed_updates": ["message", "callback_query"] })),
        ("setChatMenuButton", json!({ "menu_button": { "type": "web_app", "text": "Open", "web_app": { "url": public_url } } })),
        ("setMyCommands", json!({ "commands": [{ "command": "start", "description": "Open c41" }] })),
        ("setMyShortDescription", json!({ "short_description": "Edit photos like film" })),
    ] {
        // the address holds the key: an error must not carry it into the log
        let r: Value = http.post(format!("{api}/bot{token}/{method}")).json(&body).send().await.map_err(|e| e.without_url())?.json().await.map_err(|e| e.without_url())?;
        anyhow::ensure!(r["ok"] == true, "{method}: {}", r["description"]);
    }
    let me: Value = http.get(format!("{api}/bot{token}/getMe")).send().await.map_err(|e| e.without_url())?.json().await.map_err(|e| e.without_url())?;
    Ok(me["result"]["username"].as_str().unwrap_or("c41app").to_string())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub const TOKEN: &str = "1:test";

    pub fn sign(fields: &[(&str, &str)], token: &str) -> String {
        let mut f = fields.to_vec();
        f.sort();
        let check = f.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
        let secret = hmac(b"WebAppData", token.as_bytes()).finalize().into_bytes();
        let hash = hex::encode(hmac(&secret, check.as_bytes()).finalize().into_bytes());
        url::form_urlencoded::Serializer::new(String::new()).extend_pairs(f).append_pair("hash", &hash).finish()
    }
    const USER: &str = r#"{"id":7,"first_name":"Ann","last_name":"Lee"}"#;

    #[test]
    fn signed_data_names_the_user() {
        let d = sign(&[("auth_date", "1000"), ("user", USER), ("query_id", "q")], TOKEN);
        let u = launch_user(&d, TOKEN, 1100).unwrap();
        assert_eq!((u.id, u.name()), (7, "Ann Lee".into()));
    }

    #[test]
    fn foreign_old_future_and_changed_data_open_nothing() {
        let d = sign(&[("auth_date", "1000"), ("user", USER)], TOKEN);
        assert!(launch_user(&d, "2:other", 1100).is_none());
        assert!(launch_user(&d, TOKEN, 1000 + MAX_AGE + 1).is_none());
        assert!(launch_user(&d, TOKEN, 900).is_none());
        assert!(launch_user(&d.replace("%22id%22%3A7", "%22id%22%3A8"), TOKEN, 1100).is_none());
        assert!(launch_user(&format!("{d}&user=x"), TOKEN, 1100).is_none());
        assert!(launch_user("", TOKEN, 1100).is_none());
    }

    #[test]
    fn the_bot_answers_in_private_only() {
        let m = |t: &str| json!({ "message": { "chat": { "id": 5, "type": t }, "text": "/start" } });
        assert!(answer(&m("group"), true, "https://x").is_none());
        assert!(answer(&json!({ "edited_message": {} }), true, "https://x").is_none());
        assert_eq!(answer(&m("private"), true, "https://x").unwrap()["reply_markup"]["inline_keyboard"][0][0]["web_app"]["url"], "https://x");
        assert!(answer(&m("private"), false, "https://x").unwrap().get("reply_markup").is_none());
    }
}
