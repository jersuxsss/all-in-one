use crate::bot::Bot;
use crate::commands;
use crate::siteconfig::SiteConfig;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;
use uuid::Uuid;

const INDEX_HTML: &str = include_str!("../web/index.html");
const DASHBOARD_HTML: &str = include_str!("../web/dashboard.html");
const SITE_CSS: &str = include_str!("../web/css/site.css");
const DASHBOARD_CSS: &str = include_str!("../web/css/dashboard.css");
const SITE_JS: &str = include_str!("../web/js/site.js");
const DASHBOARD_JS: &str = include_str!("../web/js/dashboard.js");
const FONT_ACADEMIC: &[u8] = include_bytes!("../web/assets/fonts/academic-lvemc.woff2");
const FONT_HAND: &[u8] = include_bytes!("../web/assets/fonts/la-belle-aurore.woff2");
const FONT_BODY: &[u8] = include_bytes!("../web/assets/fonts/space-grotesk.woff2");
const FONT_MONO: &[u8] = include_bytes!("../web/assets/fonts/jetbrains-mono.woff2");
const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");
const FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#0b0806"/><text x="32" y="43" font-family="Georgia,serif" font-style="italic" font-size="38" text-anchor="middle" fill="#f3efdc">A</text><circle cx="49" cy="17" r="5" fill="#d9a441"/></svg>"##;

const SESSION_TTL_SECONDS: i64 = 7 * 86_400;
const PASSWORD_ROUNDS: usize = 24_000;
const LOGIN_WINDOW_SECONDS: i64 = 300;
const LOGIN_MAX_FAILURES: usize = 12;
const CSP: &str = "default-src 'self'; img-src 'self' data: https:; style-src 'self' 'unsafe-inline'; script-src 'self'; font-src 'self'; connect-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

#[derive(Clone)]
struct WebState {
    bot: Arc<Bot>,
    sessions: Arc<RwLock<HashMap<String, Session>>>,
    throttle: Arc<RwLock<LoginThrottle>>,
}

#[derive(Debug, Clone)]
struct Session {
    token: String,
    expires_at: i64,
}

#[derive(Default)]
struct LoginThrottle {
    failures: Vec<i64>,
}

enum PasswordMode {
    Stored(String),
    Env(String),
    Unset,
}

pub async fn serve(bot: Arc<Bot>) {
    let port: u16 = std::env::var("DASHBOARD_PORT")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .unwrap_or(28571);
    let bind = std::env::var("DASHBOARD_BIND")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "0.0.0.0".to_string());
    let state = WebState {
        bot,
        sessions: Arc::new(RwLock::new(HashMap::new())),
        throttle: Arc::new(RwLock::new(LoginThrottle::default())),
    };
    let app = router(state);
    let addr = format!("{bind}:{port}");
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!("could not bind website/dashboard on {addr}: {err}");
            return;
        }
    };
    tracing::info!("website & dashboard listening on http://{addr}");
    if let Err(err) = axum::serve(listener, app).await {
        tracing::error!("website/dashboard server stopped: {err}");
    }
}

fn router(state: WebState) -> Router {
    Router::new()
        .route("/", get(index_html))
        .route("/dashboard", get(dashboard_html))
        .route("/dashboard/", get(dashboard_html))
        .route("/favicon.svg", get(favicon))
        .route("/css/site.css", get(site_css))
        .route("/css/dashboard.css", get(dashboard_css))
        .route("/js/site.js", get(site_js))
        .route("/js/dashboard.js", get(dashboard_js))
        .route("/assets/logo.png", get(logo_png))
        .route("/assets/fonts/academic-lvemc.woff2", get(font_academic))
        .route("/assets/fonts/la-belle-aurore.woff2", get(font_hand))
        .route("/assets/fonts/space-grotesk.woff2", get(font_body))
        .route("/assets/fonts/jetbrains-mono.woff2", get(font_mono))
        .route("/api/health", get(health))
        .route("/api/public/site", get(public_site))
        .route("/api/public/config", get(public_site))
        .route("/api/auth/status", get(auth_status))
        .route("/api/auth/login", axum::routing::post(login))
        .route("/api/auth/setup", axum::routing::post(setup))
        .route("/api/auth/logout", axum::routing::post(logout))
        .route("/api/admin/overview", get(admin_overview))
        .route(
            "/api/admin/config",
            get(admin_get_config).put(admin_update_config),
        )
        .route("/api/admin/defaults", get(admin_defaults))
        .route("/api/admin/audit", get(admin_audit))
        .route(
            "/api/admin/password",
            axum::routing::post(admin_change_password),
        )
        .route(
            "/api/admin/commands/sync",
            axum::routing::post(admin_sync_commands),
        )
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(512 * 1024))
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

