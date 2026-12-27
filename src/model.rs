use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Tag {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub second: String,
    #[serde(default)]
    pub effect: String,
    #[serde(default)]
    pub server_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct User {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub bio: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub bot: bool,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub early: bool,
    #[serde(default)]
    pub presence: Option<String>,
    #[serde(default)]
    pub tag: Option<Tag>,
    #[serde(default)]
    pub frame: Option<String>,
    #[serde(default)]
    pub deco: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl User {
    pub fn display_name(&self) -> String {
        if !self.name.trim().is_empty() {
            self.name.clone()
        } else if !self.username.trim().is_empty() {
            self.username.clone()
        } else {
            "Unknown".to_string()
        }
    }

    pub fn handle(&self) -> String {
        if !self.username.trim().is_empty() {
            self.username.clone()
        } else {
            self.display_name()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Role {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub hoist: bool,
    #[serde(default)]
    pub mentionable: bool,
    #[serde(default)]
    pub permissions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Member {
    #[serde(default)]
    pub user: User,
    #[serde(default)]
    pub joined: i64,
    #[serde(default)]
    pub presence: String,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Channel {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub topic: String,
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub position: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Server {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub banner: String,
    #[serde(default)]
    pub owner_id: String,
    #[serde(default)]
    pub channels: Vec<Channel>,
    #[serde(default)]
    pub members: Vec<Member>,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Server {
    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }

    pub fn member(&self, user_id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.user.id == user_id)
    }

    pub fn role_name(&self, role_id: &str) -> Option<&str> {
        self.roles
            .iter()
            .find(|r| r.id == role_id)
            .map(|r| r.name.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Field {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Card {
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<Field>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub footer: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub preview: bool,
}

#[allow(dead_code)]
impl Card {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn field(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.push(Field {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    pub fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = footer.into();
        self
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn preview(mut self, preview: bool) -> Self {
        self.preview = preview;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Button {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub main: bool,
}

impl Button {
    pub fn action(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            url: None,
            main: false,
        }
    }

    pub fn primary(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            url: None,
            main: true,
        }
    }

    pub fn link(label: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            id: String::new(),
            label: label.into(),
            url: Some(url.into()),
            main: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MenuChoice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Menu {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint: String,
    pub choices: Vec<MenuChoice>,
}

impl Menu {
    pub fn new(id: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            hint: hint.into(),
            choices: Vec::new(),
        }
    }

    pub fn choice(mut self, value: impl Into<String>, label: impl Into<String>) -> Self {
        self.choices.push(MenuChoice {
            value: value.into(),
            label: label.into(),
        });
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FormField {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub long: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Form {
    pub id: String,
    pub title: String,
    pub fields: Vec<FormField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileAttachment {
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Message {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub author: User,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub cards: Vec<Card>,
    #[serde(default)]
    pub buttons: Vec<Button>,
    #[serde(default)]
    pub menus: Vec<Menu>,
    #[serde(default)]
    pub files: Vec<FileAttachment>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BotInfo {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub bot: User,
    #[serde(default)]
    pub servers: u64,
    #[serde(default)]
    pub people: u64,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub listed: bool,
    #[serde(default)]
    pub public: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CommandOptionDef {
    pub name: String,
    pub about: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggest: Option<bool>,
}

impl CommandOptionDef {
    pub fn text(name: &str, about: &str, required: bool) -> Self {
        Self {
            name: name.to_string(),
            about: about.to_string(),
            kind: Some("text".to_string()),
            required: Some(required),
            choices: None,
            suggest: None,
        }
    }

    pub fn person(name: &str, about: &str, required: bool) -> Self {
        Self {
            name: name.to_string(),
            about: about.to_string(),
            kind: Some("person".to_string()),
            required: Some(required),
            choices: None,
            suggest: None,
        }
    }

    pub fn number(name: &str, about: &str, required: bool) -> Self {
        Self {
            name: name.to_string(),
            about: about.to_string(),
            kind: Some("number".to_string()),
            required: Some(required),
            choices: None,
            suggest: None,
        }
    }

    pub fn with_choices(mut self, choices: &[&str]) -> Self {
        self.choices = Some(choices.iter().map(|c| c.to_string()).collect());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RegisteredCommand {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub about: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct Interaction {
    pub id: String,
    pub token: String,
    pub kind: String,
    pub name: String,
    pub options: Value,
    pub values: Value,
    pub channel_id: Option<String>,
    pub message_id: Option<String>,
    pub server_id: Option<String>,
    pub user: Option<User>,
    pub member: Option<Member>,
    pub message: Option<Message>,
    pub app_id: Option<String>,
    pub raw: Value,
}

fn get_str(v: &Value, keys: &[&str]) -> Option<String> {
    let obj = v.as_object()?;
    for key in keys {
        match obj.get(*key) {
            Some(Value::String(s)) if !s.is_empty() => return Some(s.clone()),
            Some(Value::Number(n)) => return Some(n.to_string()),
            _ => {}
        }
    }
    None
}

fn get_value(v: &Value, keys: &[&str]) -> Option<Value> {
    let obj = v.as_object()?;
    for key in keys {
        if let Some(val) = obj.get(*key)
            && !val.is_null()
        {
            return Some(val.clone());
        }
    }
    None
}

pub fn value_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(arr) => {
            let parts: Vec<String> = arr.iter().filter_map(value_to_string).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(", "))
            }
        }
        Value::Object(obj) => {
            for key in ["value", "id", "user_id", "label", "name", "text"] {
                if let Some(inner) = obj.get(key)
                    && let Some(s) = value_to_string(inner)
                {
                    return Some(s);
                }
            }
            None
        }
        Value::Null => None,
    }
}

impl Interaction {
    pub fn from_value(v: &Value) -> Self {
        let base = v
            .get("interaction")
            .filter(|inner| inner.is_object())
            .unwrap_or(v);
        let user = get_value(
            base,
            &["user", "author", "member", "by", "who", "invoker", "caller"],
        )
        .and_then(|u| {
            if u.get("user").is_some() {
                u.get("user").cloned()
            } else {
                Some(u)
            }
        })
        .and_then(|u| serde_json::from_value::<User>(u).ok());
        let member =
            get_value(base, &["member"]).and_then(|m| serde_json::from_value::<Member>(m).ok());
        let message =
            get_value(base, &["message"]).and_then(|m| serde_json::from_value::<Message>(m).ok());
        let message_id = get_str(base, &["message_id", "message"])
            .or_else(|| message.as_ref().map(|m| m.id.clone()))
            .filter(|s| !s.is_empty());
        let channel_id = get_str(base, &["channel_id", "channel"])
            .or_else(|| message.as_ref().map(|m| m.channel_id.clone()))
            .filter(|s| !s.is_empty());
        let options = get_value(base, &["options", "data", "args", "fields", "params"])
            .unwrap_or(Value::Null);
        let values =
            get_value(base, &["values", "value", "selected", "choices"]).unwrap_or(Value::Null);
        let name =
            get_str(base, &["name", "command", "command_name", "custom_id"]).unwrap_or_default();
        let kind = get_str(base, &["kind", "type"]).unwrap_or_default();
        Self {
            id: get_str(base, &["id", "interaction_id"]).unwrap_or_default(),
            token: get_str(
                base,
                &["token", "secret", "key", "interaction_token", "reply_token"],
            )
            .unwrap_or_default(),
            kind,
            name,
            options,
            values,
            channel_id,
            message_id,
            server_id: get_str(base, &["server_id", "server", "guild_id"]),
            user,
            member,
            message,
            app_id: get_str(base, &["app_id", "application_id"]),
            raw: v.clone(),
        }
    }

    pub fn args(&self) -> std::collections::HashMap<String, Value> {
        let mut map = std::collections::HashMap::new();
        match &self.options {
            Value::Object(obj) => {
                for (k, v) in obj {
                    map.insert(k.clone(), v.clone());
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    if let Value::Object(obj) = item {
                        let name = obj
                            .get("name")
                            .or_else(|| obj.get("id"))
                            .or_else(|| obj.get("key"))
                            .and_then(|v| v.as_str());
                        if let Some(name) = name {
                            let val = obj
                                .get("value")
                                .or_else(|| obj.get("values"))
                                .or_else(|| obj.get("text"))
                                .or_else(|| obj.get("option"))
                                .cloned()
                                .unwrap_or(Value::Null);
                            map.insert(name.to_string(), val);
                        }
                    }
                }
            }
            _ => {}
        }
        map
    }

    pub fn values_vec(&self) -> Vec<String> {
        match &self.values {
            Value::Array(arr) => arr.iter().filter_map(value_to_string).collect(),
            Value::String(s) => vec![s.clone()],
            Value::Object(obj) => obj.values().filter_map(value_to_string).collect(),
            Value::Null => Vec::new(),
            other => value_to_string(other).into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_command_interaction_with_object_options() {
        let raw = json!({
            "id": "1",
            "token": "tok",
            "kind": "chat",
            "name": "poll",
            "options": { "question": "Pizza?", "options": "Yes, No" },
            "channel_id": "10",
            "user": { "id": "42", "username": "iker", "name": "Iker" }
        });
        let interaction = Interaction::from_value(&raw);
        assert_eq!(interaction.id, "1");
        assert_eq!(interaction.token, "tok");
        assert_eq!(interaction.kind, "chat");
        assert_eq!(interaction.name, "poll");
        assert_eq!(interaction.channel_id.as_deref(), Some("10"));
        assert_eq!(interaction.user.as_ref().unwrap().username, "iker");
        let args = interaction.args();
        assert_eq!(
            args.get("question").and_then(value_to_string).as_deref(),
            Some("Pizza?")
        );
    }

    #[test]
    fn parses_array_options_and_values() {
        let raw = json!({
            "id": "2",
            "token": "tok",
            "kind": "button",
            "name": "poll:vote:abc:1",
            "values": ["1"],
            "options": [
                { "name": "question", "value": "Pizza?" },
                { "name": "person", "value": { "id": "99", "name": "Ana" } }
            ],
            "member": { "user": { "id": "42", "username": "iker" }, "roles": [] }
        });
        let interaction = Interaction::from_value(&raw);
        assert_eq!(interaction.kind, "button");
        assert_eq!(interaction.values_vec(), vec!["1"]);
        let args = interaction.args();
        assert_eq!(
            args.get("question").and_then(value_to_string).as_deref(),
            Some("Pizza?")
        );
        assert_eq!(interaction.user.unwrap().id, "42");
    }

    #[test]
    fn parses_form_interaction() {
        let raw = json!({
            "id": "3",
            "token": "tok",
            "kind": "form",
            "name": "feedback",
            "options": { "message": "Great bot!" }
        });
        let interaction = Interaction::from_value(&raw);
        assert_eq!(interaction.kind, "form");
        assert_eq!(interaction.name, "feedback");
        assert_eq!(
            interaction
                .args()
                .get("message")
                .and_then(value_to_string)
                .as_deref(),
            Some("Great bot!")
        );
    }
}
