use crate::bot::Bot;
use crate::model::{Channel, Interaction, Message, Server, User, value_to_string};
use crate::ui::MessagePayload;
use anyhow::Result;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Ctx {
    pub bot: Arc<Bot>,
    pub interaction: Interaction,
    pub user: User,
    pub server: Option<Server>,
    pub channel: Option<Channel>,
    pub args: HashMap<String, Value>,
    pub values: Vec<String>,
}

#[allow(dead_code)]
impl Ctx {
    pub fn arg(&self, name: &str) -> Option<&Value> {
        self.args.get(name)
    }

    pub fn arg_str(&self, name: &str) -> Option<String> {
        self.args
            .get(name)
            .and_then(value_to_string)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn arg_person(&self, name: &str) -> Option<String> {
        let value = self.args.get(name)?;
        match value {
            Value::String(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            }
            Value::Number(n) => Some(n.to_string()),
            Value::Object(obj) => {
                for key in ["id", "user_id", "value"] {
                    if let Some(v) = obj.get(key).and_then(value_to_string) {
                        return Some(v);
                    }
                }
                if let Some(user) = obj.get("user")
                    && let Some(v) = user.get("id").and_then(value_to_string)
                {
                    return Some(v);
                }
                None
            }
            Value::Array(arr) => arr.first().and_then(value_to_string),
            _ => None,
        }
    }

    pub fn arg_bool(&self, name: &str) -> Option<bool> {
        match self.args.get(name)? {
            Value::Bool(b) => Some(*b),
            Value::String(s) => match s.to_lowercase().as_str() {
                "true" | "yes" | "1" | "on" => Some(true),
                "false" | "no" | "0" | "off" => Some(false),
                _ => None,
            },
            Value::Number(n) => Some(n.as_i64().unwrap_or(0) != 0),
            _ => None,
        }
    }

    pub fn arg_i64(&self, name: &str) -> Option<i64> {
        match self.args.get(name)? {
            Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
            Value::String(s) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn arg_f64(&self, name: &str) -> Option<f64> {
        match self.args.get(name)? {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => {
                let t = s.trim();
                t.parse().ok().or_else(|| {
                    if !t.contains('.') {
                        t.replace(',', ".").parse().ok()
                    } else {
                        None
                    }
                })
            }
            _ => None,
        }
    }

    pub fn is_component(&self) -> bool {
        matches!(self.interaction.kind.as_str(), "button" | "menu")
    }

    pub fn username(&self) -> String {
        self.user.handle()
    }

    pub fn mention(&self) -> String {
        format!("@{}", self.user.handle())
    }

    async fn decorate(&self, payload: MessagePayload) -> MessagePayload {
        let site = self.bot.site_config().await;
        if !site.bot.support_button_enabled {
            return payload;
        }
        let url = self.bot.support_url().await;
        payload.with_support(&url)
    }

    pub async fn reply(&self, payload: MessagePayload) -> Result<Value> {
        let payload = self.decorate(payload).await;
        let value = self
            .bot
            .api
            .respond_interaction(&self.interaction.id, &self.interaction.token, &payload)
            .await?;
        let _ = self.bot.db.bump_stat("messages_sent", 1).await;
        Ok(value)
    }

    pub async fn reply_private(&self, payload: MessagePayload) -> Result<Value> {
        self.reply(payload.private(true)).await
    }

    pub async fn update(&self, payload: MessagePayload) -> Result<Value> {
        self.reply(payload.update(true)).await
    }

    pub async fn edit(&self, payload: MessagePayload) -> Result<Value> {
        let payload = self.decorate(payload).await;
        self.bot
            .api
            .patch_interaction(&self.interaction.id, &self.interaction.token, &payload)
            .await
    }

    pub async fn delete(&self) -> Result<()> {
        self.bot
            .api
            .delete_interaction(&self.interaction.id, &self.interaction.token)
            .await
    }

    pub async fn send(&self, channel_id: &str, payload: MessagePayload) -> Result<Message> {
        let payload = self.decorate(payload).await;
        let message = self.bot.api.send_message(channel_id, &payload).await?;
        let _ = self.bot.db.bump_stat("messages_sent", 1).await;
        Ok(message)
    }

    pub async fn send_here(&self, payload: MessagePayload) -> Result<Message> {
        let channel_id = self
            .interaction
            .channel_id
            .clone()
            .or_else(|| self.channel.as_ref().map(|c| c.id.clone()))
            .ok_or_else(|| anyhow::anyhow!("no channel in context"))?;
        self.send(&channel_id, payload).await
    }

    pub fn channel_id(&self) -> Option<String> {
        self.interaction
            .channel_id
            .clone()
            .or_else(|| self.channel.as_ref().map(|c| c.id.clone()))
    }

    pub async fn send_image(
        &self,
        channel_id: &str,
        payload: MessagePayload,
        filename: &str,
        png: Vec<u8>,
    ) -> Result<Message> {
        let uploaded = self
            .bot
            .api
            .upload_file(channel_id, filename, "image/png", png)
            .await?;
        self.send(channel_id, payload.files(vec![uploaded.id]))
            .await
    }

    pub async fn reply_with_image(
        &self,
        payload: MessagePayload,
        filename: &str,
        png: Vec<u8>,
    ) -> Result<()> {
        let Some(channel_id) = self.channel_id() else {
            return Err(anyhow::anyhow!("no channel in context"));
        };
        let uploaded = self
            .bot
            .api
            .upload_file(&channel_id, filename, "image/png", png)
            .await?;
        let with_files = payload.files(vec![uploaded.id]);
        match self.reply(with_files.clone()).await {
            Ok(_) => Ok(()),
            Err(err) => {
                tracing::warn!(
                    "interaction reply with image failed ({err:#}); falling back to a channel message"
                );
                let mut text_only = with_files.clone();
                text_only.files.clear();
                let _ = self.reply(text_only).await;
                self.send(&channel_id, with_files).await?;
                Ok(())
            }
        }
    }

    pub async fn update_with_image(
        &self,
        payload: MessagePayload,
        filename: &str,
        png: Vec<u8>,
    ) -> Result<()> {
        let Some(channel_id) = self.channel_id() else {
            return Err(anyhow::anyhow!("no channel in context"));
        };
        let uploaded = self
            .bot
            .api
            .upload_file(&channel_id, filename, "image/png", png)
            .await?;
        let with_files = payload.files(vec![uploaded.id]);
        match self.update(with_files.clone()).await {
            Ok(_) => Ok(()),
            Err(err) => {
                tracing::warn!(
                    "interaction update with image failed ({err:#}); falling back to a channel message"
                );
                let mut text_only = with_files.clone();
                text_only.files.clear();
                let _ = self.update(text_only).await;
                self.send(&channel_id, with_files).await?;
                Ok(())
            }
        }
    }
}
