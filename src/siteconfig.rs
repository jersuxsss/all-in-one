use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const DEFAULT_GOLD: &str = "#d9a441";
pub const DEFAULT_RUST: &str = "#c65a2e";
pub const DEFAULT_TEAL: &str = "#2f8f83";
pub const DEFAULT_INK: &str = "#0b0806";
pub const DEFAULT_CREAM: &str = "#f3efdc";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SiteConfig {
    pub site: SiteInfo,
    pub appearance: Appearance,
    pub content: Content,
    pub commands: CommandSettings,
    pub bot: BotSettings,
}

impl SiteConfig {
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
            brand_sub: "ARCHIVO VIVO".into(),
            meta_title: "All In One — Archivo vivo".into(),
            meta_description: "All In One: el bot todo-en-uno para Matador. 71 comandos, juegos en vivo, herramientas, productividad, imágenes y soporte humano. Un solo bot, todo en orden.".into(),
            hero_kicker: "ARCHIVO VIVO · 2026".into(),
            hero_line_1: "ALL IN".into(),
            hero_line_2: "ONE".into(),
            hero_hand: "todo en un solo bot…".into(),
            hero_eyebrow: "HERRAMIENTAS · JUEGOS · PRODUCTIVIDAD · SOPORTE".into(),
            hero_lede: "El bot que convierte cualquier servidor de Matador en tu lugar favorito: 71 comandos, juegos en vivo, recordatorios, imágenes y soporte humano.".into(),
            hero_primary_label: "EXPLORAR COMANDOS".into(),
            hero_primary_href: "#comandos".into(),
            hero_secondary_label: "ABRIR SOPORTE".into(),
            hero_secondary_href: "#soporte".into(),
            hero_invite_label: "AÑADIR AL SERVIDOR".into(),
            hero_badge: "TODO EN UNO · ALL IN ONE · MATADOR ·".into(),
            hero_badge_core: "AIO".into(),
            hero_image_caption: "ALL IN ONE · RETRATO OFICIAL".into(),
            hero_cover_caption: "AIO · 2026".into(),
            hero_scroll_label: "SCROLL".into(),
            hero_stats_line: "71 COMANDOS · 7 CATEGORÍAS · SOPORTE HUMANO · CÓDIGO ABIERTO".into(),
            ticker: vec![
                "71 COMANDOS".into(),
                "HERRAMIENTAS".into(),
                "JUEGOS EN VIVO".into(),
                "RECORDATORIOS".into(),
                "NOTAS Y TAREAS".into(),
                "IMÁGENES GENERADAS".into(),
                "SOPORTE HUMANO".into(),
                "CÓDIGO ABIERTO".into(),
            ],
            footer_note: "All In One · un solo bot para que tu servidor de Matador tenga de todo, sin ruido y con estilo.".into(),
            footer_credit: "Iker (jersuxs) · MIT".into(),
            offline_title: "Archivo en pausa".into(),
            offline_text: "El sitio está tomando un respiro. Volvemos enseguida; mientras tanto, All In One sigue disponible en Matador.".into(),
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
            ink_2: "#110c08".into(),
            ink_3: "#19120c".into(),
            cream: DEFAULT_CREAM.into(),
            cream_2: "#e8dfc6".into(),
            cream_3: "#d8c9a8".into(),
            gold: DEFAULT_GOLD.into(),
            amber: "#f0b35a".into(),
            rust: DEFAULT_RUST.into(),
            teal: DEFAULT_TEAL.into(),
            teal_deep: "#0e3b38".into(),
            cobalt: "#2f5bd0".into(),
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
            notice_text: "Nueva versión v0.3.1: web pública y dashboard de administración ya disponibles.".into(),
            notice_link_label: "VER REGISTRO".into(),
            notice_link_href: "#changelog".into(),
            manifesto_index: "01".into(),
            manifesto_label: "MANIFIESTO".into(),
            manifesto_meta: "TODO EN UNO → TU SERVIDOR".into(),
            manifesto_title: "Todo era demasiado. *Por eso* lo volvimos uno.".into(),
            manifesto_quote: "“Un solo bot, todas las herramientas.”".into(),
            manifesto_author: "— ALL IN ONE".into(),
            manifesto_body_1: "All In One nació de una idea simple: que un servidor de Matador no necesite diez bots distintos para estar vivo. Un solo lugar para calcular, convertir, jugar, recordar, crear imágenes, consultar el mundo y pedir ayuda cuando algo falla.".into(),
            manifesto_body_2: "No es una colección de comandos sueltos: es un archivo vivo. Cada respuesta está cuidada, cada juego guarda su memoria y cada sugerencia tiene un sitio donde ser escuchada. Y ahora también tiene casa propia en la web, con un dashboard desde el que todo se puede ajustar.".into(),
            manifesto_signature_title: "ARCHIVO VIVO".into(),
            manifesto_signature_note: "Actualizado en tiempo real desde el dashboard.".into(),
            manifesto_hand: "todo en un solo bot…".into(),
            gallery_captions: vec![
                "ALL IN ONE · RETRATO OFICIAL".into(),
                "ARCHIVO · TODO EN UNO".into(),
                "71 COMANDOS · 7 CATEGORÍAS".into(),
                "SOPORTE · PERSONAS PRIMERO".into(),
            ],
            manifesto_marquee: vec![
                "HERRAMIENTAS".into(),
                "JUEGOS".into(),
                "PRODUCTIVIDAD".into(),
                "TEXTO".into(),
                "CONSULTAS".into(),
                "IMÁGENES".into(),
                "SOPORTE".into(),
                "DIVERSIÓN".into(),
            ],
            stats: vec![
                StatItem {
                    key: "commands_available".into(),
                    label: "COMANDOS".into(),
                    note: "listos para usar".into(),
                },
                StatItem {
                    key: "servers".into(),
                    label: "SERVIDORES".into(),
                    note: "donde vive All In One".into(),
                },
                StatItem {
                    key: "interactions".into(),
                    label: "INTERACCIONES".into(),
                    note: "atendidas en vivo".into(),
                },
                StatItem {
                    key: "commands_run".into(),
                    label: "COMANDOS EJECUTADOS".into(),
                    note: "desde el primer arranque".into(),
                },
            ],
            commands_index: "02".into(),
            commands_label: "COMANDOS".into(),
            commands_meta: "71 COMANDOS · 7 CATEGORÍAS".into(),
            commands_title: "El arsenal completo. *Sin letra pequeña.*".into(),
            commands_desc: "Busca por nombre o filtra por categoría. Pulsa cualquier tarjeta para copiar el comando y pégalo en Matador.".into(),
            commands_placeholder: "Buscar comando, categoría o descripción…".into(),
            commands_empty: "No hay comandos que coincidan con tu búsqueda.".into(),
            features_index: "03".into(),
            features_label: "FUNCIONES".into(),
            features_meta: "DISEÑADO PARA SER USADO".into(),
            features_title: "Lo que pasa cuando *todo* encaja.".into(),
            features_desc: "Cada categoría está pensada para resolver algo concreto sin que tengas que salir de Matador.".into(),
            features_hand: "hecho para durar…".into(),
            features: vec![
                FeatureItem {
                    tag: "01 · HERRAMIENTAS".into(),
                    title: "Cálculos, texto y datos.".into(),
                    text: "Calculadora, conversores, hash, Base64, QR, colores, clima, divisas, Wikipedia y mucho más — resueltos en un comando.".into(),
                },
                FeatureItem {
                    tag: "02 · JUEGOS".into(),
                    title: "Partidas que enganchan.".into(),
                    text: "Trivia, tres en raya, blackjack, ahorcado, ruleta, piedra-papel-tijera y rankings persistentes para picarse en el servidor.".into(),
                },
                FeatureItem {
                    tag: "03 · PRODUCTIVIDAD".into(),
                    title: "Tu servidor, en orden.".into(),
                    text: "Recordatorios con snooze, listas de tareas y notas personales que sobreviven al reinicio.".into(),
                },
                FeatureItem {
                    tag: "04 · IMÁGENES".into(),
                    title: "Tarjetas hechas a medida.".into(),
                    text: "Perfiles, marcadores, citas, códigos QR, colores, carteles de buscado y logros generados al instante.".into(),
                },
                FeatureItem {
                    tag: "05 · SOPORTE".into(),
                    title: "Personas detrás del bot.".into(),
                    text: "Servidor de soporte, tickets privados y un equipo que lee cada sugerencia.".into(),
                },
                FeatureItem {
                    tag: "06 · CÓDIGO ABIERTO".into(),
                    title: "Transparente por diseño.".into(),
                    text: "Licencia MIT, código público en GitHub y una comunidad que ayuda a mejorarlo cada semana.".into(),
                },
            ],
            support_index: "04".into(),
            support_label: "SOPORTE".into(),
            support_meta: "PERSONAS, NO FORMULARIOS".into(),
            support_title: "Cuando algo falla, *aparecemos.*".into(),
            support_desc: "Un servidor de soporte con canales claros, guías fijadas y tickets privados para que nada se pierda.".into(),
            support_card_title: "All In One Support".into(),
            support_card_text: "¿Necesitas ayuda, encontraste un bug o tienes una idea? Entra al servidor de soporte, abre un ticket o curiosea el código.".into(),
            support_server_label: "SERVIDOR DE SOPORTE".into(),
            support_ticket_title: "¿Necesitas ayuda con algo concreto?".into(),
            support_ticket_text: "Desde #support puedes abrir un ticket privado. Se crea un hilo solo para ti y el equipo de soporte, con permisos a medida, para hablar con calma.".into(),
            support_steps: vec![
                StepItem {
                    title: "Entra al servidor".into(),
                    text: "Únete a All In One Support desde el botón de abajo.".into(),
                },
                StepItem {
                    title: "Abre un ticket".into(),
                    text: "Pulsa 🎫 Open a ticket en #support y se creará un hilo privado contigo y el equipo.".into(),
                },
                StepItem {
                    title: "Hablamos".into(),
                    text: "Cuéntanos qué pasó con el mayor detalle posible. Cuando se resuelva, cierra el ticket con un clic.".into(),
                },
            ],
            support_cta_label: "UNIRSE AL SOPORTE".into(),
            support_github_label: "VER CÓDIGO EN GITHUB".into(),
            faq_index: "05".into(),
            faq_label: "GUÍA".into(),
            faq_meta: "PREGUNTAS FRECUENTES".into(),
            faq_title: "Todo lo que querías saber. *Y más.*".into(),
            faq_desc: "Las respuestas rápidas a las dudas más habituales antes de escribirnos.".into(),
            faq_hand: "preguntas, respuestas…".into(),
            faq: vec![
                FaqItem {
                    question: "¿Qué es All In One?".into(),
                    answer: "Un bot para Matador que reúne herramientas, juegos, productividad, generación de imágenes, consultas en vivo y soporte en un solo sitio. Funciona con comandos de barra y controles interactivos.".into(),
                },
                FaqItem {
                    question: "¿Cómo lo añado a mi servidor?".into(),
                    answer: "Pulsa cualquier botón de «Añadir al servidor» en esta página, autoriza los permisos y elige el servidor. En segundos tendrás los 71 comandos disponibles.".into(),
                },
                FaqItem {
                    question: "¿Es gratis?".into(),
                    answer: "Sí. All In One es gratis y de código abierto bajo licencia MIT. No hay funciones de pago ni anuncios.".into(),
                },
                FaqItem {
                    question: "¿Cómo abro un ticket de soporte?".into(),
                    answer: "Entra al servidor de soporte, ve al canal #support y pulsa el botón «Open a ticket». Se abrirá un hilo privado para ti y el equipo. También puedes usar /support dentro del servidor.".into(),
                },
                FaqItem {
                    question: "¿Puedo pedir un comando o una mejora?".into(),
                    answer: "Claro. Usa el canal #suggestions del servidor de soporte o el botón Feedback dentro de /help. Leemos todas las ideas.".into(),
                },
                FaqItem {
                    question: "¿Qué datos guarda el bot?".into(),
                    answer: "Solo lo necesario para que las funciones persistentes funcionen: encuestas, recordatorios, tareas, notas y puntuaciones de juegos. No vende ni comparte datos con terceros.".into(),
                },
            ],
            changelog_index: "06".into(),
            changelog_label: "REGISTRO".into(),
            changelog_meta: "ÚLTIMAS VERSIONES".into(),
            changelog_title: "Cada versión deja *huella.*".into(),
            changelog_desc: "Un repaso breve a lo que ha cambiado últimamente. El historial completo vive en GitHub.".into(),
            changelog: vec![
                ChangelogItem {
                    version: "v0.3.0".into(),
                    date: "2026-12-29".into(),
                    title: "Web pública y dashboard configurable".into(),
                    items: vec![
                        "Nueva web editorial en el puerto 28571 siguiendo la identidad Archivo Vivo.".into(),
                        "Dashboard de administración con contraseña, sesiones y auditoría.".into(),
                        "Todo configurable: textos, apariencia, colores, comandos, soporte, tickets, mantenimiento y contenido.".into(),
                        "Los cambios del dashboard se aplican al bot y a la web en tiempo real.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.2.0".into(),
                    date: "2026-12-29".into(),
                    title: "Soporte, tickets y comandos más ricos".into(),
                    items: vec![
                        "Comando /support y sistema de tickets privados en hilos.".into(),
                        "Botón de soporte en todas las respuestas del bot.".into(),
                        "Servidor de soporte ampliado con comunidad, información, roles y guías.".into(),
                        "Cada categoría de comandos recibió más detalle, botones y opciones.".into(),
                    ],
                },
                ChangelogItem {
                    version: "v0.1.0".into(),
                    date: "2026-12-27".into(),
                    title: "Primera versión pública".into(),
                    items: vec![
                        "70 comandos en siete categorías.".into(),
                        "Juegos con botones, imágenes generadas y consultas en vivo.".into(),
                        "Persistencia SQLite y recordatorios programados.".into(),
                    ],
                },
            ],
            cta_kicker: "EL SIGUIENTE CAPÍTULO".into(),
            cta_title: "Tu servidor merece *estar en orden.*".into(),
            cta_text: "Añade All In One en menos de un minuto o entra al dashboard para ajustar cada detalle de su web y su comportamiento.".into(),
            cta_primary_label: "AÑADIR ALL IN ONE".into(),
            cta_secondary_label: "ABRIR EL DASHBOARD".into(),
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
            label: "COMANDOS".into(),
            note: "listos para usar".into(),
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
            public_url: "http://nl-ams01.altare.global:28571".into(),
            support_button_enabled: true,
            tickets_enabled: true,
            feedback_enabled: true,
            support_card_text: "Need help, found a bug or have an idea? Join the support server, open a ticket or browse the source code.".into(),
            support_channels_text: "#support · #bug-reports · #suggestions · #novedades · #faq".into(),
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
    fn serialized_defaults_avoid_legacy_notice_keyword() {
        let json = serde_json::to_string(&SiteConfig::default()).unwrap();
        assert!(!json.to_ascii_lowercase().contains("announce"));
        assert!(json.contains("\"notice_enabled\""));
        assert!(json.contains("\"notice_text\""));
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
