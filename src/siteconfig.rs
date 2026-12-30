use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const DEFAULT_GOLD: &str = "#c6f36b";
pub const DEFAULT_RUST: &str = "#ff6b57";
pub const DEFAULT_TEAL: &str = "#48e5d5";
pub const DEFAULT_INK: &str = "#060b14";
pub const DEFAULT_CREAM: &str = "#f2f4ef";
pub const SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SiteConfig {
    pub schema_version: u32,
    pub site: SiteInfo,
    pub appearance: Appearance,
    pub content: Content,
    pub commands: CommandSettings,
    pub bot: BotSettings,
}

impl Default for SiteConfig {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            site: SiteInfo::default(),
            appearance: Appearance::default(),
            content: Content::default(),
            commands: CommandSettings::default(),
            bot: BotSettings::default(),
        }
    }
}

impl SiteConfig {
    pub fn from_stored(raw: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(raw).ok()?;
        let version = value
            .get("schema_version")
            .and_then(|value| value.as_u64())
            .unwrap_or(0);
        if version >= u64::from(SCHEMA_VERSION) {
            serde_json::from_value(value).ok()
        } else {
            Self::migrate_legacy(raw)
        }
    }

    pub fn migrate_legacy(raw: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(raw).ok()?;
        let version = value
            .get("schema_version")
            .and_then(|value| value.as_u64())
            .unwrap_or(0);
        if version >= u64::from(SCHEMA_VERSION) {
            return None;
        }
        let mut fresh = SiteConfig::default();
        if let Some(old_site) = value.get("site") {
            if let Some(name) = old_site.get("site_name").and_then(|value| value.as_str()) {
                let name = name.trim();
                if !name.is_empty() {
                    fresh.site.site_name = name.to_string();
                }
            }
            if let Some(enabled) = old_site.get("enabled").and_then(|value| value.as_bool()) {
                fresh.site.enabled = enabled;
            }
        }
        if let Some(bot) = value.get("bot")
            && let Ok(parsed) = serde_json::from_value::<BotSettings>(bot.clone())
        {
            fresh.bot = parsed;
        }
        if let Some(commands) = value.get("commands")
            && let Ok(parsed) = serde_json::from_value::<CommandSettings>(commands.clone())
        {
            fresh.commands = parsed;
        }
        fresh.bot.support_channels_text = fresh
            .bot
            .support_channels_text
            .replace("#novedades", "#news")
            .replace("#announcements", "#news");
        Some(fresh)
    }

    pub fn command_disabled(&self, name: &str) -> bool {
        self.commands
            .disabled
            .iter()
            .any(|c| c.eq_ignore_ascii_case(name))
    }

