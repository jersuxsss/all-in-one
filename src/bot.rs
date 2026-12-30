use crate::api::Api;
use crate::commands;
use crate::config::Config;
use crate::ctx::Ctx;
use crate::db::Db;
use crate::model::{BotInfo, Channel, Interaction, Member, Server, User};
use crate::siteconfig::{ServerConfig, SiteConfig};
use crate::store::Store;
use crate::ui::{MessagePayload, error_card};
use anyhow::Result;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Default)]
pub struct GatewayInfo {
    pub connected: bool,
    pub ready_at: Option<Instant>,
    pub last_event_at: Option<Instant>,
    pub last_frame_at: Option<Instant>,
    pub reconnects: u64,
}

#[derive(Debug, Deserialize, Default)]
struct ReadyPayload {
    #[serde(default)]
    me: User,
    #[serde(default)]
    servers: Vec<Server>,
}

pub struct Bot {
    pub config: Config,
    pub api: Api,
    pub http: reqwest::Client,
    pub db: Db,
    pub app_id: String,
    pub started_at: Instant,
    pub me: RwLock<Option<User>>,
    pub servers: RwLock<HashMap<String, Server>>,
    pub gateway: RwLock<GatewayInfo>,
    pub web_only: bool,
    pub verification: RwLock<HashMap<String, crate::systems::VerificationChallenge>>,
    site: RwLock<SiteConfig>,
    support_invite_cache: RwLock<Option<(String, i64)>>,
}

