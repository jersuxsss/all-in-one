pub mod about;
pub mod achievement;
pub mod age;
pub mod base64;
pub mod binary;
pub mod blackjack;
pub mod bmi;
pub mod caesar;
pub mod calc;
pub mod card;
pub mod choose;
pub mod coinflip;
pub mod color;
pub mod convert;
pub mod countdown;
pub mod country;
pub mod crypto;
pub mod currency;
pub mod define;
pub mod earthquake;
pub mod eightball;
pub mod fact;
pub mod github;
pub mod guess;
pub mod hangman;
pub mod hash;
pub mod help;
pub mod invite;
pub mod ip;
pub mod joke;
pub mod leaderboard;
pub mod lorem;
pub mod members;
pub mod mock;
pub mod moon;
pub mod morse;
pub mod note;
pub mod password;
pub mod ping;
pub mod poll;
pub mod qr;
pub mod quote;
pub mod random;
pub mod rate;
pub mod recipe;
pub mod remind;
pub mod reminders;
pub mod riddle;
pub mod roles;
pub mod roll;
pub mod roman;
pub mod rps;
pub mod serverinfo;
pub mod ship;
pub mod slot;
pub mod stats;
pub mod support;
pub mod tictactoe;
pub mod time;
pub mod timestamp;
pub mod tip;
pub mod todo;
pub mod trivia;
pub mod userinfo;
pub mod uuid;
pub mod vaporwave;
pub mod verify;
pub mod wanted;
pub mod weather;
pub mod website;
pub mod wiki;
pub mod wouldyourather;
pub mod zodiac;

use crate::ctx::Ctx;
use crate::model::CommandOptionDef;
use crate::siteconfig::SiteConfig;
use crate::ui::{AMBER, BLUE, BRAND, GREEN, MessagePayload, PURPLE, TEAL, error_card};
use anyhow::Result;
use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;

pub type Handler = fn(Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Core,
    Tools,
    Interactive,
    QuickFun,
    Productivity,
    Text,
    Lookups,
}

impl Category {
    pub fn all() -> [Category; 7] {
        [
            Category::Core,
            Category::Tools,
            Category::Interactive,
            Category::QuickFun,
            Category::Productivity,
            Category::Text,
            Category::Lookups,
        ]
    }

