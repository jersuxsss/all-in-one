use crate::model::{Button, Card, Form, Menu};
use serde::Serialize;

pub const BRAND: &str = "#fc2673";
pub const GREEN: &str = "#4fae4d";
pub const BLUE: &str = "#4d6cf0";
pub const AMBER: &str = "#ffb21e";
pub const RED: &str = "#ff6a4d";
pub const PURPLE: &str = "#8a4fe8";
pub const TEAL: &str = "#12a3b4";
pub const GRAY: &str = "#8b95a3";

#[derive(Debug, Clone, Serialize, Default)]
pub struct MessagePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Button>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub menus: Vec<Menu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub private: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

#[allow(dead_code)]
impl MessagePayload {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    pub fn card(mut self, card: Card) -> Self {
        self.cards.push(card);
        self
    }

    pub fn cards(mut self, cards: Vec<Card>) -> Self {
        self.cards = cards;
        self
    }

    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }

    pub fn buttons(mut self, buttons: Vec<Button>) -> Self {
        self.buttons = buttons;
        self
    }

    pub fn menu(mut self, menu: Menu) -> Self {
        self.menus.push(menu);
        self
    }

    pub fn private(mut self, private: bool) -> Self {
        self.private = Some(private);
        self
    }

    pub fn update(mut self, update: bool) -> Self {
        self.update = Some(update);
        self
    }

    pub fn wait(mut self, wait: bool) -> Self {
        self.wait = Some(wait);
        self
    }

    pub fn form(mut self, form: Form) -> Self {
        self.form = Some(form);
        self
    }

    pub fn reply_to(mut self, id: impl Into<String>) -> Self {
        self.reply_to = Some(id.into());
        self
    }

    pub fn files(mut self, files: Vec<String>) -> Self {
        self.files = files;
        self
    }

    pub fn with_support(mut self, url: &str) -> Self {
        let already = self
            .buttons
            .iter()
            .any(|b| b.url.as_deref() == Some(url) || b.label.to_lowercase().contains("support"));
        if already {
            return self;
        }
        if self.buttons.len() < 10 {
            self.buttons.push(Button::link("🆘 Support", url));
        }
        self
    }
}

pub fn error_card(title: impl Into<String>, text: impl Into<String>) -> Card {
    Card::new(title).text(text).color(RED)
}

#[allow(dead_code)]
pub fn success_card(title: impl Into<String>, text: impl Into<String>) -> Card {
    Card::new(title).text(text).color(GREEN)
}