impl Bot {
    pub async fn new(
        config: Config,
        api: Api,
        db: Db,
        app_id: String,
        info: BotInfo,
        web_only: bool,
    ) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("AllInOneBot/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let me = if info.bot.id.is_empty() {
            None
        } else {
            Some(info.bot)
        };
        let env_defaults = || {
            let mut site = SiteConfig::default();
            site.bot.support_server_id = config.support_server_id.clone();
            site.bot.support_channel_id = config.support_channel_id.clone();
            site.bot.support_role_id = config.support_role_id.clone();
            if let Some(invite) = &config.support_invite {
                site.bot.support_invite = invite.clone();
            }
            site.bot.github_url = config.github_url.clone();
            site
        };
        let site = match db.get_setting("site_config").await {
            Ok(Some(raw)) => {
                let candidate = match SiteConfig::from_stored(&raw) {
                    Some(stored) => Some(stored),
                    None => {
                        tracing::warn!(
                            "could not parse or migrate stored site_config; using defaults"
                        );
                        None
                    }
                };
                match candidate {
                    Some(mut stored) => match stored.validate() {
                        Ok(()) => {
                            if let Ok(serialized) = serde_json::to_string(&stored)
                                && serialized != raw
                                && let Err(err) = db.set_setting("site_config", &serialized).await
                            {
                                tracing::warn!("could not persist migrated site_config: {err:#}");
                            }
                            stored
                        }
                        Err(err) => {
                            tracing::warn!("stored site_config is invalid ({err}); using defaults");
                            env_defaults()
                        }
                    },
                    None => env_defaults(),
                }
            }
            Ok(None) => env_defaults(),
            Err(err) => {
                tracing::warn!("could not read site_config ({err:#}); using defaults");
                env_defaults()
            }
        };
        Self {
            config,
            api,
            http,
            db,
            app_id,
            started_at: Instant::now(),
            me: RwLock::new(me),
            servers: RwLock::new(HashMap::new()),
            gateway: RwLock::new(GatewayInfo::default()),
            web_only,
            verification: RwLock::new(HashMap::new()),
            site: RwLock::new(site),
            support_invite_cache: RwLock::new(None),
        }
    }

    pub async fn site_config(&self) -> SiteConfig {
        self.site.read().await.clone()
    }

    pub async fn server_config(&self, server_id: &str) -> ServerConfig {
        let key = format!("server_config:{}", server_id.trim());
        match self.db.get_setting(&key).await {
            Ok(Some(raw)) => serde_json::from_str::<ServerConfig>(&raw).unwrap_or_default(),
            _ => ServerConfig::default(),
        }
    }

    pub async fn set_server_config(&self, server_id: &str, config: &ServerConfig) -> Result<()> {
        let key = format!("server_config:{}", server_id.trim());
        let raw = serde_json::to_string(config)?;
        self.db.set_setting(&key, &raw).await
    }

    pub async fn replace_site_config(&self, config: SiteConfig) -> Result<()> {
        let raw = serde_json::to_string(&config)?;
        self.db.set_setting("site_config", &raw).await?;
        *self.site.write().await = config;
        *self.support_invite_cache.write().await = None;
        Ok(())
    }

    pub async fn github_url(&self) -> String {
        let site = self.site.read().await;
        if !site.bot.github_url.trim().is_empty() {
            site.bot.github_url.clone()
        } else {
            self.config.github_url.clone()
        }
    }

    pub async fn public_url(&self) -> String {
        self.site.read().await.bot.public_url.clone()
    }

    pub fn invite_url(&self) -> String {
        format!(
            "{}/authorize?client_id={}&scope=bot+commands&permissions=3665020",
            self.config.base_url, self.app_id
        )
    }

    pub async fn support_url(&self) -> String {
        let site = self.site.read().await.clone();
        if !site.bot.support_invite.trim().is_empty() {
            return site.bot.support_invite.clone();
        }
        if let Some(url) = &self.config.support_invite {
            return url.clone();
        }
        if self.web_only {
            return format!("{}/servers/invites/q3qVMxRzyG", self.config.base_url);
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        if let Some((url, expires)) = self.support_invite_cache.read().await.clone()
            && (expires == 0 || expires > now + 86_400)
        {
            return url;
        }
        let server_id = if !site.bot.support_server_id.trim().is_empty() {
            site.bot.support_server_id.clone()
        } else {
            self.config.support_server_id.clone()
        };
        let mut chosen: Option<(String, i64)> = None;
        if let Ok(value) = self.api.list_server_invites(&server_id).await
            && let Some(items) = value.as_array()
        {
            for item in items {
                let code = item.get("code").and_then(|v| v.as_str()).unwrap_or("");
                let expires = item.get("expires").and_then(|v| v.as_i64()).unwrap_or(0);
                if !code.is_empty() && (expires == 0 || expires > now + 86_400) {
                    chosen = Some((
                        format!("{}/servers/invites/{code}", self.config.base_url),
                        expires,
                    ));
                    break;
                }
            }
        }
        if chosen.is_none() {
            match self.api.create_server_invite(&server_id).await {
                Ok(value) => {
                    let code = value.get("code").and_then(|v| v.as_str()).unwrap_or("");
                    let expires = value
                        .get("expires")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(now + 7 * 86_400);
                    if !code.is_empty() {
                        chosen = Some((
                            format!("{}/servers/invites/{code}", self.config.base_url),
                            expires,
                        ));
                    }
                }
                Err(err) => tracing::warn!("could not create support invite: {err:#}"),
            }
        }
        if let Some((url, expires)) = chosen {
            *self.support_invite_cache.write().await = Some((url.clone(), expires));
            return url;
        }
        format!("{}/servers/invites/q3qVMxRzyG", self.config.base_url)
    }

    pub async fn migrate_legacy_store(&self) {
        let legacy = self.config.data_dir.join("store.json");
        if !legacy.exists() {
            return;
        }
        match self.db.is_empty().await {
            Ok(true) => match tokio::fs::read_to_string(&legacy).await {
                Ok(text) => match serde_json::from_str::<Store>(&text) {
                    Ok(store) => match self.db.import_legacy(&store).await {
                        Ok(()) => {
                            tracing::info!("migrated legacy store.json into SQLite");
                            let backup = legacy.with_extension("json.migrated");
                            let _ = tokio::fs::rename(&legacy, &backup).await;
                        }
                        Err(err) => tracing::warn!("legacy store import failed: {err:#}"),
                    },
                    Err(err) => tracing::warn!("could not parse legacy store.json: {err}"),
                },
                Err(err) => tracing::warn!("could not read legacy store.json: {err}"),
            },
            Ok(false) => {
                tracing::info!("SQLite database already has data; leaving store.json untouched");
            }
            Err(err) => tracing::warn!("could not inspect database: {err:#}"),
        }
    }

    pub async fn me(&self) -> Option<User> {
        self.me.read().await.clone()
    }

    pub async fn on_ready(&self, d: &Value) -> Result<()> {
        let payload: ReadyPayload = serde_json::from_value(d.clone())?;
        if !payload.me.id.is_empty() {
            *self.me.write().await = Some(payload.me.clone());
        }
        let mut map = HashMap::new();
        for server in payload.servers {
            map.insert(server.id.clone(), server);
        }
        let server_count = map.len();
        *self.servers.write().await = map;
        let mut gw = self.gateway.write().await;
        gw.connected = true;
        gw.ready_at = Some(Instant::now());
        gw.last_event_at = Some(Instant::now());
        gw.last_frame_at = Some(Instant::now());
        tracing::info!(
            "READY as {} (@{}) — {} server(s) visible",
            payload.me.display_name(),
            payload.me.handle(),
            server_count
        );
        Ok(())
    }

    pub async fn handle_event(self: &Arc<Self>, t: &str, d: Value) -> Result<()> {
        match t {
            "INTERACTION" => self.handle_interaction(d).await,
            "MESSAGE_CREATE" => Ok(()),
            "SERVER_CREATE" | "SERVER_UPDATE" => {
                if let Ok(server) = serde_json::from_value::<Server>(d)
                    && !server.id.is_empty()
                {
                    self.servers.write().await.insert(server.id.clone(), server);
                }
                Ok(())
            }
            "SERVER_DELETE" => {
                if let Some(id) = d
                    .get("id")
                    .or_else(|| d.get("server_id"))
                    .and_then(|v| v.as_str())
                {
                    self.servers.write().await.remove(id);
                }
                Ok(())
            }
            "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
                if let Ok(channel) = serde_json::from_value::<Channel>(d)
                    && !channel.server_id.is_empty()
                    && !channel.id.is_empty()
                {
                    let mut servers = self.servers.write().await;
                    if let Some(server) = servers.get_mut(&channel.server_id) {
                        if let Some(existing) =
                            server.channels.iter_mut().find(|c| c.id == channel.id)
                        {
                            *existing = channel;
                        } else {
                            server.channels.push(channel);
                        }
                    }
                }
                Ok(())
            }
            "CHANNEL_DELETE" => {
                if let Some(id) = d
                    .get("id")
                    .or_else(|| d.get("channel_id"))
                    .and_then(|v| v.as_str())
                {
                    let mut servers = self.servers.write().await;
                    for server in servers.values_mut() {
                        server.channels.retain(|c| c.id != id);
                    }
                }
                Ok(())
            }
            "MEMBER_JOIN" | "MEMBER_UPDATE" => {
                let server_id = d
                    .get("server_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let member_value = d.get("member").cloned().unwrap_or_else(|| d.clone());
                if let Ok(member) = serde_json::from_value::<Member>(member_value)
                    && let Some(server_id) = server_id
                {
                    let joined_member = (t == "MEMBER_JOIN").then(|| member.clone());
                    {
                        let mut servers = self.servers.write().await;
                        if let Some(server) = servers.get_mut(&server_id) {
                            if let Some(existing) = server
                                .members
                                .iter_mut()
                                .find(|m| m.user.id == member.user.id)
                            {
                                *existing = member;
                            } else {
                                server.members.push(member);
                            }
                        }
                    }
                    if let Some(member) = joined_member {
                        crate::systems::on_member_join(self, &server_id, &member).await;
                    }
                }
                Ok(())
            }
            "MEMBER_LEAVE" => {
                let server_id = d
                    .get("server_id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let user_id = d
                    .get("user_id")
                    .or_else(|| d.get("user").and_then(|u| u.get("id")))
                    .or_else(|| {
                        d.get("member")
                            .and_then(|m| m.get("user"))
                            .and_then(|u| u.get("id"))
                    })
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if let (Some(server_id), Some(user_id)) = (server_id, user_id) {
                    let mut servers = self.servers.write().await;
                    if let Some(server) = servers.get_mut(&server_id) {
                        server.members.retain(|m| m.user.id != user_id);
                    }
                }
                Ok(())
            }
            "PRESENCE_UPDATE" => {
                let user_id = d
                    .get("user_id")
                    .or_else(|| d.get("user").and_then(|u| u.get("id")))
                    .or_else(|| d.get("id"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let presence = d
                    .get("presence")
                    .or_else(|| d.get("status"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if let (Some(user_id), Some(presence)) = (user_id, presence) {
                    let mut servers = self.servers.write().await;
                    for server in servers.values_mut() {
                        for member in server.members.iter_mut() {
                            if member.user.id == user_id {
                                member.presence = presence.clone();
                            }
                        }
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub async fn handle_interaction(self: &Arc<Self>, d: Value) -> Result<()> {
        if self.config.debug_events {
            self.debug_event("INTERACTION", &d).await;
        }
        let interaction = Interaction::from_value(&d);
        if interaction.id.is_empty() || interaction.token.is_empty() {
            tracing::warn!("interaction without id/token: {d}");
            return Ok(());
        }
        let user = interaction
            .user
            .clone()
            .or_else(|| interaction.member.as_ref().map(|m| m.user.clone()))
            .or_else(|| interaction.message.as_ref().map(|m| m.author.clone()))
            .unwrap_or_default();
        let server = if let Some(server_id) = &interaction.server_id {
            self.servers.read().await.get(server_id).cloned()
        } else if let Some(channel_id) = &interaction.channel_id {
            self.find_server_by_channel(channel_id).await
        } else {
            None
        };
        let channel = match (&server, &interaction.channel_id) {
            (Some(server), Some(channel_id)) => server.channel(channel_id).cloned(),
            _ => None,
        };
        let ctx = Ctx {
            bot: self.clone(),
            args: interaction.args(),
            values: interaction.values_vec(),
            user,
            server,
            channel,
            interaction,
        };
        let _ = self.db.bump_stat("interactions", 1).await;
        let kind = ctx.interaction.kind.to_lowercase();
        let name = ctx.interaction.name.trim_start_matches('/').to_lowercase();
        let is_component = match kind.as_str() {
            "button" | "menu" => true,
            "chat" | "command" | "slash" | "message" | "person" => false,
            "" => name.contains(':') && commands::find(&name).is_none(),
            _ => false,
        };
        let site = self.site_config().await;
        let server_config = match ctx.server.as_ref() {
            Some(server) => self.server_config(&server.id).await,
            None => ServerConfig::default(),
        };
        if site.bot.maintenance_mode {
            let allowed = site.bot.maintenance_allow_support
                && (name == "support" || name.starts_with("ticket:"));
            if !allowed {
                let card = error_card("🛠️ Maintenance", &site.bot.maintenance_message);
                let result = ctx
                    .reply_private(MessagePayload::new().card(card))
                    .await
                    .map(|_| ());
                if let Err(err) = result {
                    tracing::error!("interaction {kind}/{name} maintenance reply failed: {err:#}");
                }
                return Ok(());
            }
        }
        let result = if kind == "form" {
            commands::dispatch_form(ctx).await
        } else if is_component {
            commands::dispatch_component(ctx).await
        } else if kind == "suggest" {
            Ok(())
        } else if let Some(spec) = commands::find(&name) {
            if server_config.merged_disabled(&site, spec.name) {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Command disabled",
                    "This command is temporarily disabled. Run /help to see what is available.",
                )))
                .await
                .map(|_| ())
            } else {
                let _ = self.db.bump_stat("commands_run", 1).await;
                let _ = self
                    .db
                    .bump_command(spec.name, chrono::Utc::now().timestamp())
                    .await;
                (spec.handler)(ctx).await
            }
        } else if name.contains(':') {
            commands::dispatch_component(ctx).await
        } else {
            tracing::warn!("unknown command interaction: kind={kind:?} name={name:?}");
            ctx.reply_private(MessagePayload::new().card(error_card(
                "Unknown command",
                "I don't know that command. Run /help to see everything All In One can do.",
            )))
            .await
            .map(|_| ())
        };
        if let Err(err) = result {
            tracing::error!("interaction {kind}/{name} failed: {err:#}");
        }
        Ok(())
    }

    pub async fn find_server_by_channel(&self, channel_id: &str) -> Option<Server> {
        let servers = self.servers.read().await;
        servers
            .values()
            .find(|s| s.channels.iter().any(|c| c.id == channel_id))
            .cloned()
    }

    pub async fn find_user(&self, user_id: &str) -> Option<User> {
        if let Some(me) = self.me().await
            && me.id == user_id
        {
            return Some(me);
        }
        let servers = self.servers.read().await;
        for server in servers.values() {
            if let Some(member) = server.member(user_id) {
                return Some(member.user.clone());
            }
        }
        None
    }

    pub async fn debug_event(&self, kind: &str, value: &Value) {
        let dir = &self.config.data_dir;
        if tokio::fs::create_dir_all(dir).await.is_err() {
            return;
        }
        let line = serde_json::json!({
            "at": chrono::Utc::now().to_rfc3339(),
            "kind": kind,
            "payload": value,
        });
        let path = dir.join("events.jsonl");
        if let Ok(mut file) = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .await
        {
            use tokio::io::AsyncWriteExt;
            let _ = file.write_all(format!("{line}\n").as_bytes()).await;
        }
    }

    pub async fn log_feedback(&self, user_id: &str, message: &str) {
        let dir = &self.config.data_dir;
        if tokio::fs::create_dir_all(dir).await.is_err() {
            return;
        }
        let line = serde_json::json!({
            "at": chrono::Utc::now().to_rfc3339(),
            "user_id": user_id,
            "message": message,
        });
        let path = dir.join("feedback.jsonl");
        if let Ok(mut file) = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .await
        {
            use tokio::io::AsyncWriteExt;
            let _ = file.write_all(format!("{line}\n").as_bytes()).await;
        }
    }
}