// ---------- static assets ----------

fn static_response(
    content_type: &'static str,
    cache: &'static str,
    data: &'static [u8],
) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CACHE_CONTROL, cache)
        .body(axum::body::Body::from(data))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn index_html() -> Response {
    static_response(
        "text/html; charset=utf-8",
        "no-cache",
        INDEX_HTML.as_bytes(),
    )
}

async fn dashboard_html() -> Response {
    static_response(
        "text/html; charset=utf-8",
        "no-cache",
        DASHBOARD_HTML.as_bytes(),
    )
}

async fn favicon() -> Response {
    static_response(
        "image/svg+xml",
        "public, max-age=86400",
        FAVICON_SVG.as_bytes(),
    )
}

async fn site_css() -> Response {
    static_response("text/css; charset=utf-8", "no-cache", SITE_CSS.as_bytes())
}

async fn dashboard_css() -> Response {
    static_response(
        "text/css; charset=utf-8",
        "no-cache",
        DASHBOARD_CSS.as_bytes(),
    )
}

async fn site_js() -> Response {
    static_response(
        "text/javascript; charset=utf-8",
        "no-cache",
        SITE_JS.as_bytes(),
    )
}

async fn dashboard_js() -> Response {
    static_response(
        "text/javascript; charset=utf-8",
        "no-cache",
        DASHBOARD_JS.as_bytes(),
    )
}

async fn logo_png() -> Response {
    static_response("image/png", "public, max-age=86400", LOGO_PNG)
}

async fn font_academic() -> Response {
    static_response("font/woff2", "public, max-age=86400", FONT_ACADEMIC)
}

async fn font_hand() -> Response {
    static_response("font/woff2", "public, max-age=86400", FONT_HAND)
}

async fn font_body() -> Response {
    static_response("font/woff2", "public, max-age=86400", FONT_BODY)
}

async fn font_mono() -> Response {
    static_response("font/woff2", "public, max-age=86400", FONT_MONO)
}

async fn not_found() -> Response {
    json_error(StatusCode::NOT_FOUND, "Not found")
}

async fn security_headers(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    response
}

