use crate::bot::Bot;
use anyhow::{Context, Result, anyhow};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

pub async fn run(bot: Arc<Bot>) {
    let mut backoff = Duration::from_secs(1);
    loop {
        let result = connect_once(&bot).await;
        {
            let mut gw = bot.gateway.write().await;
            gw.connected = false;
            gw.reconnects += 1;
        }
        match result {
            Ok(had_ready) => {
                if had_ready {
                    backoff = Duration::from_secs(1);
                }
            }
            Err(err) => {
                tracing::warn!("gateway error: {err:#}");
            }
        }
        let jitter = rand::thread_rng().gen_range(0..=400);
        let wait = backoff + Duration::from_millis(jitter);
        tracing::info!("reconnecting to gateway in {:.1}s", wait.as_secs_f64());
        tokio::time::sleep(wait).await;
        backoff = (backoff * 2).min(Duration::from_secs(60));
    }
}

async fn connect_once(bot: &Arc<Bot>) -> Result<bool> {
    let url = bot.config.ws_url();
    let mut request = url
        .as_str()
        .into_client_request()
        .context("invalid gateway URL")?;
    let auth = HeaderValue::from_str(&format!("Bot {}", bot.config.token))
        .context("invalid MATADOR_TOKEN header value")?;
    request.headers_mut().insert("Authorization", auth);

    let (ws, response) = tokio_tungstenite::connect_async(request)
        .await
        .with_context(|| format!("could not connect to {url}"))?;
    tracing::info!("gateway connected (HTTP {})", response.status().as_u16());
    let (mut write, mut read) = ws.split();
    let mut had_ready = false;
    let mut last_frame = Instant::now();
    let mut ticker = tokio::time::interval(Duration::from_secs(20));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                if last_frame.elapsed() > Duration::from_secs(90) {
                    tracing::warn!("gateway silent for {:.0}s; reconnecting", last_frame.elapsed().as_secs_f64());
                    let _ = write.send(Message::Close(None)).await;
                    break;
                }
                let _ = write.send(Message::Ping(Default::default())).await;
            }
            frame = read.next() => {
                match frame {
                    Some(Ok(Message::Text(text))) => {
                        last_frame = Instant::now();
                        bot.gateway.write().await.last_frame_at = Some(Instant::now());
                        let value: Value = match serde_json::from_str(text.as_str()) {
                            Ok(value) => value,
                            Err(err) => {
                                tracing::warn!("invalid gateway JSON: {err}");
                                continue;
                            }
                        };
                        let t = value.get("t").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let d = value.get("d").cloned().unwrap_or(Value::Null);
                        if t == "READY" {
                            had_ready = true;
                            if let Err(err) = bot.on_ready(&d).await {
                                tracing::warn!("READY handling failed: {err:#}");
                            }
                        } else {
                            bot.gateway.write().await.last_event_at = Some(Instant::now());
                            let bot = bot.clone();
                            tokio::spawn(async move {
                                if let Err(err) = bot.handle_event(&t, d).await {
                                    tracing::warn!("event {t} failed: {err:#}");
                                }
                            });
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        last_frame = Instant::now();
                        let _ = write.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Pong(_))) => {
                        last_frame = Instant::now();
                    }
                    Some(Ok(Message::Close(frame))) => {
                        tracing::info!("gateway closed: {frame:?}");
                        break;
                    }
                    Some(Ok(Message::Binary(_))) | Some(Ok(Message::Frame(_))) => {
                        last_frame = Instant::now();
                    }
                    Some(Err(err)) => {
                        return Err(anyhow!("gateway read error: {err}"));
                    }
                    None => {
                        tracing::info!("gateway stream ended");
                        break;
                    }
                }
            }
        }
    }
    Ok(had_ready)
}
