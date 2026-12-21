//! Shared HTTP client: spacing between requests, retry with back-off, 429 handling.
use crate::{Error, Result};
use reqwest::{RequestBuilder, StatusCode};
use std::time::Duration;
use tokio::{
    sync::Mutex,
    time::{sleep_until, Instant},
};

pub const USER_AGENT: &str = concat!("MediaBot v", env!("CARGO_PKG_VERSION"));

pub struct Http {
    pub client: reqwest::Client,
    next: Mutex<Instant>,
    interval: Duration,
    service: &'static str,
}

impl Http {
    pub fn new(service: &'static str, interval: Duration) -> Self {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("http client");
        Http { client, next: Mutex::new(Instant::now()), interval, service }
    }
    async fn slot(&self) {
        let at = {
            let mut n = self.next.lock().await;
            let at = (*n).max(Instant::now());
            *n = at + self.interval;
            at
        };
        sleep_until(at).await;
    }
    async fn pause(&self, d: Duration) {
        let mut n = self.next.lock().await;
        *n = (*n).max(Instant::now() + d);
    }
    /// Send and return the body bytes. `retry` must be false for requests that consume quota.
    pub async fn send(&self, retry: bool, build: impl Fn(&reqwest::Client) -> RequestBuilder) -> Result<Vec<u8>> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            self.slot().await;
            let last = attempt >= 4;
            let backoff = Duration::from_millis(400 << attempt);
            let r = match build(&self.client).send().await {
                Ok(r) => r,
                Err(e) if retry && !last && (e.is_timeout() || e.is_connect()) => {
                    tokio::time::sleep(backoff).await;
                    continue;
                }
                // without_url: query strings may contain the API key
                Err(e) => return Err(Error::Net(chain(&e.without_url()))),
            };
            let status = r.status();
            if status.is_success() {
                return r.bytes().await.map(|b| b.to_vec()).map_err(|e| Error::Net(chain(&e.without_url())));
            }
            if status == StatusCode::TOO_MANY_REQUESTS && !last {
                let secs = r
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(attempt)
                    .min(20);
                self.pause(Duration::from_secs(secs)).await;
                continue;
            }
            if status.is_server_error() && retry && !last {
                tokio::time::sleep(backoff).await;
                continue;
            }
            let body = r.text().await.unwrap_or_default();
            if status == StatusCode::UNAUTHORIZED {
                return Err(Error::Auth { service: self.service });
            }
            let message = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| {
                    ["status_message", "message"]
                        .iter()
                        .find_map(|k| v[*k].as_str().map(String::from))
                        .or_else(|| v["errors"][0].as_str().map(String::from))
                })
                .unwrap_or_else(|| body.chars().take(200).collect());
            return Err(Error::Api { service: self.service, status: status.as_u16(), message });
        }
    }
}
fn chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        s = format!("{s}: {c}");
        cur = c.source();
    }
    s
}