// ---------- helpers ----------

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn json_response(status: StatusCode, body: Value) -> Response {
    let mut response = (status, Json(body)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn json_error(status: StatusCode, message: impl Into<String>) -> Response {
    json_response(status, json!({ "error": message.into() }))
}

fn internal_error(context: &str, err: impl std::fmt::Display) -> Response {
    tracing::error!("{context}: {err}");
    json_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong on the server. Check the logs for details.",
    )
}

fn parse_bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn hash_password(password: &str, salt: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(salt.as_bytes());
    digest.update(password.as_bytes());
    let mut current = digest.finalize();
    for _ in 1..PASSWORD_ROUNDS {
        let mut round = Sha256::new();
        round.update(current);
        round.update(password.as_bytes());
        round.update(salt.as_bytes());
        current = round.finalize();
    }
    hex::encode(current)
}

fn make_password_record(password: &str) -> String {
    let salt = Uuid::new_v4().simple().to_string();
    let hash = hash_password(password, &salt);
    format!("{salt}:{hash}")
}

fn verify_password(password: &str, record: &str) -> bool {
    let Some((salt, expected)) = record.split_once(':') else {
        return false;
    };
    if salt.is_empty() || expected.len() != 64 {
        return false;
    }
    let actual = hash_password(password, salt);
    constant_time_eq(actual.as_bytes(), expected.as_bytes())
}

fn validate_new_password(password: &str) -> Result<(), String> {
    let length = password.chars().count();
    if length < 8 {
        return Err("Password must be at least 8 characters long".to_string());
    }
    if length > 200 {
        return Err("Password is too long (max 200 characters)".to_string());
    }
    if password.trim() != password {
        return Err("Password cannot start or end with spaces".to_string());
    }
    Ok(())
}

async fn password_mode(state: &WebState) -> PasswordMode {
    match state.bot.db.get_setting("admin_password").await {
        Ok(Some(record)) => {
            if let Some((salt, hash)) = record.split_once(':')
                && !salt.is_empty()
                && hash.len() == 64
            {
                return PasswordMode::Stored(record);
            }
            tracing::warn!("stored admin_password setting is malformed");
        }
        Ok(None) => {}
        Err(err) => tracing::warn!("could not read admin_password setting: {err:#}"),
    }
    match std::env::var("DASHBOARD_PASSWORD") {
        Ok(value) if !value.is_empty() => PasswordMode::Env(value),
        _ => PasswordMode::Unset,
    }
}

async fn optional_session(state: &WebState, headers: &HeaderMap) -> Option<Session> {
    let token = parse_bearer(headers)?;
    let mut sessions = state.sessions.write().await;
    sessions.retain(|_, session| session.expires_at > now());
    sessions.get(&token).cloned()
}

async fn require_auth(state: &WebState, headers: &HeaderMap) -> Result<Session, Response> {
    optional_session(state, headers)
        .await
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "Authentication required"))
}

async fn create_session(state: &WebState) -> String {
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    state.sessions.write().await.insert(
        token.clone(),
        Session {
            token: token.clone(),
            expires_at: now() + SESSION_TTL_SECONDS,
        },
    );
    token
}

async fn login_blocked(state: &WebState) -> bool {
    let mut throttle = state.throttle.write().await;
    let cutoff = now() - LOGIN_WINDOW_SECONDS;
    throttle.failures.retain(|timestamp| *timestamp > cutoff);
    throttle.failures.len() >= LOGIN_MAX_FAILURES
}

async fn record_login_failure(state: &WebState) {
    let mut throttle = state.throttle.write().await;
    let cutoff = now() - LOGIN_WINDOW_SECONDS;
    throttle.failures.retain(|timestamp| *timestamp > cutoff);
    throttle.failures.push(now());
}

async fn clear_login_failures(state: &WebState) {
    state.throttle.write().await.failures.clear();
}

async fn audit(bot: &Bot, action: &str, detail: &str) {
    if let Err(err) = bot.db.add_audit("admin", action, detail).await {
        tracing::warn!("could not write audit entry: {err:#}");
    }
}

fn command_rows(site: &SiteConfig, include_disabled: bool) -> Vec<Value> {
    commands::all()
        .into_iter()
        .filter(|spec| include_disabled || !site.command_disabled(spec.name))
        .map(|spec| {
            let custom = site
                .commands
                .about
                .get(spec.name)
                .filter(|value| !value.trim().is_empty())
                .cloned();
            json!({
                "name": spec.name,
                "about": site.command_about(spec.name, spec.about),
                "default_about": spec.about,
                "usage": spec.usage,
                "example": spec.example,
                "category": spec.category.title(),
                "category_key": format!("{:?}", spec.category).to_lowercase(),
                "category_page": spec.category.page(),
                "category_label": spec.category.label_es(),
                "enabled": !site.command_disabled(spec.name),
                "custom_about": custom,
            })
        })
        .collect()
}

