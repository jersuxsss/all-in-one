use crate::commands::{Category, CommandSpec};
use crate::ctx::Ctx;
use crate::model::{Button, Card, CommandOptionDef};
use crate::store::TriviaSession;
use crate::ui::{BLUE, BRAND, GREEN, MessagePayload, PURPLE, RED, error_card};
use crate::util::truncate;
use anyhow::Result;
use chrono::Utc;
use rand::seq::IndexedRandom;
use std::future::Future;
use std::pin::Pin;

pub struct Question {
    pub category: &'static str,
    pub q: &'static str,
    pub answers: [&'static str; 4],
    pub correct: usize,
}

pub const QUESTIONS: &[Question] = &[
    Question {
        category: "Science",
        q: "What is the chemical symbol for gold?",
        answers: ["Au", "Ag", "Gd", "Go"],
        correct: 0,
    },
    Question {
        category: "Science",
        q: "Which planet is known as the Red Planet?",
        answers: ["Venus", "Mars", "Jupiter", "Mercury"],
        correct: 1,
    },
    Question {
        category: "Science",
        q: "Which gas do plants absorb from the air?",
        answers: ["Oxygen", "Nitrogen", "Carbon dioxide", "Hydrogen"],
        correct: 2,
    },
    Question {
        category: "Science",
        q: "What is the hardest natural substance on Earth?",
        answers: ["Iron", "Quartz", "Diamond", "Granite"],
        correct: 2,
    },
    Question {
        category: "Science",
        q: "How many bones are in the adult human body?",
        answers: ["186", "206", "226", "246"],
        correct: 1,
    },
    Question {
        category: "History",
        q: "In which year did World War II end?",
        answers: ["1943", "1944", "1945", "1946"],
        correct: 2,
    },
    Question {
        category: "History",
        q: "Who was the first person to walk on the Moon?",
        answers: [
            "Buzz Aldrin",
            "Yuri Gagarin",
            "Neil Armstrong",
            "Michael Collins",
        ],
        correct: 2,
    },
    Question {
        category: "History",
        q: "Which ancient civilization built the pyramids of Giza?",
        answers: ["Romans", "Greeks", "Egyptians", "Persians"],
        correct: 2,
    },
    Question {
        category: "History",
        q: "Who painted the Mona Lisa?",
        answers: [
            "Michelangelo",
            "Raphael",
            "Leonardo da Vinci",
            "Vincent van Gogh",
        ],
        correct: 2,
    },
    Question {
        category: "History",
        q: "In which year did the Berlin Wall fall?",
        answers: ["1987", "1989", "1991", "1993"],
        correct: 1,
    },
    Question {
        category: "Geography",
        q: "What is the capital of Australia?",
        answers: ["Sydney", "Melbourne", "Canberra", "Perth"],
        correct: 2,
    },
    Question {
        category: "Geography",
        q: "Which is the largest ocean on Earth?",
        answers: ["Atlantic", "Indian", "Arctic", "Pacific"],
        correct: 3,
    },
    Question {
        category: "Geography",
        q: "Mount Everest lies on the border of Nepal and which country?",
        answers: ["India", "Bhutan", "China", "Pakistan"],
        correct: 2,
    },
    Question {
        category: "Geography",
        q: "What is the capital of Canada?",
        answers: ["Toronto", "Vancouver", "Montreal", "Ottawa"],
        correct: 3,
    },
    Question {
        category: "Geography",
        q: "Which is the largest hot desert in the world?",
        answers: ["Gobi", "Kalahari", "Sahara", "Mojave"],
        correct: 2,
    },
    Question {
        category: "Technology",
        q: "What does CPU stand for?",
        answers: [
            "Central Processing Unit",
            "Computer Personal Unit",
            "Central Program Utility",
            "Core Processing Unit",
        ],
        correct: 0,
    },
    Question {
        category: "Technology",
        q: "Which organization created the Rust programming language?",
        answers: ["Google", "Mozilla", "Microsoft", "Apple"],
        correct: 1,
    },
    Question {
        category: "Technology",
        q: "What does HTTP stand for?",
        answers: [
            "HyperText Transfer Protocol",
            "High Transfer Text Protocol",
            "Hyperlink Text Transport Process",
            "Host Transfer Protocol",
        ],
        correct: 0,
    },
    Question {
        category: "Technology",
        q: "In binary, what is the decimal number 10?",
        answers: ["1001", "1010", "1100", "1110"],
        correct: 1,
    },
    Question {
        category: "Technology",
        q: "Who is considered the first computer programmer?",
        answers: [
            "Ada Lovelace",
            "Alan Turing",
            "Grace Hopper",
            "Charles Babbage",
        ],
        correct: 0,
    },
    Question {
        category: "Movies",
        q: "Which movie features the line \"May the Force be with you\"?",
        answers: ["Star Trek", "Star Wars", "Dune", "The Matrix"],
        correct: 1,
    },
    Question {
        category: "Movies",
        q: "Who directed the movie Inception?",
        answers: [
            "Steven Spielberg",
            "Christopher Nolan",
            "James Cameron",
            "Denis Villeneuve",
        ],
        correct: 1,
    },
    Question {
        category: "Movies",
        q: "Which animated film features a lion cub named Simba?",
        answers: ["Tarzan", "The Lion King", "Madagascar", "Ice Age"],
        correct: 1,
    },
    Question {
        category: "Movies",
        q: "Which film series features Captain Jack Sparrow?",
        answers: [
            "Pirates of the Caribbean",
            "Harry Potter",
            "Indiana Jones",
            "Jurassic Park",
        ],
        correct: 0,
    },
    Question {
        category: "Movies",
        q: "Which movie studio created Toy Story?",
        answers: ["DreamWorks", "Pixar", "Disney Animation", "Illumination"],
        correct: 1,
    },
    Question {
        category: "Music",
        q: "Which instrument has 88 keys?",
        answers: ["Guitar", "Piano", "Violin", "Flute"],
        correct: 1,
    },
    Question {
        category: "Music",
        q: "Who is known as the \"King of Pop\"?",
        answers: [
            "Elvis Presley",
            "Michael Jackson",
            "Prince",
            "Freddie Mercury",
        ],
        correct: 1,
    },
    Question {
        category: "Music",
        q: "How many strings does a standard guitar have?",
        answers: ["4", "5", "6", "7"],
        correct: 2,
    },
    Question {
        category: "Music",
        q: "Which band released the album \"Abbey Road\"?",
        answers: ["The Rolling Stones", "The Beatles", "Pink Floyd", "Queen"],
        correct: 1,
    },
    Question {
        category: "Music",
        q: "What does BPM stand for in music?",
        answers: [
            "Beats Per Minute",
            "Bass Per Measure",
            "Beat Pattern Music",
            "Basic Pitch Mode",
        ],
        correct: 0,
    },
    Question {
        category: "Sports",
        q: "How many players from one soccer team are on the field?",
        answers: ["9", "10", "11", "12"],
        correct: 2,
    },
    Question {
        category: "Sports",
        q: "In which sport would you perform a slam dunk?",
        answers: ["Tennis", "Basketball", "Golf", "Volleyball"],
        correct: 1,
    },
    Question {
        category: "Sports",
        q: "How often are the Summer Olympic Games held?",
        answers: [
            "Every 2 years",
            "Every 3 years",
            "Every 4 years",
            "Every 5 years",
        ],
        correct: 2,
    },
    Question {
        category: "Sports",
        q: "Which country has won the most FIFA World Cups?",
        answers: ["Germany", "Italy", "Brazil", "Argentina"],
        correct: 2,
    },
    Question {
        category: "Sports",
        q: "What color card sends a soccer player off the field?",
        answers: ["Yellow", "Red", "Blue", "Black"],
        correct: 1,
    },
    Question {
        category: "Food",
        q: "What is the main ingredient in guacamole?",
        answers: ["Tomato", "Avocado", "Pepper", "Cucumber"],
        correct: 1,
    },
    Question {
        category: "Food",
        q: "Which country is the origin of sushi?",
        answers: ["China", "Korea", "Japan", "Thailand"],
        correct: 2,
    },
    Question {
        category: "Food",
        q: "Which spice is the most expensive in the world by weight?",
        answers: ["Vanilla", "Saffron", "Cardamom", "Cinnamon"],
        correct: 1,
    },
    Question {
        category: "Food",
        q: "What is the main ingredient in hummus?",
        answers: ["Lentils", "Chickpeas", "Beans", "Peas"],
        correct: 1,
    },
    Question {
        category: "Food",
        q: "Which fruit is known for having its seeds on the outside?",
        answers: ["Blueberry", "Strawberry", "Raspberry", "Blackberry"],
        correct: 1,
    },
    Question {
        category: "Nature",
        q: "What is the largest animal on Earth?",
        answers: ["African elephant", "Blue whale", "Giraffe", "Whale shark"],
        correct: 1,
    },
    Question {
        category: "Nature",
        q: "How many legs does a spider have?",
        answers: ["6", "8", "10", "12"],
        correct: 1,
    },
    Question {
        category: "Nature",
        q: "What is the fastest land animal?",
        answers: ["Lion", "Cheetah", "Horse", "Greyhound"],
        correct: 1,
    },
    Question {
        category: "Nature",
        q: "Which bird is known for mimicking human speech?",
        answers: ["Parrot", "Eagle", "Owl", "Penguin"],
        correct: 0,
    },
    Question {
        category: "Nature",
        q: "What do bees produce?",
        answers: ["Silk", "Honey", "Milk", "Wool"],
        correct: 1,
    },
    Question {
        category: "Space",
        q: "Which planet is closest to the Sun?",
        answers: ["Venus", "Mercury", "Earth", "Mars"],
        correct: 1,
    },
    Question {
        category: "Space",
        q: "What is the name of our galaxy?",
        answers: ["Andromeda", "Milky Way", "Sombrero", "Triangulum"],
        correct: 1,
    },
    Question {
        category: "Space",
        q: "Who was the first human in space?",
        answers: [
            "Neil Armstrong",
            "Yuri Gagarin",
            "Alan Shepard",
            "John Glenn",
        ],
        correct: 1,
    },
    Question {
        category: "Space",
        q: "How many planets are in our solar system?",
        answers: ["7", "8", "9", "10"],
        correct: 1,
    },
    Question {
        category: "Space",
        q: "What is the largest planet in our solar system?",
        answers: ["Saturn", "Jupiter", "Neptune", "Uranus"],
        correct: 1,
    },
];

pub const TOPICS: &[&str] = &[
    "random",
    "science",
    "history",
    "geography",
    "technology",
    "movies",
    "music",
    "sports",
    "food",
    "nature",
    "space",
];

pub fn spec() -> CommandSpec {
    CommandSpec {
        name: "trivia",
        about: "Play a quick interactive trivia game and build a streak",
        usage: "/trivia [topic:<random|science|history|...>]",
        example: "/trivia topic:space",
        category: Category::Interactive,
        options: vec![
            CommandOptionDef::text("topic", "Pick a category, or leave it on random", false)
                .with_choices(TOPICS),
        ],
        handler,
    }
}

fn pick_question(topic: &str, exclude: Option<usize>) -> usize {
    let topic = topic.to_lowercase();
    let mut candidates: Vec<usize> = QUESTIONS
        .iter()
        .enumerate()
        .filter(|(_, q)| topic == "random" || q.category.eq_ignore_ascii_case(&topic))
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        candidates = (0..QUESTIONS.len()).collect();
    }
    let mut rng = rand::rng();
    for _ in 0..8 {
        if let Some(idx) = candidates.choose(&mut rng)
            && (Some(*idx) != exclude || candidates.len() == 1)
        {
            return *idx;
        }
    }
    candidates[0]
}