    pub fn page(self) -> usize {
        match self {
            Category::Core => 0,
            Category::Tools => 1,
            Category::Interactive => 2,
            Category::QuickFun => 3,
            Category::Productivity => 4,
            Category::Text => 5,
            Category::Lookups => 6,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Category::Core => "Core",
            Category::Tools => "Tools",
            Category::Interactive => "Interactive",
            Category::QuickFun => "Quick Fun",
            Category::Productivity => "Productivity",
            Category::Text => "Text & Language",
            Category::Lookups => "Lookups",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Category::Core => {
                "Everything you need to know about All In One, the server and its people."
            }
            Category::Tools => {
                "Calculators, converters, generators and encoders for everyday tasks."
            }
            Category::Interactive => {
                "Games and live experiences with buttons, scores and leaderboards."
            }
            Category::QuickFun => {
                "One-shot fun: 8-ball, coins, jokes, quotes, ships, images and more."
            }
            Category::Productivity => "Reminders, to-dos and notes that stay with you.",
            Category::Text => "Ciphers, encoders and text transformers.",
            Category::Lookups => {
                "Live weather, encyclopedia, dictionary, currency, crypto, countries, GitHub, recipes, earthquakes and IP lookups."
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Core => "Core",
            Category::Tools => "Tools",
            Category::Interactive => "Interactive",
            Category::QuickFun => "Quick Fun",
            Category::Productivity => "Productivity",
            Category::Text => "Text & Language",
            Category::Lookups => "Lookups",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Category::Core => BLUE,
            Category::Tools => TEAL,
            Category::Interactive => PURPLE,
            Category::QuickFun => AMBER,
            Category::Productivity => GREEN,
            Category::Text => BRAND,
            Category::Lookups => BLUE,
        }
    }
}

pub struct CommandSpec {
    pub name: &'static str,
    pub about: &'static str,
    pub usage: &'static str,
    pub example: &'static str,
    pub category: Category,
    pub options: Vec<CommandOptionDef>,
    pub handler: Handler,
}

impl CommandSpec {
    pub fn registration(&self) -> Value {
        let mut obj = json!({
            "name": self.name,
            "about": self.about,
        });
        if !self.options.is_empty()
            && let Ok(options) = serde_json::to_value(&self.options)
        {
            obj["options"] = options;
        }
        obj
    }
}

pub fn all() -> Vec<CommandSpec> {
    vec![
        // Core
        help::spec(),
        ping::spec(),
        about::spec(),
        invite::spec(),
        support::spec(),
        support::panel_spec(),
        verify::spec(),
        website::spec(),
        stats::spec(),
        serverinfo::spec(),
        userinfo::spec(),
        card::spec(),
        roles::spec(),
        members::spec(),
        // Tools
        calc::spec(),
        time::spec(),
        timestamp::spec(),
        convert::spec(),
        color::spec(),
        qr::spec(),
        base64::spec(),
        hash::spec(),
        uuid::spec(),
        password::spec(),
        random::spec(),
        bmi::spec(),
        age::spec(),
        zodiac::spec(),
        tip::spec(),
        moon::spec(),
        // Interactive
        trivia::spec(),
        roll::spec(),
        poll::spec(),
        rps::spec(),
        leaderboard::spec(),
        countdown::spec(),
        hangman::spec(),
        tictactoe::spec(),
        blackjack::spec(),
        guess::spec(),
        slot::spec(),
        wouldyourather::spec(),
        // Quick fun
        eightball::spec(),
        coinflip::spec(),
        choose::spec(),
        ship::spec(),
        rate::spec(),
        joke::spec(),
        quote::spec(),
        fact::spec(),
        riddle::spec(),
        wanted::spec(),
        achievement::spec(),
        // Productivity
        remind::spec(),
        reminders::spec(),
        todo::spec(),
        note::spec(),
        // Text & language
        morse::spec(),
        roman::spec(),
        binary::spec(),
        caesar::spec(),
        mock::spec(),
        vaporwave::spec(),
        lorem::spec(),
        // Lookups
        weather::spec(),
        wiki::spec(),
        define::spec(),
        currency::spec(),
        crypto::spec(),
        country::spec(),
        github::spec(),
        recipe::spec(),
        earthquake::spec(),
        ip::spec(),
    ]
}

pub fn find(name: &str) -> Option<CommandSpec> {
    all()
        .into_iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
}

pub fn registrations_with(site: &SiteConfig) -> Vec<Value> {
    all()
        .iter()
        .filter(|c| !site.command_disabled(c.name))
        .map(|c| {
            let mut reg = c.registration();
            let about = site.command_about(c.name, c.about);
            if about != c.about {
                reg["about"] = Value::String(about);
            }
            reg
        })
        .collect()
}

pub async fn dispatch_component(ctx: Ctx) -> Result<()> {
    let name = ctx.interaction.name.clone();
    let prefix = name.split(':').next().unwrap_or("");
    match prefix {
        "help" => help::on_component(ctx).await,
        "ping" => ping::on_component(ctx).await,
        "poll" => poll::on_component(ctx).await,
        "remind" => remind::on_component(ctx).await,
        "reminders" => reminders::on_component(ctx).await,
        "todo" => todo::on_component(ctx).await,
        "trivia" => trivia::on_component(ctx).await,
        "serverinfo" => serverinfo::on_component(ctx).await,
        "userinfo" => userinfo::on_component(ctx).await,
        "rps" => rps::on_component(ctx).await,
        "leaderboard" => leaderboard::on_component(ctx).await,
        "joke" => joke::on_component(ctx).await,
        "quote" => quote::on_component(ctx).await,
        "note" => note::on_component(ctx).await,
        "stats" => stats::on_component(ctx).await,
        "roles" => roles::on_component(ctx).await,
        "members" => members::on_component(ctx).await,
        "time" => time::on_component(ctx).await,
        "card" => card::on_component(ctx).await,
        "color" => color::on_component(ctx).await,
        "hangman" => hangman::on_component(ctx).await,
        "tictactoe" => tictactoe::on_component(ctx).await,
        "ttt" => tictactoe::on_component(ctx).await,
        "blackjack" => blackjack::on_component(ctx).await,
        "bj" => blackjack::on_component(ctx).await,
        "guess" => guess::on_component(ctx).await,
        "slot" => slot::on_component(ctx).await,
        "wyr" => wouldyourather::on_component(ctx).await,
        "fact" => fact::on_component(ctx).await,
        "riddle" => riddle::on_component(ctx).await,
        "lorem" => lorem::on_component(ctx).await,
        "wanted" => wanted::on_component(ctx).await,
        "8ball" => eightball::on_component(ctx).await,
        "coinflip" => coinflip::on_component(ctx).await,
        "choose" => choose::on_component(ctx).await,
        "rate" => rate::on_component(ctx).await,
        "roll" => roll::on_component(ctx).await,
        "ship" => ship::on_component(ctx).await,
        "countdown" => countdown::on_component(ctx).await,
        "timestamp" => timestamp::on_component(ctx).await,
        "uuid" => uuid::on_component(ctx).await,
        "random" => random::on_component(ctx).await,
        "password" => password::on_component(ctx).await,
        "weather" => weather::on_component(ctx).await,
        "wiki" => wiki::on_component(ctx).await,
        "define" => define::on_component(ctx).await,
        "calc" => calc::on_component(ctx).await,
        "convert" => convert::on_component(ctx).await,
        "base64" => base64::on_component(ctx).await,
        "bmi" => bmi::on_component(ctx).await,
        "zodiac" => zodiac::on_component(ctx).await,
        "tip" => tip::on_component(ctx).await,
        "moon" => moon::on_component(ctx).await,
        "morse" => morse::on_component(ctx).await,
        "roman" => roman::on_component(ctx).await,
        "binary" => binary::on_component(ctx).await,
        "caesar" => caesar::on_component(ctx).await,
        "currency" => currency::on_component(ctx).await,
        "crypto" => crypto::on_component(ctx).await,
        "country" => country::on_component(ctx).await,
        "github" => github::on_component(ctx).await,
        "recipe" => recipe::on_component(ctx).await,
        "earthquake" => earthquake::on_component(ctx).await,
        "ticket" => support::on_component(ctx).await,
        "verify" => crate::systems::on_verify_component(ctx).await,
        _ => {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "This control is no longer active",
                "Run /help to see everything All In One can do.",
            )))
            .await?;
            Ok(())
        }
    }
}

pub async fn dispatch_form(ctx: Ctx) -> Result<()> {
    if ctx.interaction.name.starts_with("verify:") {
        return crate::systems::on_verify_form(ctx).await;
    }
    match ctx.interaction.name.as_str() {
        "feedback" => help::on_feedback(ctx).await,
        "todo_add" => todo::on_form(ctx).await,
        "note_add" => note::on_form(ctx).await,
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registers_expected_command_count_without_duplicates() {
        let specs = all();
        assert_eq!(specs.len(), 74);
        let names: HashSet<String> = specs.iter().map(|spec| spec.name.to_string()).collect();
        assert_eq!(names.len(), specs.len());
        for expected in ["website", "verify", "ticketpanel"] {
            assert!(names.contains(expected), "missing command {expected}");
        }
    }
}