async fn build_stats(bot: &Arc<Bot>, site: &SiteConfig) -> Value {
    let stats = bot.db.all_stats().await.unwrap_or_default();
    let counts = bot.db.table_counts().await.unwrap_or_default();
    let top = bot.db.top_commands(8).await.unwrap_or_default();
    let (game_wins, game_losses, game_ties) = bot.db.game_totals().await.unwrap_or((0, 0, 0));
    let wyr_votes = bot.db.wyr_total().await.unwrap_or(0);
    let (servers, members, unique_members) = {
        let servers = bot.servers.read().await;
        let mut members = 0usize;
        let mut unique = HashSet::new();
        for server in servers.values() {
            members += server.members.len();
            for member in &server.members {
                if !member.user.id.is_empty() && !member.user.bot {
                    unique.insert(member.user.id.clone());
                }
            }
        }
        (servers.len(), members, unique.len())
    };
    let gateway = bot.gateway.read().await.clone();
    let total_commands = commands::all().len();
    let enabled_commands = commands::all()
        .into_iter()
        .filter(|spec| !site.command_disabled(spec.name))
        .count();
    let stat = |key: &str| stats.get(key).copied().unwrap_or(0);
    let count = |key: &str| counts.get(key).copied().unwrap_or(0);
    json!({
        "commands_total": total_commands,
        "commands_available": enabled_commands,
        "servers": servers,
        "members": members,
        "unique_members": unique_members,
        "uptime_seconds": bot.started_at.elapsed().as_secs(),
        "commands_run": stat("commands_run"),
        "interactions": stat("interactions"),
        "messages_sent": stat("messages_sent"),
        "polls_created": stat("polls_created"),
        "polls": count("polls"),
        "reminders": count("reminders"),
        "reminders_set": stat("reminders_set"),
        "notes": count("notes"),
        "todos": count("todos"),
        "trivia_players": count("trivia_scores"),
        "rps_players": count("rps_stats"),
        "game_wins": game_wins,
        "game_losses": game_losses,
        "game_ties": game_ties,
        "wyr_votes": wyr_votes,
        "top_commands": top
            .iter()
            .map(|(command, count)| json!({ "command": command, "count": count }))
            .collect::<Vec<_>>(),
        "gateway": {
            "connected": gateway.connected,
            "ready": gateway.ready_at.is_some(),
            "reconnects": gateway.reconnects,
            "last_event_age_seconds": gateway.last_event_at.map(|instant| instant.elapsed().as_secs()),
        },
        "version": env!("CARGO_PKG_VERSION"),
        "raw_stats": stats,
        "counts": counts,
    })
}

fn public_stats(stats: &Value) -> Value {
    let mut map = serde_json::Map::new();
    for key in [
        "commands_total",
        "commands_available",
        "servers",
        "members",
        "unique_members",
        "uptime_seconds",
        "commands_run",
        "interactions",
        "messages_sent",
        "polls",
        "reminders",
        "notes",
        "todos",
        "game_wins",
        "game_losses",
        "game_ties",
        "wyr_votes",
        "top_commands",
        "version",
    ] {
        if let Some(value) = stats.get(key) {
            map.insert(key.to_string(), value.clone());
        }
    }
    if let Some(gateway) = stats.get("gateway") {
        map.insert(
            "gateway".to_string(),
            json!({ "connected": gateway.get("connected").cloned().unwrap_or(Value::Bool(false)) }),
        );
    }
    Value::Object(map)
}

async fn bot_public_info(bot: &Arc<Bot>) -> Value {
    let me = bot.me().await.unwrap_or_default();
    json!({
        "id": me.id,
        "name": me.display_name(),
        "handle": me.handle(),
        "avatar": me.avatar,
        "invite_url": bot.invite_url(),
    })
}

async fn sync_commands_inner(bot: &Arc<Bot>, site: &SiteConfig) -> anyhow::Result<usize> {
    if bot.web_only {
        anyhow::bail!("command sync is disabled in web-only preview mode");
    }
    let registrations = commands::registrations_with(site);
    let list = bot
        .api
        .register_commands(&bot.app_id, &registrations)
        .await?;
    Ok(list.len())
}

// ---------- public API ----------

async fn health(State(state): State<WebState>) -> Response {
    let gateway = state.bot.gateway.read().await;
    json_response(
        StatusCode::OK,
        json!({
            "status": "ok",
            "service": "all-in-one",
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_seconds": state.bot.started_at.elapsed().as_secs(),
            "bot_online": gateway.connected,
        }),
    )
}

