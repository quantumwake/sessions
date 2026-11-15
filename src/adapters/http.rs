//! The web adapter: a JSON API over the catalog, and the embedded UI.
//!
//! Bound to loopback only. Requests must name a loopback host (so a page
//! on another site cannot reach it by DNS rebinding), and anything that
//! acts — resume, summarize — must carry `x-sessions: 1`, which a
//! cross-site form or fetch cannot send without a preflight this server
//! never grants.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{Path, Query as QueryParams, Request, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::app::{Catalog, Entry, Snapshot};
use crate::domain::session::{command, Beat, Stats, CHANNELS};
use crate::domain::text::clip;
use crate::domain::{Query, Role, Session, ToolCall};
use crate::ports::Launcher;

#[derive(RustEmbed)]
#[folder = "web/dist"]
struct Ui;

/// How long a scan is served before the next request rescans.
const FRESH: Duration = Duration::from_secs(8);

struct Server {
    catalog: Catalog,
    launcher: Box<dyn Launcher>,
    snap: RwLock<(Instant, Arc<Snapshot>)>,
    scanning: Mutex<()>,
}

type Shared = Arc<Server>;

impl Server {
    /// The current snapshot, rescanned when stale. One scan runs at a time;
    /// the others wait for it and use its result.
    fn snapshot(&self) -> Arc<Snapshot> {
        {
            let (at, snap) = &*self.snap.read().unwrap();
            if at.elapsed() < FRESH {
                return snap.clone();
            }
        }
        let _one = self.scanning.lock().unwrap();
        let prev = {
            let (at, snap) = &*self.snap.read().unwrap();
            if at.elapsed() < FRESH {
                return snap.clone();
            }
            snap.clone()
        };
        let next = Arc::new(self.catalog.scan(Some(&prev)));
        *self.snap.write().unwrap() = (Instant::now(), next.clone());
        next
    }
}

pub async fn serve(catalog: Catalog, launcher: Box<dyn Launcher>, port: u16, open: bool) -> anyhow::Result<()> {
    let first = Arc::new(catalog.scan(None));
    let server: Shared = Arc::new(Server { catalog, launcher, snap: RwLock::new((Instant::now(), first)), scanning: Mutex::new(()) });

    let api = Router::new()
        .route("/api/sessions", get(list))
        .route("/api/sessions/{key}", get(detail))
        .route("/api/sessions/{key}/transcript", get(transcript))
        .route("/api/sessions/{key}/resume", post(resume))
        .route("/api/sessions/{key}/summary", post(summarize))
        .route("/api/search", get(search))
        .layer(middleware::from_fn(guard));
    let app = api.fallback(ui).with_state(server);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let url = format!("http://{}", listener.local_addr()?);
    eprintln!("sessions: serving {url}");
    if open {
        let _ = std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(&url).spawn();
    }
    axum::serve(listener, app).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
    Ok(())
}

async fn guard(headers: HeaderMap, req: Request, next: Next) -> Response {
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |(h, _)| h);
    if !matches!(name, "127.0.0.1" | "localhost" | "[::1]") {
        return (StatusCode::FORBIDDEN, "loopback hosts only").into_response();
    }
    if req.method() == axum::http::Method::POST && headers.get("x-sessions").and_then(|v| v.to_str().ok()) != Some("1") {
        return (StatusCode::FORBIDDEN, "missing x-sessions header").into_response();
    }
    next.run(req).await
}

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(e: anyhow::Error) -> Self {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

/// Runs blocking catalog work off the async runtime.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, ApiError> + Send + 'static) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
}

fn find<'a>(snap: &'a Snapshot, key: &str) -> Result<&'a Entry, ApiError> {
    snap.resolve(key).map_err(|e| ApiError(StatusCode::NOT_FOUND, e.to_string()))
}

/// A session in a list: the digest without its heavier parts.
#[derive(Serialize)]
struct Card<'a> {
    key: String,
    agent: &'static str,
    id: &'a str,
    short: String,
    title: &'a str,
    cwd: Option<String>,
    branch: Option<&'a str>,
    model: Option<&'a str>,
    started: Option<DateTime<Utc>>,
    updated: DateTime<Utc>,
    goal: Option<String>,
    stats: &'a Stats,
    rhythm: &'a [[u16; CHANNELS]],
    moments: &'a [i64],
    files: usize,
    edited: usize,
    bytes: u64,
}

impl<'a> Card<'a> {
    fn new(s: &'a Session, short: String) -> Self {
        Card {
            key: s.key.to_string(),
            agent: s.key.agent.name(),
            id: &s.key.id,
            short,
            title: &s.title,
            cwd: s.cwd.as_ref().map(|p| p.to_string_lossy().into_owned()),
            branch: s.branch.as_deref(),
            model: s.model.as_deref(),
            started: s.started,
            updated: s.updated,
            goal: s.goal.as_deref().map(|g| clip(g, 280)),
            stats: &s.stats,
            rhythm: &s.rhythm,
            moments: &s.moments,
            files: s.assets.files.len(),
            edited: s.assets.files.iter().filter(|f| f.edits > 0).count(),
            bytes: s.bytes,
        }
    }
}

