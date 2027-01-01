use c41::{app, bot, config::Config, rolls, studio, telegram};
use sqlx::postgres::PgPoolOptions;
use std::{sync::Arc, time::Duration};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into())).init();
    // the machine has other work too
    rayon::ThreadPoolBuilder::new().num_threads(std::env::var("THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(6)).build_global()?;
    let cfg = Arc::new(Config::from_env()?);
    let db = PgPoolOptions::new().max_connections(10).acquire_timeout(Duration::from_secs(10)).connect(&cfg.database_url).await?;
    sqlx::migrate!().run(&db).await?;
    for d in ["photos", "parts"] {
        tokio::fs::create_dir_all(cfg.data_dir.join(d)).await?;
    }
    let site = app::App::new(db, cfg.clone());
    let (c, name) = (cfg.clone(), site.bot.clone());
    tokio::spawn(async move {
        // the app works without the bot, so a refusal of Telegram does not stop it
        for wait in [0, 15, 60, 300] {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            match telegram::register(&c.telegram_api, &c.bot_token, &c.public_url, &c.webhook_secret).await {
                Ok(n) => {
                    tracing::info!("the bot is registered: {n}");
                    let _ = name.set(n);
                    return;
                }
                Err(e) => tracing::warn!("the bot is not registered: {e}"),
            }
        }
    });
    tokio::spawn(studio::work(site.clone()));
    tokio::spawn(bot::work(site.clone()));
    let s = site.clone();
    tokio::spawn(async move {
        loop {
            if let Err(e) = rolls::sweep(&s).await {
                tracing::warn!("sweep: {e}");
            }
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
    let l = tokio::net::TcpListener::bind(("0.0.0.0", cfg.port)).await?;
    tracing::info!("listening on {}", cfg.port);
    axum::serve(l, app::router(site)).with_graceful_shutdown(async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("a signal handler");
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    }).await?;
    Ok(())
}