async fn public_site(State(state): State<WebState>) -> Response {
    let bot = &state.bot;
    let site = bot.site_config().await;
    let stats = build_stats(bot, &site).await;
    let support_url = bot.support_url().await;
    let github_url = bot.github_url().await;
    let bot_info = bot_public_info(bot).await;
    let commands = command_rows(&site, false);
    let public_bot = json!({
        "name": bot_info.get("name").cloned().unwrap_or(Value::Null),
        "handle": bot_info.get("handle").cloned().unwrap_or(Value::Null),
        "avatar": bot_info.get("avatar").cloned().unwrap_or(Value::Null),
        "invite_url": bot.invite_url(),
        "support_url": support_url,
        "github_url": github_url,
        "public_url": site.bot.public_url,
        "support_button_enabled": site.bot.support_button_enabled,
        "tickets_enabled": site.bot.tickets_enabled,
        "maintenance_mode": site.bot.maintenance_mode,
        "maintenance_message": site.bot.maintenance_message,
    });
    json_response(
        StatusCode::OK,
        json!({
            "site": site.site,
            "appearance": site.appearance,
            "content": site.content,
            "bot": public_bot,
            "commands": commands,
            "stats": public_stats(&stats),
            "meta": {
                "version": env!("CARGO_PKG_VERSION"),
                "generated_at": now(),
            },
        }),
    )
}

// ---------- auth ----------

async fn auth_status(State(state): State<WebState>, headers: HeaderMap) -> Response {
    let mode = password_mode(&state).await;
    let (configured, password_mode) = match &mode {
        PasswordMode::Stored(_) => (true, "stored"),
        PasswordMode::Env(_) => (true, "env"),
        PasswordMode::Unset => (false, "unset"),
    };
    let authenticated = optional_session(&state, &headers).await.is_some();
    json_response(
        StatusCode::OK,
        json!({
            "configured": configured,
            "setup_required": !configured,
            "password_mode": password_mode,
            "authenticated": authenticated,
        }),
    )
}

#[derive(Deserialize)]
struct PasswordBody {
    password: String,
}

async fn login(State(state): State<WebState>, Json(body): Json<PasswordBody>) -> Response {
    if body.password.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "Password is required");
    }
    if login_blocked(&state).await {
        return json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many attempts. Please wait a few minutes and try again.",
        );
    }
    let mode = password_mode(&state).await;
    let valid = match &mode {
        PasswordMode::Stored(record) => verify_password(&body.password, record),
        PasswordMode::Env(expected) => {
            constant_time_eq(body.password.as_bytes(), expected.as_bytes())
        }
        PasswordMode::Unset => {
            return json_error(
                StatusCode::CONFLICT,
                "Dashboard setup required. Create the admin password first.",
            );
        }
    };
    if !valid {
        record_login_failure(&state).await;
        if let Err(err) = state
            .bot
            .db
            .add_audit("anonymous", "login_failed", "Invalid dashboard password")
            .await
        {
            tracing::warn!("could not write audit entry: {err:#}");
        }
        return json_error(StatusCode::UNAUTHORIZED, "Incorrect password");
    }
    clear_login_failures(&state).await;
    let token = create_session(&state).await;
    audit(&state.bot, "login", "Dashboard login").await;
    json_response(
        StatusCode::OK,
        json!({ "token": token, "expires_in": SESSION_TTL_SECONDS }),
    )
}

async fn setup(State(state): State<WebState>, Json(body): Json<PasswordBody>) -> Response {
    if !matches!(password_mode(&state).await, PasswordMode::Unset) {
        return json_error(
            StatusCode::CONFLICT,
            "Dashboard is already configured. Sign in instead.",
        );
    }
    if let Err(message) = validate_new_password(&body.password) {
        return json_error(StatusCode::BAD_REQUEST, message);
    }
    let record = make_password_record(&body.password);
    if let Err(err) = state.bot.db.set_setting("admin_password", &record).await {
        return internal_error("could not store admin password", err);
    }
    audit(&state.bot, "setup", "Initial dashboard password configured").await;
    let token = create_session(&state).await;
    json_response(
        StatusCode::OK,
        json!({ "token": token, "expires_in": SESSION_TTL_SECONDS }),
    )
}

