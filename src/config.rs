use anyhow::{Context, Result};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    pub base_url: String,
    pub token: String,
    pub app_id: Option<String>,
    pub shard: Option<String>,
    pub debug_events: bool,
    pub data_dir: PathBuf,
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
        Ok(Self {
            base_url,
            token,
            app_id,
            shard,
            debug_events,
            data_dir,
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