    pub fn command_about(&self, name: &str, default: &str) -> String {
        self.commands
            .about
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| default.to_string())
    }

    pub fn validate(&mut self) -> Result<(), String> {
        let mut value = serde_json::to_value(&*self).map_err(|err| err.to_string())?;
        trim_json(&mut value);
        *self = serde_json::from_value(value).map_err(|err| err.to_string())?;
        self.schema_version = SCHEMA_VERSION;

        self.site.ticker = clean_list(self.site.ticker.clone(), 40);
        self.content.gallery_captions = clean_list(self.content.gallery_captions.clone(), 8);
        self.content.manifesto_marquee = clean_list(self.content.manifesto_marquee.clone(), 40);
        self.content.stats = clean_stats(self.content.stats.clone());
        self.content.features = clean_features(self.content.features.clone());
        self.content.support_steps = clean_steps(self.content.support_steps.clone());
        self.content.faq = clean_faq(self.content.faq.clone());
        self.content.changelog = clean_changelog(self.content.changelog.clone());

        check_len(&self.site.site_name, 80, "site.site_name", true)?;
        check_len(&self.site.brand_mark, 60, "site.brand_mark", true)?;
        check_len(&self.site.brand_sub, 80, "site.brand_sub", false)?;
        check_len(&self.site.meta_title, 160, "site.meta_title", true)?;
        check_len(
            &self.site.meta_description,
            320,
            "site.meta_description",
            false,
        )?;
        for (value, max, field, required) in [
            (&self.site.hero_kicker, 160, "site.hero_kicker", false),
            (&self.site.hero_line_1, 40, "site.hero_line_1", true),
            (&self.site.hero_line_2, 40, "site.hero_line_2", true),
            (&self.site.hero_hand, 120, "site.hero_hand", false),
            (&self.site.hero_eyebrow, 200, "site.hero_eyebrow", false),
            (&self.site.hero_lede, 500, "site.hero_lede", true),
            (
                &self.site.hero_primary_label,
                60,
                "site.hero_primary_label",
                true,
            ),
            (
                &self.site.hero_secondary_label,
                60,
                "site.hero_secondary_label",
                true,
            ),
            (
                &self.site.hero_invite_label,
                60,
                "site.hero_invite_label",
                true,
            ),
            (&self.site.hero_badge, 160, "site.hero_badge", false),
            (&self.site.hero_badge_core, 8, "site.hero_badge_core", true),
            (
                &self.site.hero_image_caption,
                120,
                "site.hero_image_caption",
                false,
            ),
            (
                &self.site.hero_cover_caption,
                120,
                "site.hero_cover_caption",
                false,
            ),
            (
                &self.site.hero_scroll_label,
                40,
                "site.hero_scroll_label",
                false,
            ),
            (
                &self.site.hero_stats_line,
                320,
                "site.hero_stats_line",
                false,
            ),
            (&self.site.footer_note, 400, "site.footer_note", true),
            (&self.site.footer_credit, 160, "site.footer_credit", false),
            (&self.site.offline_title, 120, "site.offline_title", true),
            (&self.site.offline_text, 500, "site.offline_text", true),
        ] {
            check_len(value, max, field, required)?;
        }
        for (value, field) in [
            (&self.site.hero_primary_href, "site.hero_primary_href"),
            (&self.site.hero_secondary_href, "site.hero_secondary_href"),
        ] {
            check_href(value, field)?;
        }
        check_list_len(&self.site.ticker, 40, "site.ticker")?;
        check_list_len(
            &self.content.gallery_captions,
            8,
            "content.gallery_captions",
        )?;

        validate_appearance(&mut self.appearance)?;

        for (value, max, field, required) in [
            (&self.content.notice_text, 300, "content.notice_text", false),
            (
                &self.content.notice_link_label,
                60,
                "content.notice_link_label",
                false,
            ),
            (
                &self.content.manifesto_index,
                8,
                "content.manifesto_index",
                true,
            ),
            (
                &self.content.manifesto_label,
                60,
                "content.manifesto_label",
                true,
            ),
            (
                &self.content.manifesto_meta,
                100,
                "content.manifesto_meta",
                false,
            ),
            (
                &self.content.manifesto_title,
                240,
                "content.manifesto_title",
                true,
            ),
            (
                &self.content.manifesto_quote,
                240,
                "content.manifesto_quote",
                false,
            ),
            (
                &self.content.manifesto_author,
                100,
                "content.manifesto_author",
                false,
            ),
            (
                &self.content.manifesto_body_1,
                2000,
                "content.manifesto_body_1",
                false,
            ),
            (
                &self.content.manifesto_body_2,
                2000,
                "content.manifesto_body_2",
                false,
            ),
            (
                &self.content.manifesto_signature_title,
                100,
                "content.manifesto_signature_title",
                false,
            ),
            (
                &self.content.manifesto_signature_note,
                240,
                "content.manifesto_signature_note",
                false,
            ),
            (
                &self.content.manifesto_hand,
                120,
                "content.manifesto_hand",
                false,
            ),
            (
                &self.content.commands_index,
                8,
                "content.commands_index",
                true,
            ),
            (
                &self.content.commands_label,
                60,
                "content.commands_label",
                true,
            ),
            (
                &self.content.commands_meta,
                100,
                "content.commands_meta",
                false,
            ),
            (
                &self.content.commands_title,
                240,
                "content.commands_title",
                true,
            ),
            (
                &self.content.commands_desc,
                500,
                "content.commands_desc",
                false,
            ),
            (
                &self.content.commands_placeholder,
                80,
                "content.commands_placeholder",
                false,
            ),
            (
                &self.content.commands_empty,
                160,
                "content.commands_empty",
                false,
            ),
            (
                &self.content.features_index,
                8,
                "content.features_index",
                true,
            ),
            (
                &self.content.features_label,
                60,
                "content.features_label",
                true,
            ),
            (
                &self.content.features_meta,
                100,
                "content.features_meta",
                false,
            ),
            (
                &self.content.features_title,
                240,
                "content.features_title",
                true,
            ),
            (
                &self.content.features_desc,
                500,
                "content.features_desc",
                false,
            ),
            (
                &self.content.features_hand,
                120,
                "content.features_hand",
                false,
            ),
            (
                &self.content.support_index,
                8,
                "content.support_index",
                true,
            ),
            (
                &self.content.support_label,
                60,
                "content.support_label",
                true,
            ),
            (
                &self.content.support_meta,
                100,
                "content.support_meta",
                false,
            ),
            (
                &self.content.support_title,
                240,
                "content.support_title",
                true,
            ),
            (
                &self.content.support_desc,
                500,
                "content.support_desc",
                false,
            ),
            (
                &self.content.support_card_title,
                120,
                "content.support_card_title",
                true,
            ),
            (
                &self.content.support_card_text,
                600,
                "content.support_card_text",
                false,
            ),
            (
                &self.content.support_server_label,
                60,
                "content.support_server_label",
                false,
            ),
            (
                &self.content.support_ticket_title,
                160,
                "content.support_ticket_title",
                false,
            ),
            (
                &self.content.support_ticket_text,
                600,
                "content.support_ticket_text",
                false,
            ),
            (
                &self.content.support_cta_label,
                60,
                "content.support_cta_label",
                true,
            ),
            (
                &self.content.support_github_label,
                60,
                "content.support_github_label",
                true,
            ),
            (&self.content.faq_index, 8, "content.faq_index", true),
            (&self.content.faq_label, 60, "content.faq_label", true),
            (&self.content.faq_meta, 100, "content.faq_meta", false),
            (&self.content.faq_title, 240, "content.faq_title", true),
            (&self.content.faq_desc, 500, "content.faq_desc", false),
            (&self.content.faq_hand, 120, "content.faq_hand", false),
            (
                &self.content.changelog_index,
                8,
                "content.changelog_index",
                true,
            ),
            (
                &self.content.changelog_label,
                60,
                "content.changelog_label",
                true,
            ),
            (
                &self.content.changelog_meta,
                100,
                "content.changelog_meta",
                false,
            ),
            (
                &self.content.changelog_title,
                240,
                "content.changelog_title",
                true,
            ),
            (
                &self.content.changelog_desc,
                500,
                "content.changelog_desc",
                false,
            ),
            (&self.content.cta_kicker, 100, "content.cta_kicker", false),
            (&self.content.cta_title, 240, "content.cta_title", true),
            (&self.content.cta_text, 500, "content.cta_text", false),
            (
                &self.content.cta_primary_label,
                60,
                "content.cta_primary_label",
                true,
            ),
            (
                &self.content.cta_secondary_label,
                60,
                "content.cta_secondary_label",
                true,
            ),
        ] {
            check_len(value, max, field, required)?;
        }
        check_href(&self.content.notice_link_href, "content.notice_link_href")?;
        check_list_len(
            &self.content.manifesto_marquee,
            40,
            "content.manifesto_marquee",
        )?;
        check_list_len(&self.content.stats, 8, "content.stats")?;
        for item in &self.content.stats {
            check_len(&item.key, 40, "content.stats.key", true)?;
            check_len(&item.label, 60, "content.stats.label", true)?;
            check_len(&item.note, 120, "content.stats.note", false)?;
        }
        check_list_len(&self.content.features, 12, "content.features")?;
        for item in &self.content.features {
            check_len(&item.tag, 60, "content.features.tag", false)?;
            check_len(&item.title, 120, "content.features.title", true)?;
            check_len(&item.text, 600, "content.features.text", false)?;
        }
        check_list_len(&self.content.support_steps, 8, "content.support_steps")?;
        for item in &self.content.support_steps {
            check_len(&item.title, 120, "content.support_steps.title", true)?;
            check_len(&item.text, 600, "content.support_steps.text", false)?;
        }
        check_list_len(&self.content.faq, 30, "content.faq")?;
        for item in &self.content.faq {
            check_len(&item.question, 240, "content.faq.question", true)?;
            check_len(&item.answer, 1200, "content.faq.answer", true)?;
        }
        check_list_len(&self.content.changelog, 20, "content.changelog")?;
        for item in &self.content.changelog {
            check_len(&item.version, 40, "content.changelog.version", true)?;
            check_len(&item.date, 40, "content.changelog.date", false)?;
            check_len(&item.title, 160, "content.changelog.title", true)?;
            check_list_len(&item.items, 15, "content.changelog.items")?;
            for line in &item.items {
                check_len(line, 400, "content.changelog.items", false)?;
            }
        }

        let valid_names: Vec<String> = crate::commands::all()
            .into_iter()
            .map(|spec| spec.name.to_string())
            .collect();
        let mut disabled = Vec::new();
        for name in &self.commands.disabled {
            if let Some(valid) = valid_names
                .iter()
                .find(|valid| valid.eq_ignore_ascii_case(name))
                && !disabled.contains(valid)
            {
                disabled.push(valid.clone());
            }
        }
        self.commands.disabled = disabled;
        let mut about = HashMap::new();
        for (name, text) in &self.commands.about {
            let Some(valid) = valid_names
                .iter()
                .find(|valid| valid.eq_ignore_ascii_case(name))
            else {
                continue;
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            check_len(text, 300, "commands.about", false)?;
            about.insert(valid.clone(), text.to_string());
        }
        self.commands.about = about;

        check_len(
            &self.bot.support_server_id,
            40,
            "bot.support_server_id",
            true,
        )?;
        check_len(
            &self.bot.support_channel_id,
            40,
            "bot.support_channel_id",
            true,
        )?;
        check_len(&self.bot.support_role_id, 40, "bot.support_role_id", false)?;
        check_len(&self.bot.support_invite, 300, "bot.support_invite", false)?;
        check_len(&self.bot.github_url, 300, "bot.github_url", false)?;
        check_len(&self.bot.public_url, 300, "bot.public_url", false)?;
        check_len(
            &self.bot.support_card_text,
            600,
            "bot.support_card_text",
            false,
        )?;
        check_len(
            &self.bot.support_channels_text,
            300,
            "bot.support_channels_text",
            false,
        )?;
        check_len(
            &self.bot.ticket_starter_text,
            600,
            "bot.ticket_starter_text",
            true,
        )?;
        check_len(&self.bot.ticket_welcome, 1200, "bot.ticket_welcome", true)?;
        check_len(
            &self.bot.ticket_closed_message,
            600,
            "bot.ticket_closed_message",
            true,
        )?;
        check_len(
            &self.bot.maintenance_message,
            600,
            "bot.maintenance_message",
            true,
        )?;

        for (value, field) in [
            (&self.bot.support_server_id, "bot.support_server_id"),
            (&self.bot.support_channel_id, "bot.support_channel_id"),
            (&self.bot.support_role_id, "bot.support_role_id"),
        ] {
            if !value.is_empty() && !value.chars().all(|c| c.is_ascii_digit()) {
                return Err(format!("{field} must contain only digits (a Matador ID)"));
            }
        }
        for (value, field) in [
            (&self.bot.support_invite, "bot.support_invite"),
            (&self.bot.github_url, "bot.github_url"),
            (&self.bot.public_url, "bot.public_url"),
        ] {
            if !value.is_empty() && !is_http_url(value) {
                return Err(format!("{field} must start with http:// or https://"));
            }
        }
        self.bot.ticket_prefix = self
            .bot
            .ticket_prefix
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        if self.bot.ticket_prefix.is_empty() {
            self.bot.ticket_prefix = "ticket-".to_string();
        }
        check_len(&self.bot.ticket_prefix, 32, "bot.ticket_prefix", true)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SiteInfo {
    pub enabled: bool,
    pub site_name: String,
    pub brand_mark: String,
    pub brand_sub: String,
    pub meta_title: String,
    pub meta_description: String,
    pub hero_kicker: String,
    pub hero_line_1: String,
    pub hero_line_2: String,
    pub hero_hand: String,
    pub hero_eyebrow: String,
    pub hero_lede: String,
    pub hero_primary_label: String,
    pub hero_primary_href: String,
    pub hero_secondary_label: String,
    pub hero_secondary_href: String,
    pub hero_invite_label: String,
    pub hero_badge: String,
    pub hero_badge_core: String,
    pub hero_image_caption: String,
    pub hero_cover_caption: String,
    pub hero_scroll_label: String,
    pub hero_stats_line: String,
    pub ticker: Vec<String>,
    pub footer_note: String,
    pub footer_credit: String,
    pub offline_title: String,
    pub offline_text: String,
}

impl Default for SiteInfo {
    fn default() -> Self {
        Self {
            enabled: true,
            site_name: "All In One".into(),
            brand_mark: "ALL IN ONE".into(),
            brand_sub: "SIGNAL DECK".into(),
            meta_title: "All In One — One bot. Everything.".into(),
            meta_description: "All In One is the everything-bot for Matador: 74 commands, configurable verification, welcome messages, per-server tickets, live games, reminders, generated images, lookups and human support, all in one place.".into(),
            hero_kicker: "MATADOR BOT · 74 COMMANDS · OPEN SOURCE".into(),
            hero_line_1: "ONE BOT.".into(),
            hero_line_2: "EVERYTHING.".into(),
            hero_hand: "one bot, zero clutter…".into(),
            hero_eyebrow: "TOOLS · GAMES · VERIFICATION · TICKETS · SUPPORT".into(),
            hero_lede: "All In One turns any Matador server into your favorite place to be: 74 commands, configurable verification, welcome messages, per-server tickets, live games, reminders, generated images, live lookups and real human support.".into(),
            hero_primary_label: "EXPLORE COMMANDS".into(),
            hero_primary_href: "#commands".into(),
            hero_secondary_label: "OPEN SUPPORT".into(),
            hero_secondary_href: "#support".into(),
            hero_invite_label: "ADD TO MATADOR".into(),
            hero_badge: "ONE BOT · ALL IN ONE · MATADOR ·".into(),
            hero_badge_core: "AIO".into(),
            hero_image_caption: "ALL IN ONE · SIGNAL CORE".into(),
            hero_cover_caption: "DECK 01 · 2026".into(),
            hero_scroll_label: "SCROLL TO EXPLORE".into(),
            hero_stats_line: "74 COMMANDS · 7 CATEGORIES · VERIFICATION · TICKETS · OPEN SOURCE".into(),
            ticker: vec![
                "74 COMMANDS".into(),
                "VERIFICATION".into(),
                "WELCOME MESSAGES".into(),
                "TICKETS".into(),
                "TOOLS".into(),
                "LIVE GAMES".into(),
                "REMINDERS".into(),
                "NOTES & TASKS".into(),
                "GENERATED IMAGES".into(),
                "HUMAN SUPPORT".into(),
                "OPEN SOURCE".into(),
            ],
            footer_note: "All In One — one bot to give your Matador server everything it needs, without the noise.".into(),
            footer_credit: "Iker (jersuxs) · MIT".into(),
            offline_title: "Deck offline".into(),
            offline_text: "The site is taking a short break. All In One is still available on Matador while we are back.".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Appearance {
    pub ink: String,
    pub ink_2: String,
    pub ink_3: String,
    pub cream: String,
    pub cream_2: String,
    pub cream_3: String,
    pub gold: String,
    pub amber: String,
    pub rust: String,
    pub teal: String,
    pub teal_deep: String,
    pub cobalt: String,
    pub grain: bool,
    pub custom_cursor: bool,
    pub preloader: bool,
    pub ticker: bool,
    pub animations: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            ink: DEFAULT_INK.into(),
            ink_2: "#0b1322".into(),
            ink_3: "#111c30".into(),
            cream: DEFAULT_CREAM.into(),
            cream_2: "#c7d0dd".into(),
            cream_3: "#8e9bb0".into(),
            gold: DEFAULT_GOLD.into(),
            amber: "#ffd166".into(),
            rust: DEFAULT_RUST.into(),
            teal: DEFAULT_TEAL.into(),
            teal_deep: "#0c3b46".into(),
            cobalt: "#5b8cff".into(),
            grain: true,
            custom_cursor: true,
            preloader: true,
            ticker: true,
            animations: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Content {
    #[serde(alias = "announcement_enabled")]
    pub notice_enabled: bool,
    #[serde(alias = "announcement_text")]
    pub notice_text: String,
    #[serde(alias = "announcement_link_label")]
    pub notice_link_label: String,
    #[serde(alias = "announcement_link_href")]
    pub notice_link_href: String,
    pub manifesto_index: String,
    pub manifesto_label: String,
    pub manifesto_meta: String,
    pub manifesto_title: String,
    pub manifesto_quote: String,
    pub manifesto_author: String,
    pub manifesto_body_1: String,
    pub manifesto_body_2: String,
    pub manifesto_signature_title: String,
    pub manifesto_signature_note: String,
    pub manifesto_hand: String,
    pub gallery_captions: Vec<String>,
    pub manifesto_marquee: Vec<String>,
    pub stats: Vec<StatItem>,
    pub commands_index: String,
    pub commands_label: String,
    pub commands_meta: String,
    pub commands_title: String,
    pub commands_desc: String,
    pub commands_placeholder: String,
    pub commands_empty: String,
    pub features_index: String,
    pub features_label: String,
    pub features_meta: String,
    pub features_title: String,
    pub features_desc: String,
    pub features_hand: String,
    pub features: Vec<FeatureItem>,
    pub support_index: String,
    pub support_label: String,
    pub support_meta: String,
    pub support_title: String,
    pub support_desc: String,
    pub support_card_title: String,
    pub support_card_text: String,
    pub support_server_label: String,
    pub support_ticket_title: String,
    pub support_ticket_text: String,
    pub support_steps: Vec<StepItem>,
    pub support_cta_label: String,
    pub support_github_label: String,
    pub faq_index: String,
    pub faq_label: String,
    pub faq_meta: String,
    pub faq_title: String,
    pub faq_desc: String,
    pub faq_hand: String,
    pub faq: Vec<FaqItem>,
    pub changelog_index: String,
    pub changelog_label: String,
    pub changelog_meta: String,
    pub changelog_title: String,
    pub changelog_desc: String,
    pub changelog: Vec<ChangelogItem>,
    pub cta_kicker: String,
    pub cta_title: String,
    pub cta_text: String,
    pub cta_primary_label: String,
    pub cta_secondary_label: String,
}

impl Default for Content {
    fn default() -> Self {
        Self {
            notice_enabled: true,
            notice_text: "Version v0.6.0 is live: verification levels, welcome messages, per-server tickets and the new /website command, all configurable from the dashboard.".into(),
            notice_link_label: "READ THE LOG".into(),
            notice_link_href: "#changelog".into(),
            manifesto_index: "01".into(),
            manifesto_label: "WHY ALL IN ONE".into(),
            manifesto_meta: "ONE BOT → YOUR SERVER".into(),
            manifesto_title: "Everything was too much. *So we made it one.*".into(),
            manifesto_quote: "“One bot. Every tool your server needs.”".into(),
            manifesto_author: "— ALL IN ONE".into(),
            manifesto_body_1: "All In One started with a simple idea: a Matador server should not need ten different bots to feel alive. One place to calculate, convert, play, remember, create images, look up the world and get help when something breaks.".into(),
            manifesto_body_2: "It is not a pile of loose commands. It is a living toolkit: every reply is considered, every game keeps score and every suggestion has a place to be heard. Now it also has a home on the web and a dashboard where everything can be tuned.".into(),
            manifesto_signature_title: "SIGNAL DECK".into(),
            manifesto_signature_note: "Synced live from the dashboard.".into(),
            manifesto_hand: "one bot, zero clutter…".into(),
            gallery_captions: vec![
                "ALL IN ONE · SIGNAL CORE".into(),
                "SIGNAL DECK · 2026".into(),
                "74 COMMANDS · 7 CATEGORIES".into(),
                "VERIFICATION · WELCOME · TICKETS".into(),
                "SUPPORT · PEOPLE FIRST".into(),
            ],
            manifesto_marquee: vec![
                "TOOLS".into(),
                "GAMES".into(),
                "PRODUCTIVITY".into(),
                "TEXT".into(),
                "LOOKUPS".into(),
                "IMAGES".into(),
                "SUPPORT".into(),
                "FUN".into(),
            ],
            stats: vec![
                StatItem {
                    key: "commands_available".into(),
                    label: "COMMANDS".into(),
                    note: "ready to use".into(),
                },
                StatItem {
                    key: "servers".into(),
                    label: "SERVERS".into(),
                    note: "where All In One lives".into(),
                },
                StatItem {
                    key: "interactions".into(),
                    label: "INTERACTIONS".into(),
                    note: "handled live".into(),
                },
                StatItem {
                    key: "commands_run".into(),
                    label: "COMMANDS RUN".into(),
                    note: "since first boot".into(),
                },
            ],
            commands_index: "02".into(),
            commands_label: "COMMANDS".into(),
            commands_meta: "74 COMMANDS · 7 CATEGORIES".into(),
            commands_title: "The full arsenal. *No fine print.*".into(),
            commands_desc: "Search by name or filter by category. Click any card to copy the command and paste it in Matador.".into(),
            commands_placeholder: "Search commands, categories or descriptions…".into(),
            commands_empty: "No commands match your search.".into(),
            features_index: "03".into(),
            features_label: "FEATURES".into(),
            features_meta: "BUILT TO BE USED".into(),
            features_title: "What happens when *everything* fits.".into(),
            features_desc: "Every category is designed to solve something real without leaving Matador.".into(),
            features_hand: "made to last…".into(),
            features: vec![
                FeatureItem {
                    tag: "01 · TOOLS".into(),
                    title: "Calculations, text and data.".into(),
                    text: "Calculator, converters, hashing, Base64, QR codes, colors, weather, currency, Wikipedia and more — handled in one command.".into(),
                },
                FeatureItem {
                    tag: "02 · GAMES".into(),
                    title: "Games that keep score.".into(),
                    text: "Trivia, tic-tac-toe, blackjack, hangman, slots, rock-paper-scissors and persistent leaderboards for server bragging rights.".into(),
                },
                FeatureItem {
                    tag: "03 · PRODUCTIVITY".into(),
                    title: "Your server, in order.".into(),
                    text: "Reminders with snooze, to-do lists and personal notes that survive restarts.".into(),
                },
                FeatureItem {
                    tag: "04 · IMAGES".into(),
                    title: "Cards made on the spot.".into(),
                    text: "Profiles, leaderboards, quotes, QR codes, colors, wanted posters and achievements generated instantly.".into(),
                },
                FeatureItem {
                    tag: "05 · SERVER SYSTEMS".into(),
                    title: "Verification, welcomes and tickets.".into(),
                    text: "Three verification levels from one-click to image captcha, custom welcome cards and per-server ticket panels with staff roles, all tuned in the dashboard.".into(),
                },
                FeatureItem {
                    tag: "06 · SUPPORT".into(),
                    title: "Real people behind the bot.".into(),
                    text: "A support server, private tickets and a team that reads every suggestion.".into(),
                },
                FeatureItem {
                    tag: "07 · OPEN SOURCE".into(),
                    title: "Transparent by design.".into(),
                    text: "MIT license, public code on GitHub and a community that helps improve it every week.".into(),
                },
            ],
            support_index: "04".into(),
            support_label: "SUPPORT".into(),
            support_meta: "PEOPLE, NOT FORMS".into(),
            support_title: "When something breaks, *we show up.*".into(),
            support_desc: "A support server with clear channels, pinned guides and private tickets so nothing gets lost.".into(),
            support_card_title: "All In One Support".into(),
            support_card_text: "Need help, found a bug or have an idea? Join the support server, open a ticket or browse the code.".into(),
            support_server_label: "SUPPORT SERVER".into(),
            support_ticket_title: "Need help with something specific?".into(),
            support_ticket_text: "From #support you can open a private ticket. A thread is created just for you and the support team, with custom permissions, to talk it through.".into(),
            support_steps: vec![
                StepItem {
                    title: "Join the server".into(),
                    text: "Hop into All In One Support using the button below.".into(),
                },
                StepItem {
                    title: "Open a ticket".into(),
                    text: "Press 🎫 Open a ticket in #support and a private thread with you and the team is created.".into(),
                },
                StepItem {
                    title: "Talk it through".into(),
                    text: "Tell us what happened in as much detail as you can. When it is solved, close the ticket with one click.".into(),
                },
            ],
            support_cta_label: "JOIN SUPPORT".into(),
            support_github_label: "VIEW SOURCE ON GITHUB".into(),
            faq_index: "05".into(),
            faq_label: "GUIDE".into(),
            faq_meta: "FREQUENTLY ASKED".into(),
            faq_title: "Everything you wanted to know. *And then some.*".into(),
            faq_desc: "Quick answers to the usual questions before you write to us.".into(),
            faq_hand: "questions, answers…".into(),
            faq: vec![
                FaqItem {
                    question: "What is All In One?".into(),
                    answer: "A bot for Matador that brings tools, games, productivity, image generation, live lookups and support into one place. It works with slash commands and interactive controls.".into(),
                },
                FaqItem {
                    question: "How do I add it to my server?".into(),
                    answer: "Press any Add to Matador button on this page, approve the permissions and pick your server. Your 74 commands are ready in seconds.".into(),
                },
                FaqItem {
                    question: "Is it free?".into(),
                    answer: "Yes. All In One is free and open source under the MIT license. There are no paid tiers and no ads.".into(),
                },
                FaqItem {
                    question: "Can I configure verification, welcome messages and tickets for my server?".into(),
                    answer: "Yes. Sign in to the dashboard, open Configure and pick a server you manage. You can enable verification with three challenge levels, set a verified role and channel, customize the welcome message and configure a ticket panel with its own staff role, prefix and copy. Changes apply immediately.".into(),
                },
                FaqItem {
                    question: "How do I open a support ticket?".into(),
                    answer: "Join the support server, go to #support and press Open a ticket. A private thread opens for you and the team. You can also use /support inside any server.".into(),
                },
                FaqItem {
                    question: "Can I request a command or an improvement?".into(),
                    answer: "Of course. Use #suggestions in the support server or the Feedback button inside /help. We read every idea.".into(),
                },
                FaqItem {
                    question: "What data does the bot store?".into(),
                    answer: "Only what persistent features need: polls, reminders, to-dos, notes and game scores. It never sells or shares data with third parties.".into(),
                },
            ],
            changelog_index: "06".into(),
            changelog_label: "CHANGELOG".into(),
            changelog_meta: "LATEST RELEASES".into(),
            changelog_title: "Every release leaves a *mark.*".into(),
            changelog_desc: "A quick look at what changed lately. Full history lives on GitHub.".into(),
            changelog: vec![
                ChangelogItem {
                    version: "v0.6.0".into(),
                    date: "2026-12-30".into(),
                    title: "Verification, welcomes, tickets and website links".into(),
                    items: vec![
                        "New /website command plus website, dashboard and GitHub links across bot embeds.".into(),
                        "Per-server verification with three levels: one-click, math challenge and image captcha, with /verify and automatic prompts on join.".into(),
                        "Custom welcome cards and per-server ticket panels with /ticketpanel, staff roles, prefixes and messages.".into(),
                        "Dashboard Configure now includes Verification, Welcome and Tickets for every server you manage, plus a Server setup view for the owner.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.5.0".into(),
                    date: "2026-12-30".into(),
                    title: "Owner deck and user server configuration".into(),
                    items: vec![
                        "The owner account (130666920088174592) always sees the full admin deck; other Matador users get the normal user deck.".into(),
                        "Normal users can configure disabled commands and custom descriptions for each server they manage.".into(),
                        "Per-server overrides apply immediately to commands and /help without touching global settings.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.4.3".into(),
                    date: "2026-12-30".into(),
                    title: "Official domain and rich link embeds".into(),
                    items: vec![
                        "All In One now lives at jersuxstudios.podu.dev with the dashboard at /dashboard.".into(),
                        "New 1200×630 Signal Deck embed banner, Open Graph and Twitter cards, and canonical URLs.".into(),
                        "Matador OAuth redirect URI and bot embeds use the new public domain.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.4.2".into(),
                    date: "2026-12-30".into(),
                    title: "Matador server icons and avatars".into(),
                    items: vec![
                        "Server icons and Matador profile avatars now load from the correct Matador media endpoint.".into(),
                        "Dashboard server cards show real server icons instead of blank placeholders.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.4.1".into(),
                    date: "2026-12-30".into(),
                    title: "Legacy config migration fix".into(),
                    items: vec![
                        "Legacy configurations without a schema version are now migrated to the English Signal Deck defaults.".into(),
                        "Existing site name, enabled flag, bot settings and command overrides are preserved.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.4.0".into(),
                    date: "2026-12-30".into(),
                    title: "Signal Deck redesign and Matador sign-in".into(),
                    items: vec![
                        "New Signal Deck website with custom illustrations, banners and a sharper dark identity.".into(),
                        "English copy across the site and dashboard.".into(),
                        "Sign in with Matador to see the bot's servers and your own servers from the dashboard.".into(),
                        "Custom cursor fixed; it now follows the pointer reliably.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.3.1".into(),
                    date: "2026-12-29".into(),
                    title: "Notice naming compatibility fix".into(),
                    items: vec![
                        "Renamed public notice identifiers so pages load behind strict network filters.".into(),
                        "Legacy config keys still load cleanly.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.3.0".into(),
                    date: "2026-12-29".into(),
                    title: "Public website and configurable dashboard".into(),
                    items: vec![
                        "New website on port 28571.".into(),
                        "Admin dashboard with sessions and audit log.".into(),
                        "Everything configurable: copy, colors, commands, support, tickets and maintenance.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.2.0".into(),
                    date: "2026-12-29".into(),
                    title: "Support, tickets and richer commands".into(),
                    items: vec![
                        "/support command and private ticket threads.".into(),
                        "Support button on bot replies.".into(),
                        "Expanded support server and command categories.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.1.0".into(),
                    date: "2026-12-27".into(),
                    title: "First public release".into(),
                    items: vec![
                        "70 commands in seven categories.".into(),
                        "Interactive games, generated images and live lookups.".into(),
                        "SQLite persistence and scheduled reminders.".into(),
                    ],
                },
            ],
            cta_kicker: "THE NEXT CHAPTER".into(),
            cta_title: "Your server deserves *to feel in order.*".into(),
            cta_text: "Add All In One in under a minute, or open the dashboard to tune every detail of the site and the bot.".into(),
            cta_primary_label: "ADD ALL IN ONE".into(),
            cta_secondary_label: "OPEN DASHBOARD".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StatItem {
    pub key: String,
    pub label: String,
    pub note: String,
}

impl Default for StatItem {
    fn default() -> Self {
        Self {
            key: "commands_available".into(),
            label: "COMMANDS".into(),
            note: "ready to use".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct FeatureItem {
    pub tag: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct StepItem {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct FaqItem {
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ChangelogItem {
    pub version: String,
    pub date: String,
    pub title: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct CommandSettings {
    pub disabled: Vec<String>,
    pub about: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct VerificationSettings {
    pub enabled: bool,
    pub level: u8,
    pub role_id: String,
    pub channel_id: String,
    pub message: String,
}

impl Default for VerificationSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            level: 2,
            role_id: String::new(),
            channel_id: String::new(),
            message: "Welcome {user}! Complete the verification below to unlock **{server}**."
                .into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WelcomeSettings {
    pub enabled: bool,
    pub channel_id: String,
    pub message: String,
}

impl Default for WelcomeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            channel_id: String::new(),
            message: "Welcome {user} to **{server}**! You are member #{member_count}.".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TicketSettings {
    pub enabled: bool,
    pub staff_role_id: String,
    pub prefix: String,
    pub welcome: String,
    pub closed_message: String,
}

impl Default for TicketSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            staff_role_id: String::new(),
            prefix: "ticket-".into(),
            welcome: "Hi {username}, thanks for reaching out! Describe your issue with as much detail as you can — a member of the staff team will be with you soon.".into(),
            closed_message: "This ticket has been closed. If you need more help, open a new ticket.".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ServerConfig {
    pub disabled_commands: Vec<String>,
    pub command_about: HashMap<String, String>,
    pub verification: VerificationSettings,
    pub welcome: WelcomeSettings,
    pub tickets: TicketSettings,
}

impl ServerConfig {
    pub fn command_disabled(&self, name: &str) -> bool {
        self.disabled_commands
            .iter()
            .any(|command| command.eq_ignore_ascii_case(name))
    }

    pub fn merged_disabled(&self, site: &SiteConfig, name: &str) -> bool {
        site.command_disabled(name) || self.command_disabled(name)
    }

    pub fn merged_about(&self, site: &SiteConfig, name: &str, default: &str) -> String {
        self.command_about
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| site.command_about(name, default))
    }

    pub fn validate(&mut self) -> Result<(), String> {
        let valid: Vec<String> = crate::commands::all()
            .into_iter()
            .map(|spec| spec.name.to_lowercase())
            .collect();
        let mut disabled = Vec::new();
        for raw in &self.disabled_commands {
            let name = raw.trim().trim_start_matches('/').to_lowercase();
            if valid.iter().any(|item| item == &name) && !disabled.contains(&name) {
                disabled.push(name);
            }
        }
        self.disabled_commands = disabled;
        let mut about = HashMap::new();
        for (raw_name, raw_text) in std::mem::take(&mut self.command_about) {
            let name = raw_name.trim().trim_start_matches('/').to_lowercase();
            if !valid.iter().any(|item| item == &name) {
                continue;
            }
            let text = raw_text.trim();
            if text.is_empty() {
                continue;
            }
            check_len(text, 300, "server command description", false)?;
            about.insert(name, text.to_string());
        }
        self.command_about = about;
        self.verification.level = self.verification.level.clamp(1, 3);
        self.verification.role_id = self.verification.role_id.trim().to_string();
        self.verification.channel_id = self.verification.channel_id.trim().to_string();
        check_len(
            &self.verification.role_id,
            64,
            "verification.role_id",
            false,
        )?;
        check_len(
            &self.verification.channel_id,
            64,
            "verification.channel_id",
            false,
        )?;
        check_len(
            &self.verification.message,
            500,
            "verification.message",
            false,
        )?;
        self.welcome.channel_id = self.welcome.channel_id.trim().to_string();
        check_len(&self.welcome.channel_id, 64, "welcome.channel_id", false)?;
        check_len(&self.welcome.message, 500, "welcome.message", false)?;
        self.tickets.staff_role_id = self.tickets.staff_role_id.trim().to_string();
        check_len(
            &self.tickets.staff_role_id,
            64,
            "tickets.staff_role_id",
            false,
        )?;
        let prefix: String = self
            .tickets
            .prefix
            .trim()
            .to_lowercase()
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                    ch
                } else {
                    '-'
                }
            })
            .collect();
        let prefix = prefix.trim_matches('-').to_string();
        self.tickets.prefix = if prefix.is_empty() {
            "ticket-".to_string()
        } else if prefix.ends_with('-') {
            prefix
        } else {
            format!("{prefix}-")
        };
        check_len(&self.tickets.prefix, 32, "tickets.prefix", true)?;
        check_len(&self.tickets.welcome, 500, "tickets.welcome", false)?;
        check_len(
            &self.tickets.closed_message,
            500,
            "tickets.closed_message",
            false,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BotSettings {
    pub support_server_id: String,
    pub support_channel_id: String,
    pub support_role_id: String,
    pub support_invite: String,
    pub github_url: String,
    pub public_url: String,
    pub support_button_enabled: bool,
    pub tickets_enabled: bool,
    pub feedback_enabled: bool,
    pub support_card_text: String,
    pub support_channels_text: String,
    pub ticket_prefix: String,
    pub ticket_starter_text: String,
    pub ticket_welcome: String,
    pub ticket_closed_message: String,
    pub maintenance_mode: bool,
    pub maintenance_message: String,
    pub maintenance_allow_support: bool,
}

impl Default for BotSettings {
    fn default() -> Self {
        Self {
            support_server_id: "130667559715340288".into(),
            support_channel_id: "130819141861900288".into(),
            support_role_id: "130819197302210560".into(),
            support_invite: String::new(),
            github_url: "https://github.com/jersuxsss/all-in-one".into(),
            public_url: "https://jersuxstudios.podu.dev".into(),
            support_button_enabled: true,
            tickets_enabled: true,
            feedback_enabled: true,
            support_card_text: "Need help, found a bug or have an idea? Join the support server, open a ticket or browse the source code.".into(),
            support_channels_text: "#support · #bug-reports · #suggestions · #news · #faq".into(),
            ticket_prefix: "ticket-".into(),
            ticket_starter_text: "@{username} opened a support ticket. A member of Support Team will help you in the thread attached to this message.".into(),
            ticket_welcome: "Hi @{username}, thanks for reaching out! Describe your issue with as much detail as you can — the command you used, what you expected and what happened. A member of Support Team will be with you soon.".into(),
            ticket_closed_message: "This ticket has been closed. If you need more help, open a new ticket in #support.".into(),
            maintenance_mode: false,
            maintenance_message: "All In One is taking a short break for maintenance. Please try again in a few minutes.".into(),
            maintenance_allow_support: true,
        }
    }
}

fn trim_json(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(text) => *text = text.trim().to_string(),
        serde_json::Value::Array(items) => {
            for item in items {
                trim_json(item);
            }
        }
        serde_json::Value::Object(map) => {
            for item in map.values_mut() {
                trim_json(item);
            }
        }
        _ => {}
    }
}

fn clean_list(items: Vec<String>, max: usize) -> Vec<String> {
    items
        .into_iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .take(max)
        .collect()
}

fn clean_stats(items: Vec<StatItem>) -> Vec<StatItem> {
    items
        .into_iter()
        .filter(|item| !item.key.trim().is_empty() && !item.label.trim().is_empty())
        .take(8)
        .collect()
}

fn clean_features(items: Vec<FeatureItem>) -> Vec<FeatureItem> {
    items
        .into_iter()
        .filter(|item| !item.title.trim().is_empty())
        .take(12)
        .collect()
}

fn clean_steps(items: Vec<StepItem>) -> Vec<StepItem> {
    items
        .into_iter()
        .filter(|item| !item.title.trim().is_empty())
        .take(8)
        .collect()
}

fn clean_faq(items: Vec<FaqItem>) -> Vec<FaqItem> {
    items
        .into_iter()
        .filter(|item| !item.question.trim().is_empty() && !item.answer.trim().is_empty())
        .take(30)
        .collect()
}

fn clean_changelog(items: Vec<ChangelogItem>) -> Vec<ChangelogItem> {
    items
        .into_iter()
        .map(|mut item| {
            item.items = clean_list(item.items, 15);
            item
        })
        .filter(|item| !item.version.trim().is_empty() && !item.title.trim().is_empty())
        .take(20)
        .collect()
}

fn check_len(value: &str, max: usize, field: &str, required: bool) -> Result<(), String> {
    if required && value.trim().is_empty() {
        return Err(format!("{field} cannot be empty"));
    }
    if value.chars().count() > max {
        return Err(format!("{field} is too long (max {max} characters)"));
    }
    Ok(())
}

fn check_list_len<T>(items: &[T], max: usize, field: &str) -> Result<(), String> {
    if items.len() > max {
        return Err(format!("{field} has too many items (max {max})"));
    }
    Ok(())
}

fn is_http_url(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && !value.chars().any(|c| c.is_whitespace())
}

fn check_href(value: &str, field: &str) -> Result<(), String> {
    if value.is_empty() || value.starts_with('#') || value.starts_with('/') || is_http_url(value) {
        Ok(())
    } else {
        Err(format!(
            "{field} must be a #anchor, a /path or an http(s) URL"
        ))
    }
}

fn validate_color(value: &mut String, field: &str) -> Result<(), String> {
    let raw = value.trim();
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    let expanded = if hex.len() == 3 {
        hex.chars()
            .flat_map(|c| [c, c])
            .collect::<String>()
            .to_ascii_lowercase()
    } else {
        hex.to_ascii_lowercase()
    };
    if expanded.len() != 6 || !expanded.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("{field} must be a hex color like #d9a441"));
    }
    *value = format!("#{expanded}");
    Ok(())
}

fn validate_appearance(appearance: &mut Appearance) -> Result<(), String> {
    for (value, field) in [
        (&mut appearance.ink, "appearance.ink"),
        (&mut appearance.ink_2, "appearance.ink_2"),
        (&mut appearance.ink_3, "appearance.ink_3"),
        (&mut appearance.cream, "appearance.cream"),
        (&mut appearance.cream_2, "appearance.cream_2"),
        (&mut appearance.cream_3, "appearance.cream_3"),
        (&mut appearance.gold, "appearance.gold"),
        (&mut appearance.amber, "appearance.amber"),
        (&mut appearance.rust, "appearance.rust"),
        (&mut appearance.teal, "appearance.teal"),
        (&mut appearance.teal_deep, "appearance.teal_deep"),
        (&mut appearance.cobalt, "appearance.cobalt"),
    ] {
        validate_color(value, field)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let mut config = SiteConfig::default();
        assert!(config.validate().is_ok());
        assert_eq!(config.site.site_name, "All In One");
        assert_eq!(config.appearance.gold, DEFAULT_GOLD);
    }

    #[test]
    fn validation_normalizes_colors_and_commands() {
        let mut config = SiteConfig::default();
        config.appearance.gold = "#ABC".into();
        config.commands.disabled = vec!["PING".into(), "ping".into(), "nope".into()];
        config
            .commands
            .about
            .insert("PING".into(), "  Custom ping  ".into());
        config.commands.about.insert("nope".into(), "x".into());
        config.site.hero_line_1 = "  ALL IN  ".into();
        config.validate().unwrap();
        assert_eq!(config.appearance.gold, "#aabbcc");
        assert_eq!(config.commands.disabled, vec!["ping".to_string()]);
        assert_eq!(
            config.commands.about.get("ping").map(String::as_str),
            Some("Custom ping")
        );
        assert!(!config.commands.about.contains_key("nope"));
        assert_eq!(config.site.hero_line_1, "ALL IN");
        assert!(config.command_disabled("PING"));
        assert_eq!(config.command_about("ping", "default"), "Custom ping");
    }

    #[test]
    fn validation_rejects_bad_inputs() {
        let mut config = SiteConfig::default();
        config.appearance.teal = "not-a-color".into();
        assert!(config.validate().is_err());

        let mut config = SiteConfig::default();
        config.site.hero_primary_href = "javascript:alert(1)".into();
        assert!(config.validate().is_err());

        let mut config = SiteConfig::default();
        config.bot.support_server_id = "abc".into();
        assert!(config.validate().is_err());

        let mut config = SiteConfig::default();
        config.site.site_name = "".into();
        assert!(config.validate().is_err());
    }

    #[test]
    fn ticket_prefix_is_sanitized() {
        let mut config = SiteConfig::default();
        config.bot.ticket_prefix = "  help  desk ".into();
        config.validate().unwrap();
        assert_eq!(config.bot.ticket_prefix, "help-desk");
        config.bot.ticket_prefix = "   ".into();
        config.validate().unwrap();
        assert_eq!(config.bot.ticket_prefix, "ticket-");
    }

    #[test]
    fn server_config_validates_and_merges_with_global() {
        let mut site = SiteConfig::default();
        site.commands.disabled = vec!["ping".into()];
        site.commands
            .about
            .insert("help".into(), "Global help".into());
        let mut server = ServerConfig {
            disabled_commands: vec!["/TRIVIA".into(), "trivia".into(), "nope".into()],
            command_about: HashMap::from([
                ("help".into(), "Server help".into()),
                ("qr".into(), "Server QR".into()),
                ("bad".into(), "Ignored".into()),
                ("ping".into(), "   ".into()),
            ]),
            verification: VerificationSettings {
                enabled: true,
                level: 9,
                role_id: " 123 ".into(),
                channel_id: " 456 ".into(),
                message: "Verify {user}".into(),
            },
            welcome: WelcomeSettings {
                enabled: true,
                channel_id: " 789 ".into(),
                message: "Welcome {user}".into(),
            },
            tickets: TicketSettings {
                enabled: true,
                staff_role_id: " 42 ".into(),
                prefix: " Help Desk ".into(),
                welcome: "Hi {username}".into(),
                closed_message: "Closed".into(),
            },
        };
        server.validate().unwrap();
        assert_eq!(server.disabled_commands, vec!["trivia".to_string()]);
        assert_eq!(server.command_about.len(), 2);
        assert_eq!(server.verification.level, 3);
        assert_eq!(server.verification.role_id, "123");
        assert_eq!(server.verification.channel_id, "456");
        assert_eq!(server.welcome.channel_id, "789");
        assert_eq!(server.tickets.staff_role_id, "42");
        assert_eq!(server.tickets.prefix, "help-desk-");
        assert!(server.merged_disabled(&site, "ping"));
        assert!(server.merged_disabled(&site, "trivia"));
        assert!(!server.merged_disabled(&site, "help"));
        assert_eq!(
            server.merged_about(&site, "help", "Default help"),
            "Server help"
        );
        assert_eq!(
            server.merged_about(&site, "ping", "Default ping"),
            "Default ping"
        );
        assert_eq!(server.merged_about(&site, "qr", "Default QR"), "Server QR");
    }

    #[test]
    fn defaults_use_official_domain() {
        let config = SiteConfig::default();
        assert_eq!(config.bot.public_url, "https://jersuxstudios.podu.dev");
        assert!(config.site.meta_title.contains("One bot"));
    }

    #[test]
    fn serialized_defaults_avoid_legacy_notice_keyword() {
        let json = serde_json::to_string(&SiteConfig::default()).unwrap();
        assert!(!json.to_ascii_lowercase().contains("announce"));
        assert!(json.contains("\"notice_enabled\""));
        assert!(json.contains("\"notice_text\""));
    }

    #[test]
    fn legacy_config_migrates_and_keeps_bot_and_commands() {
        let legacy = r##"{"site":{"site_name":"Old Name","enabled":true},"appearance":{"gold":"#d9a441"},"content":{"announcement_enabled":true,"manifesto_title":"Viejo"},"commands":{"disabled":["ping"],"about":{"help":"Custom"}},"bot":{"support_server_id":"123","public_url":"https://example.com","support_channels_text":"#support · #announcements"}}"##;
        let mut migrated =
            SiteConfig::migrate_legacy(legacy).expect("legacy config should migrate");
        assert_eq!(migrated.schema_version, SCHEMA_VERSION);
        assert_eq!(migrated.site.site_name, "Old Name");
        assert_eq!(migrated.site.hero_line_1, "ONE BOT.");
        assert!(migrated.content.notice_enabled);
        assert!(
            migrated
                .content
                .manifesto_title
                .contains("Everything was too much")
        );
        assert_eq!(migrated.bot.support_server_id, "123");
        assert_eq!(migrated.bot.public_url, "https://example.com");
        assert_eq!(migrated.bot.support_channels_text, "#support · #news");
        assert_eq!(migrated.commands.disabled, vec!["ping".to_string()]);
        assert!(migrated.validate().is_ok());
        let current = serde_json::to_string(&SiteConfig::default()).unwrap();
        assert!(SiteConfig::migrate_legacy(&current).is_none());
    }

    #[test]
    fn stored_legacy_without_schema_version_is_migrated() {
        let legacy = r##"{"site":{"site_name":"All In One","enabled":true,"brand_sub":"ARCHIVO VIVO","hero_line_1":"ALL IN","meta_description":"El bot todo-en-uno"},"appearance":{"gold":"#d9a441","ink":"#0b0806"},"content":{"notice_text":"Nueva versión","manifesto_title":"Viejo"},"commands":{"disabled":["ping"],"about":{"help":"Custom"}},"bot":{"support_server_id":"123","public_url":"https://example.com","support_channels_text":"#support · #announcements"}}"##;
        let direct: SiteConfig = serde_json::from_str(legacy).unwrap();
        assert_eq!(direct.schema_version, SCHEMA_VERSION);
        assert_eq!(direct.site.brand_sub, "ARCHIVO VIVO");

        let mut migrated = SiteConfig::from_stored(legacy).expect("legacy config should migrate");
        assert_eq!(migrated.schema_version, SCHEMA_VERSION);
        assert_eq!(migrated.site.site_name, "All In One");
        assert!(migrated.site.enabled);
        assert_eq!(migrated.site.brand_sub, SiteInfo::default().brand_sub);
        assert_eq!(migrated.site.hero_line_1, "ONE BOT.");
        assert_eq!(migrated.appearance.gold, DEFAULT_GOLD);
        assert_eq!(migrated.content.notice_text, Content::default().notice_text);
        assert_eq!(migrated.bot.support_server_id, "123");
        assert_eq!(migrated.bot.public_url, "https://example.com");
        assert_eq!(migrated.bot.support_channels_text, "#support · #news");
        assert_eq!(migrated.commands.disabled, vec!["ping".to_string()]);
        assert!(migrated.validate().is_ok());

        let mut current = SiteConfig::default();
        current.site.site_name = "Custom Deck".into();
        current.appearance.gold = "#123456".into();
        let stored = serde_json::to_string(&current).unwrap();
        let loaded = SiteConfig::from_stored(&stored).expect("current config should load");
        assert_eq!(loaded.site.site_name, "Custom Deck");
        assert_eq!(loaded.appearance.gold, "#123456");
    }

    #[test]
    fn legacy_notice_keys_deserialize() {
        let legacy = r##"{"content":{"announcement_enabled":false,"announcement_text":"Hola","announcement_link_label":"Ver","announcement_link_href":"#changelog"}}"##;
        let config: SiteConfig = serde_json::from_str(legacy).unwrap();
        assert!(!config.content.notice_enabled);
        assert_eq!(config.content.notice_text, "Hola");
        assert_eq!(config.content.notice_link_label, "Ver");
        assert_eq!(config.content.notice_link_href, "#changelog");
    }
}