async fn logout(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Some(token) = parse_bearer(&headers) {
        let removed = state.sessions.write().await.remove(&token);
        if removed.is_some() {
            audit(&state.bot, "logout", "Dashboard logout").await;
        }
    }
    json_response(StatusCode::OK, json!({ "ok": true }))
}

// ---------- admin API ----------

async fn admin_overview(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Err(response) = require_auth(&state, &headers).await {
        return response;
    }
    let bot = &state.bot;
    let site = bot.site_config().await;
    let stats = build_stats(bot, &site).await;
    let mut servers: Vec<Value> = {
        let servers = bot.servers.read().await;
        servers
            .values()
            .map(|server| {
                json!({
                    "id": server.id,
                    "name": server.name,
                    "members": server.members.len(),
                    "channels": server.channels.len(),
                    "roles": server.roles.len(),
                    "owner_id": server.owner_id,
                })
            })
            .collect()
    };
    servers.sort_by(|a, b| {
        let left = a.get("members").and_then(Value::as_u64).unwrap_or(0);
        let right = b.get("members").and_then(Value::as_u64).unwrap_or(0);
        right.cmp(&left).then_with(|| {
            let left_name = a.get("name").and_then(Value::as_str).unwrap_or("");
            let right_name = b.get("name").and_then(Value::as_str).unwrap_or("");
            left_name.cmp(right_name)
        })
    });
    let mode = password_mode(&state).await;
    let password_mode = match &mode {
        PasswordMode::Stored(_) => "stored",
        PasswordMode::Env(_) => "env",
        PasswordMode::Unset => "unset",
    };
    let sessions_active = {
        let mut sessions = state.sessions.write().await;
        sessions.retain(|_, session| session.expires_at > now());
        sessions.len()
    };
    let audit_entries = bot.db.list_audit(8).await.unwrap_or_default();
    let me = bot.me().await.unwrap_or_default();
    let gateway = bot.gateway.read().await.clone();
    let support_url = bot.support_url().await;
    json_response(
        StatusCode::OK,
        json!({
            "stats": stats,
            "servers": servers,
            "commands": command_rows(&site, true),
            "bot": {
                "id": me.id,
                "name": me.display_name(),
                "handle": me.handle(),
                "avatar": me.avatar,
                "app_id": bot.app_id,
                "base_url": bot.config.base_url,
                "version": env!("CARGO_PKG_VERSION"),
                "public_url": bot.public_url().await,
                "invite_url": bot.invite_url(),
                "support_url": support_url,
                "gateway": {
                    "connected": gateway.connected,
                    "ready": gateway.ready_at.is_some(),
                    "reconnects": gateway.reconnects,
                    "last_event_age_seconds": gateway.last_event_at.map(|instant| instant.elapsed().as_secs()),
                },
            },
            "auth": {
                "password_mode": password_mode,
                "sessions_active": sessions_active,
                "session_ttl_seconds": SESSION_TTL_SECONDS,
            },
            "audit": audit_entries,
        }),
    )
}

