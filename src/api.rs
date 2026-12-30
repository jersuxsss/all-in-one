use crate::model::{BotInfo, Channel, Message, RegisteredCommand};
use crate::ui::MessagePayload;
use anyhow::{Context, Result, anyhow};
use reqwest::Method;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ApiErrorBody {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub message: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize, Default)]
pub struct UploadedFile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[derive(Clone)]
pub struct Api {
    client: reqwest::Client,
    base_url: String,
    token: String,
}

#[allow(dead_code)]
impl Api {
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("AllInOneBot/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(20))
            .build()
            .context("failed to build HTTP client")?;
        Ok(Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_string(),
            token: token.into(),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    async fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
        let url = format!("{}{}", self.base_url, path);
        let mut attempt: u32 = 0;
        loop {
            attempt += 1;
            let mut req = self
                .client
                .request(method.clone(), &url)
                .header("Authorization", format!("Bot {}", self.token))
                .header("Accept", "application/json");
            if let Some(body) = body {
                req = req.json(body);
            }
            let resp = match req.send().await {
                Ok(resp) => resp,
                Err(err) => {
                    if attempt <= 3 {
                        tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
                        continue;
                    }
                    return Err(anyhow!("request to {url} failed: {err}"));
                }
            };
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if status.is_success() {
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                return serde_json::from_str(&text)
                    .with_context(|| format!("invalid JSON from {method} {path}: {text}"));
            }
            let err: ApiErrorBody = serde_json::from_str(&text).unwrap_or(ApiErrorBody {
                code: "unknown".to_string(),
                message: text.clone(),
            });
            if status.as_u16() == 429 && attempt <= 4 {
                let wait = if err.code == "slow_down" {
                    Duration::from_secs(1)
                } else {
                    Duration::from_millis(500 * attempt as u64)
                };
                tokio::time::sleep(wait).await;
                continue;
            }
            if status.is_server_error() && attempt <= 3 {
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
                continue;
            }
            return Err(anyhow!(
                "Matador API error {} on {method} {path} [{}]: {}",
                status.as_u16(),
                err.code,
                err.message
            ));
        }
    }

    pub async fn get_bot(&self) -> Result<BotInfo> {
        let value = self.request(Method::GET, "/api/v1/bot", None).await?;
        serde_json::from_value(value).context("failed to parse /api/v1/bot response")
    }

    pub async fn register_commands(
        &self,
        app_id: &str,
        commands: &[Value],
    ) -> Result<Vec<RegisteredCommand>> {
        let body = Value::Array(commands.to_vec());
        let value = self
            .request(
                Method::PUT,
                &format!("/api/v1/apps/{app_id}/commands"),
                Some(&body),
            )
            .await?;
        serde_json::from_value(value).context("failed to parse registered commands")
    }

    pub async fn upload_file(
        &self,
        channel_id: &str,
        name: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<UploadedFile> {
        let url = format!("{}/api/v1/channels/{}/files", self.base_url, channel_id);
        let mut attempt: u32 = 0;
        loop {
            attempt += 1;
            let resp = self
                .client
                .post(&url)
                .query(&[("name", name)])
                .header("Authorization", format!("Bot {}", self.token))
                .header("Content-Type", content_type)
                .body(bytes.clone())
                .send()
                .await;
            let resp = match resp {
                Ok(resp) => resp,
                Err(err) => {
                    if attempt <= 3 {
                        tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
                        continue;
                    }
                    return Err(anyhow!("upload to {url} failed: {err}"));
                }
            };
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if status.is_success() {
                return serde_json::from_str::<UploadedFile>(&text)
                    .with_context(|| format!("invalid upload response: {text}"));
            }
            let err: ApiErrorBody = serde_json::from_str(&text).unwrap_or(ApiErrorBody {
                code: "unknown".to_string(),
                message: text.clone(),
            });
            if status.as_u16() == 429 && attempt <= 4 {
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
            if status.is_server_error() && attempt <= 3 {
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
                continue;
            }
            return Err(anyhow!(
                "upload error {} [{}]: {}",
                status.as_u16(),
                err.code,
                err.message
            ));
        }
    }

    pub async fn send_message(
        &self,
        channel_id: &str,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let body = serde_json::to_value(payload)?;
        let value = self
            .request(
                Method::POST,
                &format!("/api/v1/channels/{channel_id}/messages"),
                Some(&body),
            )
            .await?;
        serde_json::from_value(value).context("failed to parse sent message")
    }

    pub async fn edit_message(
        &self,
        channel_id: &str,
        message_id: &str,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let body = serde_json::to_value(payload)?;
        let value = self
            .request(
                Method::PATCH,
                &format!("/api/v1/channels/{channel_id}/messages/{message_id}"),
                Some(&body),
            )
            .await?;
        serde_json::from_value(value).context("failed to parse edited message")
    }

    pub async fn delete_message(&self, channel_id: &str, message_id: &str) -> Result<()> {
        self.request(
            Method::DELETE,
            &format!("/api/v1/channels/{channel_id}/messages/{message_id}"),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn create_thread_from_message(
        &self,
        channel_id: &str,
        message_id: &str,
        name: &str,
    ) -> Result<Channel> {
        let body = serde_json::json!({ "name": name });
        let value = self
            .request(
                Method::POST,
                &format!("/api/v1/channels/{channel_id}/messages/{message_id}/thread"),
                Some(&body),
            )
            .await?;
        serde_json::from_value(value).context("failed to parse thread")
    }

    pub async fn list_threads(&self, channel_id: &str) -> Result<Vec<Channel>> {
        let value = self
            .request(
                Method::GET,
                &format!("/api/v1/channels/{channel_id}/threads"),
                None,
            )
            .await?;
        let mut threads = Vec::new();
        if let Some(items) = value.as_array() {
            for item in items {
                let channel_value = item.get("channel").cloned().unwrap_or_else(|| item.clone());
                if let Ok(channel) = serde_json::from_value::<Channel>(channel_value) {
                    threads.push(channel);
                }
            }
        }
        Ok(threads)
    }

    pub async fn delete_thread(&self, thread_id: &str) -> Result<()> {
        self.request(
            Method::DELETE,
            &format!("/api/v1/threads/{thread_id}"),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn add_member_role(
        &self,
        server_id: &str,
        user_id: &str,
        role_id: &str,
    ) -> Result<()> {
        self.request(
            Method::PUT,
            &format!("/api/v1/servers/{server_id}/members/{user_id}/roles/{role_id}"),
            None,
        )
        .await?;
        Ok(())
    }

    pub async fn set_channel_overwrite(
        &self,
        channel_id: &str,
        target: &str,
        member: bool,
        allow: &str,
        deny: &str,
    ) -> Result<()> {
        let body = serde_json::json!({
            "target": target,
            "member": member,
            "allow": allow,
            "deny": deny,
        });
        self.request(
            Method::PUT,
            &format!("/api/v1/channels/{channel_id}/overwrites/{target}"),
            Some(&body),
        )
        .await?;
        Ok(())
    }

    pub async fn list_server_invites(&self, server_id: &str) -> Result<Value> {
        self.request(
            Method::GET,
            &format!("/api/v1/servers/{server_id}/invites"),
            None,
        )
        .await
    }

    pub async fn create_server_invite(&self, server_id: &str) -> Result<Value> {
        self.request(
            Method::POST,
            &format!("/api/v1/servers/{server_id}/invites"),
            Some(&serde_json::json!({})),
        )
        .await
    }

    pub async fn respond_interaction(
        &self,
        id: &str,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Value> {
        let body = serde_json::to_value(payload)?;
        self.request(
            Method::POST,
            &format!("/api/v1/interactions/{id}/{token}"),
            Some(&body),
        )
        .await
    }

    pub async fn patch_interaction(
        &self,
        id: &str,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Value> {
        let body = serde_json::to_value(payload)?;
        self.request(
            Method::PATCH,
            &format!("/api/v1/interactions/{id}/{token}"),
            Some(&body),
        )
        .await
    }

    pub async fn delete_interaction(&self, id: &str, token: &str) -> Result<()> {
        self.request(
            Method::DELETE,
            &format!("/api/v1/interactions/{id}/{token}"),
            None,
        )
        .await?;
        Ok(())
    }
}