async fn list(State(s): State<Shared>) -> ApiResult<Value> {
    blocking(move || {
        let snap = s.snapshot();
        let mut short = snap.short_ids();
        let cards: Vec<Card> =
            snap.entries.iter().map(|e| Card::new(&e.session, short.remove(&e.at.key).unwrap_or_default())).collect();
        Ok(json!({ "sessions": cards, "unreadable": snap.unreadable }))
    })
    .await
    .map(Json)
}

async fn detail(State(s): State<Shared>, Path(key): Path<String>) -> ApiResult<Value> {
    blocking(move || {
        let snap = s.snapshot();
        let e = find(&snap, &key)?;
        let summary = s.catalog.summary(e).map(|(text, stale)| json!({ "text": text, "stale": stale }));
        let resume = match s.catalog.resume_plan(&e.session) {
            Ok(plan) => json!({ "line": plan.shell_line(), "ok": true }),
            Err(err) => json!({ "line": e.session.key.agent.resume_argv(&e.session.key.id).join(" "), "ok": false, "error": err.to_string() }),
        };
        Ok(json!({ "session": e.session, "summary": summary, "resume": resume }))
    })
    .await
    .map(Json)
}

#[derive(Serialize)]
struct ToolView {
    name: String,
    beat: Beat,
    detail: String,
}

fn tool_view(c: &ToolCall) -> ToolView {
    let detail = command(&c.input)
        .or_else(|| {
            ["file_path", "path", "target_file", "AbsolutePath", "url", "query", "pattern", "description"]
                .iter()
                .find_map(|k| c.input.get(*k).and_then(Value::as_str).map(str::to_string))
        })
        .unwrap_or_else(|| if c.input.is_null() { String::new() } else { c.input.to_string() });
    ToolView { name: c.name.clone(), beat: Beat::of(c), detail: clip(&detail, 240) }
}

async fn transcript(State(s): State<Shared>, Path(key): Path<String>) -> ApiResult<Value> {
    blocking(move || {
        let snap = s.snapshot();
        let e = find(&snap, &key)?;
        let t = s.catalog.transcript(e)?;
        let messages: Vec<Value> = t
            .messages
            .iter()
            .map(|m| {
                json!({
                    "role": if m.role == Role::User { "user" } else { "assistant" },
                    "at": m.at,
                    "text": clip(&m.text, 16_000),
                    "tools": m.tools.iter().map(tool_view).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(json!({ "messages": messages }))
    })
    .await
    .map(Json)
}

#[derive(Deserialize)]
struct SearchParams {
    q: String,
    limit: Option<usize>,
}

async fn search(State(s): State<Shared>, QueryParams(p): QueryParams<SearchParams>) -> ApiResult<Value> {
    blocking(move || {
        let Some(q) = Query::parse(&p.q) else { return Ok(json!({ "hits": [] })) };
        let snap = s.snapshot();
        Ok(json!({ "hits": s.catalog.search(&snap, &q, p.limit.unwrap_or(200)) }))
    })
    .await
    .map(Json)
}

async fn resume(State(s): State<Shared>, Path(key): Path<String>) -> ApiResult<Value> {
    blocking(move || {
        let snap = s.snapshot();
        let e = find(&snap, &key)?;
        let plan = s.catalog.resume_plan(&e.session).map_err(|err| ApiError(StatusCode::CONFLICT, err.to_string()))?;
        s.launcher.launch(&plan)?;
        Ok(json!({ "ok": true, "line": plan.shell_line() }))
    })
    .await
    .map(Json)
}

async fn summarize(State(s): State<Shared>, Path(key): Path<String>) -> ApiResult<Value> {
    blocking(move || {
        let snap = s.snapshot();
        let e = find(&snap, &key)?;
        Ok(json!({ "text": s.catalog.summarize(e)?, "stale": false }))
    })
    .await
    .map(Json)
}

async fn ui(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let (file, path) = match Ui::get(path) {
        Some(f) if !path.is_empty() => (f, path),
        _ => match Ui::get("index.html") {
            Some(f) => (f, "index.html"),
            None => return (StatusCode::NOT_FOUND, "the web UI was not built (make web)").into_response(),
        },
    };
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    Response::builder()
        .header(header::CONTENT_TYPE, mime.as_ref())
        .header(header::CACHE_CONTROL, cache)
        .body(Body::from(file.data.into_owned()))
        .unwrap()
}
