use crate::bot::Bot;
use crate::commands;
use crate::siteconfig::{
    ServerConfig, SiteConfig, TicketSettings, VerificationSettings, WelcomeSettings,
};
use axum::extract::{DefaultBodyLimit, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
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
const OG_PNG: &[u8] = include_bytes!("../assets/og.png");
const FAVICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="16" fill="#060b14"/><circle cx="32" cy="32" r="18" fill="none" stroke="#c6f36b" stroke-width="2" stroke-dasharray="3 6"/><path d="M23 41 L32 20 L41 41 M27 34 H37" fill="none" stroke="#c6f36b" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/><circle cx="51" cy="14" r="4" fill="#ff6b57"/></svg>"##;

const DEFAULT_OWNER_MATADOR_ID: &str = "130666920088174592";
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
    matador_pending: Arc<RwLock<HashMap<String, MatadorPending>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionRole {
    Admin,
    Viewer,
}

impl SessionRole {
    fn as_str(self) -> &'static str {
        match self {
            SessionRole::Admin => "admin",
            SessionRole::Viewer => "viewer",
        }
    }
}

#[derive(Debug, Clone)]
struct Session {
    token: String,
    expires_at: i64,
    role: SessionRole,
    matador: Option<MatadorSession>,
}

#[derive(Debug, Clone)]
struct MatadorSession {
    id: String,
    name: String,
    username: String,
    avatar: String,
    email: String,
    access_token: String,
    refresh_token: String,
    token_expires_at: i64,
    servers: Vec<MatadorServer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MatadorServer {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    owner: bool,
    #[serde(default)]
    permissions: String,
}

#[derive(Debug, Clone)]
struct MatadorPending {
    verifier: String,
    redirect_uri: String,
    created_at: i64,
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
        matador_pending: Arc::new(RwLock::new(HashMap::new())),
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
        .route("/assets/og.png", get(og_png))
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
        .route("/api/auth/matador/start", get(matador_start))
        .route("/api/auth/matador/callback", get(matador_callback))
        .route("/api/matador/servers", get(matador_servers))
        .route(
            "/api/user/server-config",
            get(user_server_config_get).put(user_server_config_put),
        )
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

async fn og_png() -> Response {
    static_response("image/png", "public, max-age=86400", OG_PNG)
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

fn parse_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .and_then(|cookies| {
            cookies.split(';').find_map(|pair| {
                let (key, value) = pair.trim().split_once('=')?;
                (key == name)
                    .then(|| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            })
        })
}

fn parse_session_token(headers: &HeaderMap) -> Option<String> {
    parse_bearer(headers).or_else(|| parse_cookie(headers, "aio_session"))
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
    let token = parse_session_token(headers)?;
    let mut sessions = state.sessions.write().await;
    sessions.retain(|_, session| session.expires_at > now());
    sessions.get(&token).cloned()
}

async fn require_auth(state: &WebState, headers: &HeaderMap) -> Result<Session, Response> {
    optional_session(state, headers)
        .await
        .ok_or_else(|| json_error(StatusCode::UNAUTHORIZED, "Authentication required"))
}

async fn require_admin(state: &WebState, headers: &HeaderMap) -> Result<Session, Response> {
    let session = require_auth(state, headers).await?;
    if session.role != SessionRole::Admin {
        return Err(json_error(
            StatusCode::FORBIDDEN,
            "Owner access required. Sign in with the owner's Matador account or use the admin password.",
        ));
    }
    Ok(session)
}

async fn create_session(
    state: &WebState,
    role: SessionRole,
    matador: Option<MatadorSession>,
) -> String {
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    state.sessions.write().await.insert(
        token.clone(),
        Session {
            token: token.clone(),
            expires_at: now() + SESSION_TTL_SECONDS,
            role,
            matador,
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
                "category_label": spec.category.label(),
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
    let session = optional_session(&state, &headers).await;
    let authenticated = session.is_some();
    let role = session
        .as_ref()
        .map(|session| session.role.as_str())
        .unwrap_or("anonymous");
    let matador = session
        .as_ref()
        .and_then(|session| session.matador.as_ref())
        .map(matador_public);
    let (matador_oauth, matador_redirect_uri) = match oauth_settings(&state).await {
        Ok((_, _, redirect_uri)) => (true, Some(redirect_uri)),
        Err(_) => (false, None),
    };
    json_response(
        StatusCode::OK,
        json!({
            "configured": configured,
            "setup_required": !configured,
            "password_mode": password_mode,
            "authenticated": authenticated,
            "role": role,
            "matador": matador,
            "matador_oauth": matador_oauth,
            "matador_redirect_uri": matador_redirect_uri,
        }),
    )
}

fn matador_public(matador: &MatadorSession) -> Value {
    json!({
        "id": matador.id,
        "name": matador.name,
        "username": matador.username,
        "avatar": matador.avatar,
        "email": matador.email,
    })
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
    let token = create_session(&state, SessionRole::Admin, None).await;
    audit(&state.bot, "login", "Dashboard password login").await;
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
    let token = create_session(&state, SessionRole::Admin, None).await;
    json_response(
        StatusCode::OK,
        json!({ "token": token, "expires_in": SESSION_TTL_SECONDS }),
    )
}

async fn logout(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Some(token) = parse_session_token(&headers) {
        let removed = state.sessions.write().await.remove(&token);
        if removed.is_some() {
            audit(&state.bot, "logout", "Dashboard logout").await;
        }
    }
    let mut response = json_response(StatusCode::OK, json!({ "ok": true }));
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_static("aio_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"),
    );
    response
}

// ---------- Matador OAuth ----------

fn random_token(parts: usize) -> String {
    let mut token = String::new();
    for _ in 0..parts {
        token.push_str(&Uuid::new_v4().simple().to_string());
    }
    token
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

fn percent_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

async fn oauth_settings(state: &WebState) -> Result<(String, Option<String>, String), String> {
    let client_id = state
        .bot
        .config
        .app_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| state.bot.app_id.clone());
    if client_id.trim().is_empty() {
        return Err("Matador OAuth client id is not configured".to_string());
    }
    let redirect_uri = match &state.bot.config.redirect_uri {
        Some(uri) if !uri.trim().is_empty() => uri.trim().to_string(),
        _ => {
            let public_url = state.bot.public_url().await;
            let base = public_url.trim().trim_end_matches('/');
            if base.is_empty() {
                return Err("Public URL is not configured for Matador OAuth".to_string());
            }
            format!("{base}/api/auth/matador/callback")
        }
    };
    Ok((
        client_id,
        state.bot.config.client_secret.clone(),
        redirect_uri,
    ))
}

fn dashboard_error_redirect(message: &str) -> Response {
    Redirect::to(&format!(
        "/dashboard?auth_error={}",
        percent_encode(message)
    ))
    .into_response()
}

async fn matador_start(State(state): State<WebState>) -> Response {
    let (client_id, _, redirect_uri) = match oauth_settings(&state).await {
        Ok(settings) => settings,
        Err(message) => return dashboard_error_redirect(&message),
    };
    let state_token = random_token(2);
    let verifier = random_token(3);
    let challenge = pkce_challenge(&verifier);
    {
        let mut pending = state.matador_pending.write().await;
        let cutoff = now() - 600;
        pending.retain(|_, entry| entry.created_at > cutoff);
        pending.insert(
            state_token.clone(),
            MatadorPending {
                verifier,
                redirect_uri: redirect_uri.clone(),
                created_at: now(),
            },
        );
    }
    let base = state.bot.config.base_url.trim_end_matches('/');
    let Ok(mut url) = reqwest::Url::parse(&format!("{base}/authorize")) else {
        return dashboard_error_redirect("Matador URL is invalid");
    };
    url.query_pairs_mut()
        .append_pair("client_id", &client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "identify servers")
        .append_pair("state", &state_token)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    Redirect::to(url.as_str()).into_response()
}

#[derive(Debug, Deserialize)]
struct MatadorCallbackQuery {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
    #[serde(default)]
    iss: Option<String>,
}

#[derive(Debug)]
struct MatadorTokens {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
}

async fn matador_token_request(
    state: &WebState,
    form: &[(&str, String)],
) -> Result<MatadorTokens, String> {
    let base = state.bot.config.base_url.trim_end_matches('/');
    let response = state
        .bot
        .http
        .post(format!("{base}/api/v1/oauth/token"))
        .header("Accept", "application/json")
        .form(form)
        .send()
        .await
        .map_err(|err| format!("Could not reach Matador OAuth: {err}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let message = value
            .get("error_description")
            .or_else(|| value.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("Matador rejected the OAuth request");
        return Err(message.to_string());
    }
    let access_token = value
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Matador did not return an access token".to_string())?
        .to_string();
    let refresh_token = value
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let expires_in = value
        .get("expires_in")
        .and_then(Value::as_i64)
        .unwrap_or(3600)
        .max(60);
    Ok(MatadorTokens {
        access_token,
        refresh_token,
        expires_in,
    })
}

async fn matador_get_json(
    state: &WebState,
    path: &str,
    access_token: &str,
) -> Result<Value, String> {
    let base = state.bot.config.base_url.trim_end_matches('/');
    let response = state
        .bot
        .http
        .get(format!("{base}{path}"))
        .header("Accept", "application/json")
        .header("Authorization", format!("Bearer {access_token}"))
        .send()
        .await
        .map_err(|err| format!("Could not reach Matador: {err}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "Matador returned HTTP {} for {path}",
            status.as_u16()
        ));
    }
    serde_json::from_str(&text).map_err(|err| format!("Invalid Matador response: {err}"))
}

fn value_string(value: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(text) = value.get(*key).and_then(Value::as_str) {
            let text = text.trim();
            if !text.is_empty() {
                return text.to_string();
            }
        }
    }
    String::new()
}

fn parse_matador_servers(value: &Value) -> Vec<MatadorServer> {
    value
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let id = obj
                .get("id")
                .and_then(|value| match value {
                    Value::String(text) => Some(text.trim().to_string()),
                    Value::Number(number) => Some(number.to_string()),
                    _ => None,
                })
                .unwrap_or_default();
            if id.is_empty() {
                return None;
            }
            let permissions = match obj.get("permissions") {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Number(number)) => number.to_string(),
                _ => String::new(),
            };
            Some(MatadorServer {
                id,
                name: value_string(&item, &["name"]),
                icon: value_string(&item, &["icon"]),
                owner: obj.get("owner").and_then(Value::as_bool).unwrap_or(false),
                permissions,
            })
        })
        .collect()
}

fn has_admin_permissions(permissions: &str) -> bool {
    let trimmed = permissions.trim();
    if trimmed.eq_ignore_ascii_case("all") {
        return true;
    }
    trimmed
        .parse::<u64>()
        .map(|bits| bits & 0x8 != 0)
        .unwrap_or(false)
}

fn normalize_media(base_url: &str, value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return String::new();
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        return value.to_string();
    }
    let base = base_url.trim_end_matches('/');
    if value.starts_with('/') {
        return format!("{base}{value}");
    }
    let id = value.strip_prefix("u-").unwrap_or(value);
    let id = id.strip_prefix("media/").unwrap_or(id);
    format!("{base}/api/v1/media/{id}")
}