fn question_payload(session: &TriviaSession) -> MessagePayload {
    let q = &QUESTIONS[session.question_idx];
    let answered = session.asked.saturating_sub(1);
    let accuracy = (session.score * 100).checked_div(answered).unwrap_or(0);
    let card = Card::new(format!("🧠 Trivia · {}", q.category))
        .text(q.q)
        .color(PURPLE)
        .field("Score", format!("{} correct", session.score))
        .field("Question", session.asked.to_string())
        .field("Streak", session.streak.to_string())
        .field("Best streak", session.best_streak.to_string())
        .field(
            "Topic",
            if session.topic.is_empty() {
                "random".to_string()
            } else {
                session.topic.clone()
            },
        )
        .field(
            "Accuracy",
            if answered > 0 {
                format!("{accuracy}%")
            } else {
                "—".to_string()
            },
        )
        .footer("All In One · trivia · pick an answer");
    let letters = ["A", "B", "C", "D"];
    let mut buttons: Vec<Button> = q
        .answers
        .iter()
        .enumerate()
        .map(|(i, answer)| {
            Button::action(
                format!("trivia:answer:{i}"),
                format!("{} · {}", letters[i], truncate(answer, 36)),
            )
        })
        .collect();
    buttons.push(Button::action("trivia:end", "🏁 End game"));
    buttons.push(Button::action("leaderboard:trivia", "🏆 Leaderboard"));
    buttons.push(Button::action("help:page:2", "ℹ️ Help"));
    MessagePayload::new().card(card).buttons(buttons)
}

