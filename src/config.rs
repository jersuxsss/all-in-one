use anyhow::{Context, Result};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub base_url: String,
    pub token: String,
    pub app_id: Option<String>,
    pub client_secret: Option<String>,
    pub redirect_uri: Option<String>,
    pub shard: Option<String>,
    pub debug_events: bool,
    pub data_dir: PathBuf,
    pub support_server_id: String,
    pub support_channel_id: String,
    pub support_role_id: String,
    pub support_invite: Option<String>,
    pub github_url: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let base_url = std::env::var("MATADOR_URL")
            .unwrap_or_else(|_| "https://matador.chat".to_string())
            .trim_end_matches('/')
            .to_string();
        let token = std::env::var("MATADOR_TOKEN").context("MATADOR_TOKEN is not set")?;
        let app_id = std::env::var("MATADOR_CLIENT_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let client_secret = std::env::var("MATADOR_CLIENT_SECRET")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let redirect_uri = std::env::var("MATADOR_REDIRECT_URI")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let shard = std::env::var("MATADOR_SHARD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let debug_events = matches!(
            std::env::var("MATADOR_DEBUG_EVENTS").as_deref(),
            Ok("1") | Ok("true") | Ok("yes") | Ok("on")
        );
        let data_dir = std::env::var("MATADOR_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data"));
        let support_server_id = env_or("SUPPORT_SERVER_ID", "130667559715340288");
        let support_channel_id = env_or("SUPPORT_CHANNEL_ID", "130819141861900288");
        let support_role_id = env_or("SUPPORT_ROLE_ID", "130819197302210560");
        let support_invite = std::env::var("SUPPORT_SERVER_INVITE")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let github_url = env_or("GITHUB_URL", "https://github.com/jersuxsss/all-in-one");
        Ok(Self {
            base_url,
            token,
            app_id,
            client_secret,
            redirect_uri,
            shard,
            debug_events,
            data_dir,
            support_server_id,
            support_channel_id,
            support_role_id,
            support_invite,
            github_url,
        })
    }

    pub fn ws_url(&self) -> String {
        let base = if let Some(rest) = self.base_url.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = self.base_url.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            self.base_url.clone()
        };
        let mut url = format!("{base}/api/v1/gateway");
        if let Some(shard) = &self.shard {
            url.push_str(&format!("?shard={shard}"));
        }
        url
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}
