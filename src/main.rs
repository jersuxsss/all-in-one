mod api;
mod bot;
mod commands;
mod config;
mod ctx;
mod db;
mod gateway;
mod image;
mod model;
mod siteconfig;
mod store;
mod systems;
mod ui;
mod util;
mod web;

use anyhow::{Context, Result};
use api::Api;
use bot::Bot;
use config::Config;
use db::Db;
use std::sync::Arc;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().any(|arg| arg == "--make-logo") {
        let path = std::path::Path::new("assets/logo.png");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, image::render_logo_png())?;
        println!("wrote {}", path.display());
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--make-samples") {
        let dir = std::path::Path::new(".scratch/samples");
        std::fs::create_dir_all(dir)?;
        let profile = image::ProfileCardData {
            name: "jersuxs".to_string(),
            username: "jersuxs".to_string(),
            bio: "Programador con mucha experiencia. Experto en páginas webs, bots, programas y texturas de ER:LC.".to_string(),
            roles: vec!["All In One".to_string(), "ALTR".to_string()],
            joined: "Dec 27, 2026".to_string(),
            presence: "online".to_string(),
            badges: vec!["Early supporter".to_string(), "ALTR".to_string(), "Frame: bull-frame".to_string()],
            trivia_best: 8,
            trivia_streak: 5,
            rps_wins: 12,
            rps_losses: 4,
            rps_ties: 2,
            notes: 3,
            todos_open: 2,
            is_bot: false,
        };
        std::fs::write(
            dir.join("profile.png"),
            image::render_profile_card(&profile),
        )?;
        std::fs::write(
            dir.join("qr.png"),
            image::render_qr("https://matador.chat", "Matador"),
        )?;
        std::fs::write(
            dir.join("quote.png"),
            image::render_quote(
                "The best way to predict the future is to invent it.",
                "Alan Kay",
            ),
        )?;
        let entries = vec![
            image::LeaderboardEntry {
                rank: 1,
                name: "jersuxs".into(),
                value: "8".into(),
                detail: "Best streak 5 · 3 games · 80% accuracy".into(),
                fraction: 1.0,
            },
            image::LeaderboardEntry {
                rank: 2,
                name: "ana".into(),
                value: "6".into(),
                detail: "Best streak 3 · 2 games · 70% accuracy".into(),
                fraction: 0.75,
            },
            image::LeaderboardEntry {
                rank: 3,
                name: "marc".into(),
                value: "4".into(),
                detail: "Best streak 2 · 1 game · 60% accuracy".into(),
                fraction: 0.5,
            },
        ];
        std::fs::write(
            dir.join("leaderboard.png"),
            image::render_leaderboard("Trivia", "Top players by best score", &entries),
        )?;
        std::fs::write(
            dir.join("ship.png"),
            image::render_ship("Iker", "Matador", 87, "Soulmates"),
        )?;
        std::fs::write(
            dir.join("color.png"),
            image::render_color(
                "#fc2673",
                "rgb(252, 38, 115)",
                "hsl(338, 97%, 57%)",
                0.21,
                4.2,
                5.0,
            ),
        )?;
        std::fs::write(
            dir.join("wanted.png"),
            image::render_wanted("Iker", "jersuxs", "$1,000,000"),
        )?;
        std::fs::write(
            dir.join("achievement.png"),
            image::render_achievement(
                "Chatterbox",
                "Sent 100 messages without spamming the channel",
                100,
            ),
        )?;
        println!("wrote samples to {}", dir.display());
        return Ok(());
    }
    let web_only = std::env::args().any(|arg| arg == "--web-only");
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,all_in_one=debug")),
        )
        .with_target(false)
        .compact()
        .init();

    let config = Config::from_env()?;
    let api = Api::new(&config.base_url, &config.token)?;
    let info = if web_only {
        let app_id = config
            .app_id
            .clone()
            .unwrap_or_else(|| "130667383365828608".to_string());
        model::BotInfo {
            id: app_id.clone(),
            bot: model::User {
                id: app_id,
                username: "allinone".to_string(),
                name: "All In One".to_string(),
                ..Default::default()
            },
            ..Default::default()
        }
    } else {
        api.get_bot()
            .await
            .context("could not reach Matador with MATADOR_TOKEN")?
    };
    let app_id = config.app_id.clone().unwrap_or_else(|| info.id.clone());
    if web_only {
        info!("web-only preview mode · app {app_id} (gateway and command sync disabled)");
    } else {
        info!(
            "authenticated as {} (@{}) · app {}",
            info.bot.display_name(),
            info.bot.handle(),
            app_id
        );
    }

    let db_path = config.data_dir.join("allinone.db");
    let db = Db::open(&db_path)
        .await
        .with_context(|| format!("opening SQLite database {}", db_path.display()))?;
    info!("SQLite database ready at {}", db_path.display());

    let bot = Arc::new(Bot::new(config, api, db, app_id, info, web_only).await);
    bot.migrate_legacy_store().await;

    if !web_only {
        let site = bot.site_config().await;
        let registrations = commands::registrations_with(&site);
        match bot.api.register_commands(&bot.app_id, &registrations).await {
            Ok(list) => {
                let names: Vec<String> = list.iter().map(|c| format!("/{}", c.name)).collect();
                info!("registered {} command(s): {}", list.len(), names.join(", "));
            }
            Err(err) => warn!("could not register commands: {err:#}"),
        }
        tokio::spawn(commands::remind::run(bot.clone()));
    }
    tokio::spawn(web::serve(bot.clone()));

    if web_only {
        info!("web-only preview running; press Ctrl+C to stop");
        let _ = tokio::signal::ctrl_c().await;
        return Ok(());
    }

    tokio::select! {
        _ = gateway::run(bot.clone()) => {}
        _ = tokio::signal::ctrl_c() => {
            info!("shutting down");
        }
    }
    Ok(())
}