fn result_payload(session: &TriviaSession, chosen: usize) -> MessagePayload {
    let q = &QUESTIONS[session.question_idx];
    let correct = chosen == q.correct;
    let result = if correct {
        "✅ Correct!".to_string()
    } else {
        format!("❌ Not quite — the answer was {}.", q.answers[q.correct])
    };
    let card = Card::new(format!("🧠 Trivia · {}", q.category))
        .text(q.q)
        .color(if correct { GREEN } else { RED })
        .field("Result", result)
        .field("Score", format!("{} correct", session.score))
        .field("Streak", session.streak.to_string())
        .field("Best streak", session.best_streak.to_string())
        .footer("All In One · trivia");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("trivia:next", "➡️ Next question"),
        Button::action("trivia:end", "🏁 End game"),
        Button::action("leaderboard:trivia", "🏆 Leaderboard"),
        Button::action("trivia:stats", "📊 My stats"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn final_payload(session: &TriviaSession) -> MessagePayload {
    let accuracy = (session.score * 100)
        .checked_div(session.asked)
        .unwrap_or(0);
    let card = Card::new("🏁 Trivia results")
        .text(format!(
            "You answered {} of {} correctly ({}%).",
            session.score, session.asked, accuracy
        ))
        .color(BRAND)
        .field("Score", format!("{} / {}", session.score, session.asked))
        .field("Accuracy", format!("{accuracy}%"))
        .field("Best streak", session.best_streak.to_string())
        .field(
            "Topic",
            if session.topic.is_empty() {
                "random".to_string()
            } else {
                session.topic.clone()
            },
        )
        .footer("All In One · trivia");
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("trivia:new", "🔁 Play again"),
        Button::action("leaderboard:trivia", "🏆 Leaderboard"),
        Button::action("trivia:stats", "📊 My stats"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

async fn stats_payload(ctx: &Ctx) -> MessagePayload {
    let score = ctx
        .bot
        .db
        .get_trivia_score(&ctx.user.id)
        .await
        .ok()
        .flatten();
    let card = match score {
        Some(score) => {
            let accuracy = if score.total_asked > 0 {
                (score.total_correct * 100) / score.total_asked
            } else {
                0
            };
            Card::new("📊 Your Trivia Stats")
                .text("Here's how you've done in trivia so far.")
                .color(BLUE)
                .field("Best score", score.best_score.to_string())
                .field("Best streak", score.best_streak.to_string())
                .field("Games played", score.games_played.to_string())
                .field(
                    "Questions",
                    format!("{} correct of {}", score.total_correct, score.total_asked),
                )
                .field("Accuracy", format!("{accuracy}%"))
                .footer("All In One · trivia")
        }
        None => Card::new("📊 Your Trivia Stats")
            .text("You haven't finished a trivia game yet — let's change that!")
            .color(BLUE)
            .field("Best score", "—")
            .field("Games played", "0")
            .footer("All In One · trivia"),
    };
    MessagePayload::new().card(card).buttons(vec![
        Button::primary("trivia:start", "🧠 Play trivia"),
        Button::action("leaderboard:trivia", "🏆 Leaderboard"),
        Button::action("help:page:2", "ℹ️ Help"),
    ])
}

fn new_session(user_id: &str, topic: &str) -> TriviaSession {
    let idx = pick_question(topic, None);
    TriviaSession {
        user_id: user_id.to_string(),
        question_idx: idx,
        score: 0,
        streak: 0,
        best_streak: 0,
        asked: 1,
        answered: false,
        finished: false,
        recorded: false,
        topic: topic.to_lowercase(),
        started_at: Utc::now().timestamp(),
    }
}

async fn record_if_needed(ctx: &Ctx, session: &mut TriviaSession) {
    if !session.recorded && session.asked > 0 {
        let _ = ctx
            .bot
            .db
            .record_trivia_game(
                &ctx.user.id,
                &ctx.user.handle(),
                session.score,
                session.asked,
                session.best_streak,
                Utc::now().timestamp(),
            )
            .await;
        session.recorded = true;
    }
}

pub fn handler(ctx: Ctx) -> Pin<Box<dyn Future<Output = Result<()>> + Send>> {
    Box::pin(async move {
        if ctx.user.id.is_empty() {
            ctx.reply_private(MessagePayload::new().card(error_card(
                "I couldn't identify your account",
                "Please try the command again.",
            )))
            .await?;
            return Ok(());
        }
        let topic = ctx
            .arg_str("topic")
            .unwrap_or_else(|| "random".to_string())
            .to_lowercase();
        let topic = if TOPICS.contains(&topic.as_str()) {
            topic
        } else {
            "random".to_string()
        };
        if let Some(mut existing) = ctx.bot.db.get_trivia_session(&ctx.user.id).await? {
            record_if_needed(&ctx, &mut existing).await;
            let _ = ctx.bot.db.save_trivia_session(&existing).await;
        }
        let session = new_session(&ctx.user.id, &topic);
        ctx.bot.db.save_trivia_session(&session).await?;
        ctx.reply(question_payload(&session)).await?;
        Ok(())
    })
}

pub async fn on_component(ctx: Ctx) -> Result<()> {
    if ctx.user.id.is_empty() {
        return Ok(());
    }
    let parts: Vec<&str> = ctx.interaction.name.split(':').collect();
    let action = parts.get(1).copied().unwrap_or("");
    if action == "start" {
        let session = new_session(&ctx.user.id, "random");
        ctx.bot.db.save_trivia_session(&session).await?;
        ctx.update(question_payload(&session)).await?;
        return Ok(());
    }
    if action == "stats" {
        ctx.update(stats_payload(&ctx).await).await?;
        return Ok(());
    }
    let session = ctx.bot.db.get_trivia_session(&ctx.user.id).await?;
    let Some(mut session) = session else {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "No active trivia game",
            "Start one with /trivia — it only takes a second.",
        )))
        .await?;
        return Ok(());
    };
    if session.finished && action != "new" {
        ctx.reply_private(MessagePayload::new().card(error_card(
            "That game is over",
            "Start a fresh one with /trivia.",
        )))
        .await?;
        return Ok(());
    }
    match action {
        "answer" => {
            let chosen: usize = match parts.get(2).and_then(|p| p.parse().ok()) {
                Some(idx) if idx < 4 => idx,
                _ => return Ok(()),
            };
            if session.answered {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Already answered",
                    "Hit Next question to keep going.",
                )))
                .await?;
                return Ok(());
            }
            let q = &QUESTIONS[session.question_idx];
            if chosen == q.correct {
                session.score += 1;
                session.streak += 1;
                session.best_streak = session.best_streak.max(session.streak);
            } else {
                session.streak = 0;
            }
            session.answered = true;
            ctx.bot.db.save_trivia_session(&session).await?;
            let _ = ctx.bot.db.bump_stat("trivia_answered", 1).await;
            ctx.update(result_payload(&session, chosen)).await?;
        }
        "next" => {
            if !session.answered {
                ctx.reply_private(MessagePayload::new().card(error_card(
                    "Answer first",
                    "Pick one of the options before moving on.",
                )))
                .await?;
                return Ok(());
            }
            let next = pick_question(&session.topic, Some(session.question_idx));
            session.question_idx = next;
            session.answered = false;
            session.asked += 1;
            ctx.bot.db.save_trivia_session(&session).await?;
            ctx.update(question_payload(&session)).await?;
        }
        "end" => {
            record_if_needed(&ctx, &mut session).await;
            session.finished = true;
            ctx.bot.db.save_trivia_session(&session).await?;
            ctx.update(final_payload(&session)).await?;
        }
        "new" => {
            record_if_needed(&ctx, &mut session).await;
            let topic = if session.topic.is_empty() {
                "random".to_string()
            } else {
                session.topic.clone()
            };
            let fresh = new_session(&ctx.user.id, &topic);
            ctx.bot.db.save_trivia_session(&fresh).await?;
            ctx.update(question_payload(&fresh)).await?;
        }
        _ => {}
    }
    Ok(())
}
