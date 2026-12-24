#![cfg_attr(not(test), windows_subsystem = "windows")]

mod cover;
mod discord;
mod panel;
mod tray;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::*},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Track {
    title: String,
    artist: String,
    artwork: String,
    url: String,
    album: String,
    playing: bool,
    current_time: f64,
    duration: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Activity {
    playing: bool,
    fields: Value,
    start: Option<u64>,
    duration: u64,
    received: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn text(value: &str) -> String {
    value.trim().chars().take(128).collect()
}

impl Track {
    fn activity(self, received: u64) -> Option<Activity> {
        if self.title.trim().is_empty() {
            return None;
        }
        let duration = self.duration.clamp(0., 31_536_000.) as u64;
        let position = (self.current_time as u64).min(duration);
        let mut fields = json!({
            "type": 2, "status_display_type": 2, "name": "YouTube Music",
            "details": text(&self.title)
        });
        if !self.artist.trim().is_empty() {
            fields["state"] = json!(text(&self.artist));
        }
        let artwork = if self.artwork.starts_with("https://") && self.artwork.len() <= 2048 {
            Some(self.artwork)
        } else {
            cover::thumbnail(&self.url)
        };
        if let Some(artwork) = artwork {
            fields["assets"] = json!({"large_image": artwork});
            if !self.album.trim().is_empty() {
                fields["assets"]["large_text"] = json!(text(&self.album));
            }
        }
        Some(Activity {
            playing: self.playing,
            fields,
            duration,
            received,
            start: (duration > 0).then(|| received.saturating_sub(position)),
        })
    }
}

impl Activity {
    fn fresh(&self) -> bool {
        now().saturating_sub(self.received) < 15
    }

    fn changed(&self, old: &Self) -> bool {
        self.fields != old.fields
            || self.duration != old.duration
            || self
                .start
                .unwrap_or_default()
                .abs_diff(old.start.unwrap_or_default())
                >= 2
    }

    fn payload(&self) -> Value {
        let mut data = self.fields.clone();
        if let Some(start) = self.start {
            data["timestamps"] =
                json!({"start": start * 1000, "end": (start + self.duration) * 1000});
        }
        data
    }
}

type Updates = watch::Sender<Option<Activity>>;

fn origin(headers: &HeaderMap) -> Option<HeaderValue> {
    let value = headers.get(ORIGIN)?;
    let id = value.to_str().ok()?.strip_prefix("chrome-extension://")?;
    (id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))).then(|| value.clone())
}

async fn preflight(headers: HeaderMap) -> Response {
    let Some(origin) = origin(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    (
        StatusCode::NO_CONTENT,
        [
            (ACCESS_CONTROL_ALLOW_ORIGIN, origin),
            (
                ACCESS_CONTROL_ALLOW_METHODS,
                HeaderValue::from_static("POST, OPTIONS"),
            ),
            (
                ACCESS_CONTROL_ALLOW_HEADERS,
                HeaderValue::from_static("Content-Type"),
            ),
        ],
    )
        .into_response()
}

async fn update(
    State(tx): State<Updates>,
    headers: HeaderMap,
    Json(track): Json<Track>,
) -> Response {
    let Some(origin) = origin(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    tx.send_replace(track.activity(now()));
    (
        StatusCode::NO_CONTENT,
        [(ACCESS_CONTROL_ALLOW_ORIGIN, origin)],
    )
        .into_response()
}

fn router(tx: Updates) -> Router {
    Router::new()
        .route("/track", post(update).options(preflight))
        .layer(DefaultBodyLimit::max(16_384))
        .with_state(tx)
}

fn client_id() -> Option<String> {
    let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("YTM-Presence")
        .join("config.json");
    let data: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let id = &data["client_id"];
    let id = id
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| id.to_string());
    ((17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

fn main() {
    let Some(id) = client_id() else {
        return tray::error(
            "The Discord Application ID is missing or invalid. Run setup.bat to configure it.",
        );
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let Ok(listener) = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:8765")) else {
        return tray::error(
            "Port 8765 is already in use. Close the other instance of the companion and try again.",
        );
    };
    let (tx, rx) = watch::channel(None);
    runtime.spawn(async move {
        if axum::serve(listener, router(tx)).await.is_err() {
            tray::error("The local HTTP server stopped unexpectedly. Restart the companion.");
        }
    });
    runtime.spawn(cover::run(rx.clone()));
    let worker = runtime.spawn(discord::run(
        id,
        rx.clone(),
        r"\\.\pipe\discord-ipc-".into(),
    ));
    tray::run(rx);
    worker.abort();
    runtime.shutdown_timeout(Duration::from_secs(1));
}

#[test]
fn playback_filters_clock_jitter_but_detects_seeks() {
    let sample = |position| Track {
        title: "Test".into(),
        playing: true,
        duration: 180.,
        current_time: position,
        ..Default::default()
    };
    let first = sample(10.).activity(100).unwrap();
    assert!(!sample(12.).activity(103).unwrap().changed(&first));
    assert!(sample(60.).activity(103).unwrap().changed(&first));
    assert!(Track::default().activity(100).is_none());
}
