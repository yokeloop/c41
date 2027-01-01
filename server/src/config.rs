//! Everything that differs between two installations comes from the environment.
use anyhow::{Context, Result, bail};
use std::collections::HashSet;

#[derive(Clone, PartialEq, Debug)]
pub enum Signup {
    /// Only the people of the list get an account.
    Closed(HashSet<String>),
    Open,
}

impl Signup {
    /// May `provider:subject` have an account?
    pub fn takes(&self, who: &str) -> bool {
        match self {
            Signup::Open => true,
            Signup::Closed(list) => list.contains(who),
        }
    }
}

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    /// https://host, without a slash at the end
    pub public_url: String,
    pub bot_token: String,
    /// Telegram repeats it in every call of the webhook
    pub webhook_secret: String,
    pub signup: Signup,
    /// https://api.telegram.org, or a stand-in under test
    pub telegram_api: String,
    pub web_dir: String,
    /// originals and their copies
    pub data_dir: std::path::PathBuf,
    pub port: u16,
}

fn need(name: &str) -> Result<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty()).with_context(|| format!("{name} is not set"))
}

/// `SIGNUP=closed` with `SIGNUP_ALLOW=telegram:1,telegram:2`, or `SIGNUP=open`.
pub fn signup(mode: &str, allow: &str) -> Result<Signup> {
    Ok(match mode {
        "open" => Signup::Open,
        "closed" | "" => Signup::Closed(allow.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()),
        other => bail!("SIGNUP is closed or open, not {other}"),
    })
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let var = |n: &str| std::env::var(n).unwrap_or_default();
        let webhook_secret = need("WEBHOOK_SECRET")?;
        if webhook_secret.len() < 24 {
            bail!("WEBHOOK_SECRET is shorter than 24 characters");
        }
        Ok(Self {
            database_url: need("DATABASE_URL")?,
            public_url: need("PUBLIC_URL")?.trim_end_matches('/').to_string(),
            bot_token: need("BOT_TOKEN")?,
            webhook_secret,
            signup: signup(&var("SIGNUP"), &var("SIGNUP_ALLOW"))?,
            telegram_api: std::env::var("TELEGRAM_API").unwrap_or_else(|_| "https://api.telegram.org".into()),
            web_dir: std::env::var("WEB_DIR").unwrap_or_else(|_| "../web/dist".into()),
            data_dir: need("DATA_DIR")?.into(),
            port: std::env::var("PORT").ok().map(|p| p.parse()).transpose()?.unwrap_or(8080),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signup_is_closed_unless_opened() {
        assert_eq!(signup("", "").unwrap(), Signup::Closed(HashSet::new()));
        assert_eq!(signup("closed", "telegram:1, telegram:2").unwrap(), Signup::Closed(["telegram:1".into(), "telegram:2".into()].into()));
        assert_eq!(signup("open", "").unwrap(), Signup::Open);
        assert!(signup("yes", "").is_err());
    }
}