fn owner_matador_id() -> String {
    std::env::var("DASHBOARD_OWNER_ID")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_OWNER_MATADOR_ID.to_string())
}

fn matador_is_admin(user_id: &str) -> bool {
    !user_id.is_empty() && user_id == owner_matador_id()
}

fn session_manages_server(session: &Session, server_id: &str) -> bool {
    if session.role == SessionRole::Admin {
        return true;
    }
    session
        .matador
        .as_ref()
        .map(|matador| {
            matador.servers.iter().any(|server| {
                server.id == server_id
                    && (server.owner || has_admin_permissions(&server.permissions))
            })
        })
        .unwrap_or(false)
}

async fn refresh_matador_token(
    state: &WebState,
    matador: &mut MatadorSession,
) -> Result<(), String> {
    let (client_id, client_secret, _) = oauth_settings(state).await?;
    if matador.refresh_token.is_empty() {
        return Err("Matador session expired; sign in again".to_string());
    }
    let mut form: Vec<(&str, String)> = vec![
        ("grant_type", "refresh_token".to_string()),
        ("refresh_token", matador.refresh_token.clone()),
        ("client_id", client_id),
    ];
    if let Some(secret) = client_secret {
        form.push(("client_secret", secret));
    }
    let tokens = matador_token_request(state, &form).await?;
    matador.access_token = tokens.access_token;
    if !tokens.refresh_token.is_empty() {
        matador.refresh_token = tokens.refresh_token;
    }
    matador.token_expires_at = now() + tokens.expires_in;
    Ok(())
}

