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

const HELP: &str = "1. Load a roll: choose JPEG or DNG photos in the app, or send them here as files, up to 20 MB each. A JPEG and a DNG of one shot become one photo.\n2. Edit: light, colour, crop, 103 films. Leave out what you do not need. Give a look you like to the whole roll.\n3. Develop: the finished photos are made in full size, and you may close the app.\n4. Take them: one by one, as a ZIP, or into this chat.\n\nEdit on and develop again at any time: only what has changed is made anew, and the earlier version stays.\n\nc41 is also an app for your phone: /app";
/// How to put the site on the phone. `%` is its address.
const APP: &str = "c41 is also a site you can install as an app. Your rolls are the same there and here.\n\nAndroid:\n1. Open % in Chrome. If it opens inside Telegram, choose Open in Chrome in the menu of that window.\n2. Press Continue with Telegram: the page shows a number, press the same one in this chat.\n3. Press Install above your rolls, or Install app in Chrome's menu.\n\niPhone: open % in Safari, press Share, then Add to Home Screen.\n\nWhat the app adds:\n• on Android, Share in your gallery sends photos straight into a roll\n• finished photos go to any other app, up to 10 at a time\n• it opens at once, and rolls you have opened can be edited without a connection\n• loading that broke off goes on when you open it again";
/// The profile: 120 characters, and what an empty chat shows, 512.
const ABOUT: &str = "Edit photos like film: load a roll, pick a film, develop, take full-size JPEGs. Free and open source.";
const DESCRIPTION: &str = "c41 is a small film lab for the photos of your phone or a small camera.\n\nLoad a roll. Edit it with light, colour, crop, grain and 103 films. Press Develop and take the finished photos in full size: to your phone, as a ZIP or right into this chat.\n\nThe originals are never changed, and every version stays.\n\nFree and open source: github.com/yokeloop/c41";

/// What the bot answers to an update: the method's body for `sendMessage`, sent as the reply to the webhook itself.
pub fn answer(update: &Value, allowed: bool, public_url: &str) -> Option<Value> {
    let m = update.get("message")?;
    if m["chat"]["type"] != "private" {
        return None;
    }
    let chat = m["chat"]["id"].as_i64()?;
    let say = |text: &str, button: &str, path: &str| json!({
        "method": "sendMessage", "chat_id": chat, "text": text,
        "reply_markup": { "inline_keyboard": [[{ "text": button, "web_app": { "url": format!("{public_url}{path}") } }]] },
    });
    let word = m["text"].as_str().and_then(|t| t.split_whitespace().next()).unwrap_or_default();
    // what becomes of the photos is told to anybody
    if word == "/privacy" {
        return Some(json!({ "method": "sendMessage", "chat_id": chat, "text": format!("What c41 keeps and how to delete it: {public_url}/privacy") }));
    }
    if word == "/app" && allowed {
        return Some(json!({
            "method": "sendMessage", "chat_id": chat, "text": APP.replace('%', public_url), "link_preview_options": { "is_disabled": true },
            "reply_markup": { "inline_keyboard": [[{ "text": "Open the site", "url": public_url }]] },
        }));
    }
    Some(if allowed {
        match word {
            "/new" => say("Choose the photos for a new roll in the app, or just send them here as files.", "New roll", "/new"),
            "/help" => say(HELP, "Open c41", ""),
            _ => say("Your rolls are in the app. Photos sent here as files go into a new roll.", "Open c41", ""),
        }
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
        ("setMyCommands", json!({ "commands": [{ "command": "start", "description": "Open c41" }, { "command": "new", "description": "Start a new roll" }, { "command": "app", "description": "Put c41 on your phone as an app" }, { "command": "help", "description": "How it works" }, { "command": "privacy", "description": "What is kept and how to delete it" }] })),
    ] {
        // the address holds the key: an error must not carry it into the log
        let r: Value = http.post(format!("{api}/bot{token}/{method}")).json(&body).send().await.map_err(|e| e.without_url())?.json().await.map_err(|e| e.without_url())?;
        anyhow::ensure!(r["ok"] == true, "{method}: {}", r["description"]);
    }
    // Telegram lets a bot change these a few times a day only: they are sent when they differ
    for (what, key, text) in [("MyName", "name", "c41"), ("MyShortDescription", "short_description", ABOUT), ("MyDescription", "description", DESCRIPTION)] {
        let now: Value = http.get(format!("{api}/bot{token}/get{what}")).send().await.map_err(|e| e.without_url())?.json().await.map_err(|e| e.without_url())?;
        if now["result"][key] != text {
            let r: Value = http.post(format!("{api}/bot{token}/set{what}")).json(&json!({ key: text })).send().await.map_err(|e| e.without_url())?.json().await.map_err(|e| e.without_url())?;
            if r["ok"] != true { tracing::warn!("set{what}: {}", r["description"]); }
        }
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
    fn the_profile_fits() {
        assert!(ABOUT.chars().count() <= 120 && DESCRIPTION.chars().count() <= 512, "{} {}", ABOUT.chars().count(), DESCRIPTION.chars().count());
    }

    #[test]
    fn a_command_opens_its_screen() {
        let m = |t: &str, a| answer(&json!({ "message": { "chat": { "id": 5, "type": "private" }, "text": t } }), a, "https://x").unwrap();
        assert_eq!(m("/new", true)["reply_markup"]["inline_keyboard"][0][0]["web_app"]["url"], "https://x/new");
        // the site opens in a browser, not in Telegram's own window: only there it can be installed
        let app = m("/app", true);
        assert_eq!(app["reply_markup"]["inline_keyboard"][0][0]["url"], "https://x");
        assert!(app["text"].as_str().unwrap().contains("Open https://x in Chrome") && !app["text"].as_str().unwrap().contains('%'));
        assert!(m("/app", false).get("reply_markup").is_none());
        assert!(m("/privacy", false)["text"].as_str().unwrap().contains("https://x/privacy"));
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