async fn admin_get_config(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Err(response) = require_auth(&state, &headers).await {
        return response;
    }
    let site = state.bot.site_config().await;
    let mut response = Json(site).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn admin_defaults(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Err(response) = require_auth(&state, &headers).await {
        return response;
    }
    let mut response = Json(SiteConfig::default()).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn admin_update_config(
    State(state): State<WebState>,
    headers: HeaderMap,
    Json(mut config): Json<SiteConfig>,
) -> Response {
    if let Err(response) = require_auth(&state, &headers).await {
        return response;
    }
    if let Err(message) = config.validate() {
        return json_error(StatusCode::BAD_REQUEST, message);
    }
    let old = state.bot.site_config().await;
    let old_value = serde_json::to_value(&old).unwrap_or(Value::Null);
    let new_value = serde_json::to_value(&config).unwrap_or(Value::Null);
    let mut changed = Vec::new();
    for section in ["site", "appearance", "content", "commands", "bot"] {
        if old_value.get(section) != new_value.get(section) {
            changed.push(section);
        }
    }
    if let Err(err) = state.bot.replace_site_config(config.clone()).await {
        return internal_error("could not persist site config", err);
    }
    let detail = if changed.is_empty() {
        "No changes".to_string()
    } else {
        format!("Updated {}", changed.join(", "))
    };
    audit(&state.bot, "config_update", &detail).await;
    let commands_changed = changed.contains(&"commands");
    let commands_sync = if commands_changed {
        match sync_commands_inner(&state.bot, &config).await {
            Ok(count) => {
                audit(
                    &state.bot,
                    "commands_sync",
                    &format!("Synced {count} command(s) with Matador after config update"),
                )
                .await;
                json!({ "ok": true, "count": count })
            }
            Err(err) => {
                tracing::warn!("could not sync commands after config update: {err:#}");
                json!({ "ok": false, "error": format!("Could not sync commands with Matador: {err:#}") })
            }
        }
    } else {
        Value::Null
    };
    json_response(
        StatusCode::OK,
        json!({
            "ok": true,
            "config": config,
            "changed": changed,
            "commands_sync": commands_sync,
        }),
    )
}

async fn admin_audit(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Err(response) = require_auth(&state, &headers).await {
        return response;
    }
    match state.bot.db.list_audit(200).await {
        Ok(entries) => json_response(StatusCode::OK, json!({ "entries": entries })),
        Err(err) => internal_error("could not read audit log", err),
    }
}

#[derive(Deserialize)]
struct ChangePasswordBody {
    current_password: String,
    new_password: String,
}

async fn admin_change_password(
    State(state): State<WebState>,
    headers: HeaderMap,
    Json(body): Json<ChangePasswordBody>,
) -> Response {
    let session = match require_auth(&state, &headers).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    if let Err(message) = validate_new_password(&body.new_password) {
        return json_error(StatusCode::BAD_REQUEST, message);
    }
    let mode = password_mode(&state).await;
    let valid = match &mode {
        PasswordMode::Stored(record) => verify_password(&body.current_password, record),
        PasswordMode::Env(expected) => {
            constant_time_eq(body.current_password.as_bytes(), expected.as_bytes())
        }
        PasswordMode::Unset => false,
    };
    if !valid {
        return json_error(StatusCode::BAD_REQUEST, "Current password is incorrect");
    }
    let record = make_password_record(&body.new_password);
    if let Err(err) = state.bot.db.set_setting("admin_password", &record).await {
        return internal_error("could not store new password", err);
    }
    state
        .sessions
        .write()
        .await
        .retain(|token, _| token == &session.token);
    audit(&state.bot, "password_change", "Dashboard password updated").await;
    json_response(StatusCode::OK, json!({ "ok": true }))
}

async fn admin_sync_commands(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Err(response) = require_auth(&state, &headers).await {
        return response;
    }
    let site = state.bot.site_config().await;
    match sync_commands_inner(&state.bot, &site).await {
        Ok(count) => {
            audit(
                &state.bot,
                "commands_sync",
                &format!("Synced {count} command(s) with Matador"),
            )
            .await;
            json_response(StatusCode::OK, json!({ "ok": true, "count": count }))
        }
        Err(err) => {
            tracing::warn!("manual command sync failed: {err:#}");
            json_error(
                StatusCode::BAD_GATEWAY,
                format!("Could not sync commands with Matador: {err:#}"),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_round_trip() {
        let record = make_password_record("correct horse battery staple");
        assert!(verify_password("correct horse battery staple", &record));
        assert!(!verify_password("wrong password", &record));
        assert!(!verify_password(
            "correct horse battery staple",
            "malformed"
        ));
        let salt = record.split_once(':').unwrap().0;
        assert_ne!(hash_password("x", salt), hash_password("y", salt));
    }

    #[test]
    fn password_validation_works() {
        assert!(validate_new_password("short").is_err());
        assert!(validate_new_password("  spaced  ").is_err());
        assert!(validate_new_password("longenough").is_ok());
        assert!(validate_new_password(&"x".repeat(201)).is_err());
    }

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }
}