async fn matador_callback(
    State(state): State<WebState>,
    Query(query): Query<MatadorCallbackQuery>,
) -> Response {
    if let Some(error) = query.error.as_deref() {
        let message = query
            .error_description
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(error);
        return dashboard_error_redirect(&format!("Matador did not allow the sign-in: {message}"));
    }
    let Some(state_token) = query.state.as_deref().filter(|value| !value.is_empty()) else {
        return dashboard_error_redirect("Missing OAuth state. Start the sign-in again.");
    };
    let pending = state.matador_pending.write().await.remove(state_token);
    let Some(pending) = pending else {
        return dashboard_error_redirect(
            "This sign-in link expired or was already used. Start again.",
        );
    };
    if pending.created_at + 600 < now() {
        return dashboard_error_redirect("This sign-in link expired. Start again.");
    }
    let base = state.bot.config.base_url.trim_end_matches('/');
    if let Some(issuer) = query.iss.as_deref().filter(|value| !value.is_empty())
        && issuer.trim_end_matches('/') != base
    {
        return dashboard_error_redirect("This sign-in did not come from Matador.");
    }
    let Some(code) = query.code.as_deref().filter(|value| !value.is_empty()) else {
        return dashboard_error_redirect("Matador did not return an authorization code.");
    };
    let (client_id, client_secret, _) = match oauth_settings(&state).await {
        Ok(settings) => settings,
        Err(message) => return dashboard_error_redirect(&message),
    };
    let mut form: Vec<(&str, String)> = vec![
        ("grant_type", "authorization_code".to_string()),
        ("code", code.to_string()),
        ("redirect_uri", pending.redirect_uri.clone()),
        ("client_id", client_id),
        ("code_verifier", pending.verifier.clone()),
    ];
    if let Some(secret) = client_secret {
        form.push(("client_secret", secret));
    }
    let tokens = match matador_token_request(&state, &form).await {
        Ok(tokens) => tokens,
        Err(message) => {
            tracing::warn!("Matador token exchange failed: {message}");
            return dashboard_error_redirect(&format!(
                "Could not finish Matador sign-in: {message}"
            ));
        }
    };
    let me = match matador_get_json(&state, "/api/v1/oauth/me", &tokens.access_token).await {
        Ok(value) => value,
        Err(message) => {
            tracing::warn!("Matador profile fetch failed: {message}");
            return dashboard_error_redirect(&format!("Could not read Matador profile: {message}"));
        }
    };
    let user_id = value_string(&me, &["id", "sub"]);
    if user_id.is_empty() {
        return dashboard_error_redirect("Matador profile did not include a user id.");
    }
    let username = value_string(&me, &["preferred_username", "name"]);
    let display_name = value_string(&me, &["name", "preferred_username"]);
    let servers =
        match matador_get_json(&state, "/api/v1/oauth/servers", &tokens.access_token).await {
            Ok(value) => parse_matador_servers(&value),
            Err(message) => {
                tracing::warn!("Matador servers fetch failed: {message}");
                Vec::new()
            }
        };
    let admin = matador_is_admin(&user_id);
    let role = if admin {
        SessionRole::Admin
    } else {
        SessionRole::Viewer
    };
    let matador = MatadorSession {
        id: user_id,
        name: if display_name.is_empty() {
            username.clone()
        } else {
            display_name
        },
        username,
        avatar: normalize_media(
            state.bot.config.base_url.trim_end_matches('/'),
            &value_string(&me, &["picture", "avatar"]),
        ),
        email: value_string(&me, &["email"]),
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        token_expires_at: now() + tokens.expires_in,
        servers,
    };
    let token = create_session(&state, role, Some(matador)).await;
    audit(
        &state.bot,
        "matador_login",
        &format!("Signed in with Matador (role: {})", role.as_str()),
    )
    .await;
    let cookie = format!(
        "aio_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_TTL_SECONDS}"
    );
    let mut response = Redirect::to("/dashboard?auth=matador").into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

async fn matador_servers(State(state): State<WebState>, headers: HeaderMap) -> Response {
    let session = match require_auth(&state, &headers).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    let bot = &state.bot;
    let base = bot.config.base_url.trim_end_matches('/');
    let invite_url = bot.invite_url();
    let bot_servers: Vec<Value> = {
        let servers = bot.servers.read().await;
        let mut rows: Vec<Value> = servers
            .values()
            .map(|server| {
                json!({
                    "id": server.id,
                    "name": server.name,
                    "about": server.about,
                    "icon": server.icon,
                    "icon_url": normalize_media(base, &server.icon),
                    "members": server.members.len(),
                    "channels": server.channels.len(),
                    "roles": server.roles.len(),
                    "owner_id": server.owner_id,
                })
            })
            .collect();
        rows.sort_by(|a, b| {
            let left = a.get("members").and_then(Value::as_u64).unwrap_or(0);
            let right = b.get("members").and_then(Value::as_u64).unwrap_or(0);
            right.cmp(&left)
        });
        rows
    };
    let bot_ids: HashSet<String> = bot_servers
        .iter()
        .filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let mut matador = session.matador.clone();
    let mut refreshed = false;
    if let Some(entry) = matador.as_mut()
        && !entry.refresh_token.is_empty()
        && entry.token_expires_at <= now() + 60
    {
        match refresh_matador_token(&state, entry).await {
            Ok(()) => {
                refreshed = true;
                if let Some(stored) = state.sessions.write().await.get_mut(&session.token) {
                    stored.matador = Some(entry.clone());
                }
            }
            Err(err) => tracing::warn!("could not refresh Matador token: {err}"),
        }
    }
    let mut user_servers: Vec<Value> = matador
        .as_ref()
        .map(|entry| {
            entry
                .servers
                .iter()
                .map(|server| {
                    let is_admin = server.owner || has_admin_permissions(&server.permissions);
                    let bot_present = bot_ids.contains(&server.id);
                    let invite = if bot_present {
                        Value::Null
                    } else {
                        json!(format!("{invite_url}&server_id={}", server.id))
                    };
                    json!({
                        "id": server.id,
                        "name": server.name,
                        "icon": server.icon,
                        "icon_url": normalize_media(base, &server.icon),
                        "owner": server.owner,
                        "permissions": server.permissions,
                        "is_admin": is_admin,
                        "bot_present": bot_present,
                        "invite_url": invite,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    user_servers.sort_by(|a, b| {
        let left_bot = a
            .get("bot_present")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let right_bot = b
            .get("bot_present")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        right_bot.cmp(&left_bot).then_with(|| {
            let left_admin = a.get("is_admin").and_then(Value::as_bool).unwrap_or(false);
            let right_admin = b.get("is_admin").and_then(Value::as_bool).unwrap_or(false);
            right_admin.cmp(&left_admin).then_with(|| {
                let left_name = a.get("name").and_then(Value::as_str).unwrap_or("");
                let right_name = b.get("name").and_then(Value::as_str).unwrap_or("");
                left_name.cmp(right_name)
            })
        })
    });
    let shared_count = user_servers
        .iter()
        .filter(|row| {
            row.get("bot_present")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .count();
    let user_server_count = user_servers.len();
    let (oauth_configured, _) = match oauth_settings(&state).await {
        Ok((_, _, redirect)) => (true, Some(redirect)),
        Err(_) => (false, None),
    };
    json_response(
        StatusCode::OK,
        json!({
            "role": session.role.as_str(),
            "matador": matador.as_ref().map(matador_public),
            "oauth_configured": oauth_configured,
            "refreshed": refreshed,
            "bot_servers": bot_servers,
            "user_servers": user_servers,
            "shared_count": shared_count,
            "user_server_count": user_server_count,
        }),
    )
}

#[derive(Deserialize)]
struct ServerConfigQuery {
    #[serde(default)]
    server_id: String,
}

#[derive(Deserialize)]
struct ServerConfigBody {
    #[serde(default)]
    server_id: String,
    #[serde(default)]
    disabled_commands: Vec<String>,
    #[serde(default)]
    command_about: HashMap<String, String>,
    #[serde(default)]
    verification: VerificationSettings,
    #[serde(default)]
    welcome: WelcomeSettings,
    #[serde(default)]
    tickets: TicketSettings,
}

fn valid_server_id(server_id: &str) -> bool {
    !server_id.is_empty()
        && server_id.len() <= 64
        && server_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

async fn server_display_name(state: &WebState, session: &Session, server_id: &str) -> String {
    if let Some(server) = state.bot.servers.read().await.get(server_id) {
        return server.name.clone();
    }
    if let Some(matador) = &session.matador
        && let Some(server) = matador.servers.iter().find(|server| server.id == server_id)
    {
        return server.name.clone();
    }
    server_id.to_string()
}

async fn user_server_config_get(
    State(state): State<WebState>,
    headers: HeaderMap,
    Query(query): Query<ServerConfigQuery>,
) -> Response {
    let session = match require_auth(&state, &headers).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    let server_id = query.server_id.trim();
    if !valid_server_id(server_id) {
        return json_error(StatusCode::BAD_REQUEST, "A valid server id is required");
    }
    if !session_manages_server(&session, server_id) {
        return json_error(
            StatusCode::FORBIDDEN,
            "You need admin permissions in that server to configure it",
        );
    }
    let config = state.bot.server_config(server_id).await;
    let commands: Vec<Value> = commands::all()
        .into_iter()
        .map(|spec| {
            json!({
                "name": spec.name,
                "default_about": spec.about,
                "usage": spec.usage,
                "example": spec.example,
                "category": spec.category.title(),
                "category_label": spec.category.label(),
            })
        })
        .collect();
    let (channels, roles) = {
        let servers = state.bot.servers.read().await;
        match servers.get(server_id) {
            Some(server) => {
                let mut channels: Vec<Value> = server
                    .channels
                    .iter()
                    .filter(|channel| {
                        channel.kind != "category"
                            && channel.kind != "thread"
                            && !channel.name.trim().is_empty()
                    })
                    .map(|channel| {
                        json!({"id": channel.id, "name": channel.name, "kind": channel.kind})
                    })
                    .collect();
                channels.sort_by(|a, b| {
                    a.get("name")
                        .and_then(Value::as_str)
                        .cmp(&b.get("name").and_then(Value::as_str))
                });
                let mut roles: Vec<Value> = server
                    .roles
                    .iter()
                    .map(|role| json!({"id": role.id, "name": role.name}))
                    .collect();
                roles.sort_by(|a, b| {
                    a.get("name")
                        .and_then(Value::as_str)
                        .cmp(&b.get("name").and_then(Value::as_str))
                });
                (channels, roles)
            }
            None => (Vec::new(), Vec::new()),
        }
    };
    let server_name = server_display_name(&state, &session, server_id).await;
    json_response(
        StatusCode::OK,
        json!({
            "server_id": server_id,
            "server_name": server_name,
            "disabled_commands": config.disabled_commands,
            "command_about": config.command_about,
            "verification": config.verification,
            "welcome": config.welcome,
            "tickets": config.tickets,
            "channels": channels,
            "roles": roles,
            "commands": commands,
        }),
    )
}

async fn user_server_config_put(
    State(state): State<WebState>,
    headers: HeaderMap,
    Json(body): Json<ServerConfigBody>,
) -> Response {
    let session = match require_auth(&state, &headers).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    let server_id = body.server_id.trim();
    if !valid_server_id(server_id) {
        return json_error(StatusCode::BAD_REQUEST, "A valid server id is required");
    }
    if !session_manages_server(&session, server_id) {
        return json_error(
            StatusCode::FORBIDDEN,
            "You need admin permissions in that server to configure it",
        );
    }
    let mut config = ServerConfig {
        disabled_commands: body.disabled_commands,
        command_about: body.command_about,
        verification: body.verification,
        welcome: body.welcome,
        tickets: body.tickets,
    };
    if let Err(message) = config.validate() {
        return json_error(StatusCode::BAD_REQUEST, &message);
    }
    if let Err(err) = state.bot.set_server_config(server_id, &config).await {
        tracing::error!("could not save server config for {server_id}: {err:#}");
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save server configuration",
        );
    }
    let server_name = server_display_name(&state, &session, server_id).await;
    audit(
        &state.bot,
        "server_config",
        &format!("Updated per-server command settings for {server_name} ({server_id})"),
    )
    .await;
    json_response(
        StatusCode::OK,
        json!({
            "server_id": server_id,
            "server_name": server_name,
            "disabled_commands": config.disabled_commands,
            "command_about": config.command_about,
            "verification": config.verification,
            "welcome": config.welcome,
            "tickets": config.tickets,
        }),
    )
}

// ---------- admin API ----------

async fn admin_overview(State(state): State<WebState>, headers: HeaderMap) -> Response {
    let session = match require_auth(&state, &headers).await {
        Ok(session) => session,
        Err(response) => return response,
    };
    let bot = &state.bot;
    let base = bot.config.base_url.trim_end_matches('/');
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
                    "about": server.about,
                    "icon": server.icon,
                    "icon_url": normalize_media(base, &server.icon),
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
    let audit_entries = if session.role == SessionRole::Admin {
        bot.db.list_audit(8).await.unwrap_or_default()
    } else {
        Vec::new()
    };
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
                "role": session.role.as_str(),
                "matador": session.matador.as_ref().map(matador_public),
                "password_mode": password_mode,
                "sessions_active": sessions_active,
                "session_ttl_seconds": SESSION_TTL_SECONDS,
            },
            "audit": audit_entries,
        }),
    )
}

async fn admin_get_config(State(state): State<WebState>, headers: HeaderMap) -> Response {
    if let Err(response) = require_admin(&state, &headers).await {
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
    if let Err(response) = require_admin(&state, &headers).await {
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
    if let Err(response) = require_admin(&state, &headers).await {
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
    if let Err(response) = require_admin(&state, &headers).await {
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
    let session = match require_admin(&state, &headers).await {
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
    if let Err(response) = require_admin(&state, &headers).await {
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

    #[test]
    fn pkce_challenge_matches_rfc_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn cookies_and_matador_permissions_parse() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; aio_session=abc123; other=1"),
        );
        assert_eq!(
            parse_cookie(&headers, "aio_session").as_deref(),
            Some("abc123")
        );
        assert_eq!(parse_cookie(&headers, "missing"), None);
        assert_eq!(parse_session_token(&headers).as_deref(), Some("abc123"));
        assert!(has_admin_permissions("8"));
        assert!(has_admin_permissions("all"));
        assert!(!has_admin_permissions("4"));
        assert!(!has_admin_permissions("nope"));
        assert_eq!(
            normalize_media("https://matador.chat", "u-abc"),
            "https://matador.chat/api/v1/media/abc"
        );
        assert_eq!(
            normalize_media("https://matador.chat", "media/abc"),
            "https://matador.chat/api/v1/media/abc"
        );
        assert_eq!(
            normalize_media("https://matador.chat/", "/media/abc"),
            "https://matador.chat/media/abc"
        );
        assert_eq!(
            normalize_media("https://matador.chat", "https://cdn.example/a.png"),
            "https://cdn.example/a.png"
        );
        let servers = parse_matador_servers(&json!([
            { "id": "1", "name": "One", "icon": "/i.png", "owner": true, "permissions": "8" },
            { "id": 2, "name": "Two", "permissions": 0 },
            { "name": "No id" }
        ]));
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].permissions, "8");
        assert_eq!(servers[1].id, "2");
        assert_eq!(servers[1].permissions, "0");
    }

    #[test]
    fn owner_matador_id_controls_admin_role() {
        assert_eq!(owner_matador_id(), DEFAULT_OWNER_MATADOR_ID);
        assert!(matador_is_admin(DEFAULT_OWNER_MATADOR_ID));
        assert!(!matador_is_admin("123"));
        assert!(!matador_is_admin(""));
    }

    #[test]
    fn server_permissions_allow_managed_servers_for_users() {
        let matador = MatadorSession {
            id: "42".into(),
            name: "User".into(),
            username: "user".into(),
            avatar: String::new(),
            email: String::new(),
            access_token: String::new(),
            refresh_token: String::new(),
            token_expires_at: 0,
            servers: vec![
                MatadorServer {
                    id: "1".into(),
                    name: "Owned".into(),
                    icon: String::new(),
                    owner: true,
                    permissions: "0".into(),
                },
                MatadorServer {
                    id: "2".into(),
                    name: "Managed".into(),
                    icon: String::new(),
                    owner: false,
                    permissions: "8".into(),
                },
                MatadorServer {
                    id: "3".into(),
                    name: "Member".into(),
                    icon: String::new(),
                    owner: false,
                    permissions: "0".into(),
                },
            ],
        };
        let user = Session {
            token: "user-token".into(),
            expires_at: 0,
            role: SessionRole::Viewer,
            matador: Some(matador),
        };
        assert!(session_manages_server(&user, "1"));
        assert!(session_manages_server(&user, "2"));
        assert!(!session_manages_server(&user, "3"));
        assert!(!session_manages_server(&user, "9"));
        let owner = Session {
            token: "owner-token".into(),
            expires_at: 0,
            role: SessionRole::Admin,
            matador: None,
        };
        assert!(session_manages_server(&owner, "9"));
    }

    #[test]
    fn index_html_ships_production_embeds_and_banner() {
        assert!(INDEX_HTML.contains("https://jersuxstudios.podu.dev/"));
        assert!(INDEX_HTML.contains("https://jersuxstudios.podu.dev/assets/og.png"));
        assert!(INDEX_HTML.contains("twitter:card"));
        assert!(INDEX_HTML.contains("rel=\"canonical\""));
        assert!(!INDEX_HTML.to_ascii_lowercase().contains("announce"));
        assert!(OG_PNG.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
