//! OpenSubtitles.com REST API.
use crate::{http::Http, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::Mutex;

pub const BASE: &str = "https://api.opensubtitles.com/api/v1";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SubQuery {
    pub query: Option<String>,
    pub languages: Vec<String>,
    pub moviehash: Option<String>,
    pub tmdb_id: Option<u64>,
    pub is_episode: bool,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub year: Option<u16>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubResult {
    pub file_id: u64,
    pub file_name: String,
    pub language: String,
    pub release: String,
    pub title: String,
    pub year: Option<u16>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub downloads: u64,
    pub rating: f64,
    pub hash_match: bool,
    pub hearing_impaired: bool,
    pub machine_translated: bool,
    pub uploader: String,
    pub score: f64,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub remaining: Option<i64>,
}

pub struct OpenSubtitles {
    http: Http,
    files: Http,
    base: Mutex<String>,
    key: String,
    login: Option<(String, String)>,
    token: Mutex<Option<String>>,
}

impl OpenSubtitles {
    pub fn new(key: &str, user: &str, pass: &str, base: Option<&str>) -> Result<Self> {
        if key.trim().is_empty() {
            return Err(Error::NotConfigured("OpenSubtitles"));
        }
        let login = (!user.trim().is_empty() && !pass.is_empty()).then(|| (user.trim().to_string(), pass.to_string()));
        Ok(OpenSubtitles {
            http: Http::new("OpenSubtitles", Duration::from_millis(250)),
            files: Http::new("OpenSubtitles", Duration::from_millis(250)),
            base: Mutex::new(base.unwrap_or(BASE).trim_end_matches('/').into()),
            key: key.trim().into(),
            login,
            token: Mutex::new(None),
        })
    }
    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        params: &[(String, String)],
        body: Option<Value>,
        auth: bool,
    ) -> Result<Value> {
        let url = format!("{}{path}", self.base.lock().await);
        let token = if auth { self.token.lock().await.clone() } else { None };
        let bytes = self
            .http
            .send(method == reqwest::Method::GET, |c| {
                let mut r = c
                    .request(method.clone(), &url)
                    .header("Api-Key", &self.key)
                    .header("Accept", "application/json")
                    .query(params);
                if let Some(b) = &body {
                    r = r.json(b)
                }
                if let Some(t) = &token {
                    r = r.bearer_auth(t)
                }
                r
            })
            .await
            .map_err(|e| match e {
                // an unknown Api-Key is answered with 403
                Error::Api { status: 403, message, .. }
                    if message.to_lowercase().contains("consum") || message.to_lowercase().contains("api key") =>
                {
                    Error::Auth { service: "OpenSubtitles" }
                }
                e => e,
            })?;
        Ok(serde_json::from_slice(&bytes)?)
    }
    async fn ensure_login(&self) -> Result<()> {
        let mut t = self.token.lock().await;
        if t.is_some() {
            return Ok(());
        }
        let Some((u, p)) = &self.login else { return Ok(()) };
        let url = format!("{}/login", self.base.lock().await);
        let bytes = self
            .http
            .send(false, |c| {
                c.post(&url)
                    .header("Api-Key", &self.key)
                    .header("Accept", "application/json")
                    .json(&json!({"username": u, "password": p}))
            })
            .await?;
        let v: Value = serde_json::from_slice(&bytes)?;
        *t = Some(v["token"].as_str().ok_or(Error::Auth { service: "OpenSubtitles" })?.to_string());
        // VIP accounts are told to use another host; only follow it inside opensubtitles.com
        if let Some(h) = v["base_url"]
            .as_str()
            .map(|h| h.trim_start_matches("https://").trim_end_matches('/'))
            .filter(|h| h.ends_with(".opensubtitles.com") && !h.contains(['/', '@', ':']))
        {
            let mut b = self.base.lock().await;
            if b.contains("opensubtitles.com") {
                *b = format!("https://{h}/api/v1")
            }
        }
        Ok(())
    }
    /// Verifies the key, and the login when one is configured. Returns remaining downloads if known.
    pub async fn test(&self) -> Result<Option<i64>> {
        self.call(reqwest::Method::GET, "/infos/formats", &[], None, false).await?;
        if self.login.is_none() {
            return Ok(None);
        }
        self.ensure_login().await?;
        let v = self.call(reqwest::Method::GET, "/infos/user", &[], None, true).await?;
        Ok(v["data"]["remaining_downloads"].as_i64())
    }
    pub async fn search(&self, q: &SubQuery) -> Result<Vec<SubResult>> {
        let mut p: Vec<(String, String)> = vec![];
        let mut add = |k: &str, v: String| p.push((k.into(), v));
        if let Some(e) = q.episode.filter(|_| q.is_episode) {
            add("episode_number", e.to_string())
        }
        let mut langs: Vec<String> = q.languages.iter().map(|l| l.to_lowercase()).collect();
        langs.sort();
        if !langs.is_empty() {
            add("languages", langs.join(","))
        }
        if let Some(h) = &q.moviehash {
            add("moviehash", h.clone())
        }
        if let Some(id) = q.tmdb_id {
            add(if q.is_episode { "parent_tmdb_id" } else { "tmdb_id" }, id.to_string())
        } else if let Some(s) = q.query.as_ref().filter(|s| !s.trim().is_empty()) {
            add("query", s.trim().to_lowercase())
        }
        if let Some(s) = q.season.filter(|_| q.is_episode) {
            add("season_number", s.to_string())
        }
        if let Some(y) = q.year.filter(|_| q.tmdb_id.is_none() && !q.is_episode) {
            add("year", y.to_string())
        }
        p.sort(); // the API redirects requests whose parameters are not alphabetical
        let v = self.call(reqwest::Method::GET, "/subtitles", &p, None, false).await?;
        let mut out: Vec<SubResult> = v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| {
                let a = &d["attributes"];
                let f = a["files"].as_array()?.first()?;
                let fd = &a["feature_details"];
                let st = |v: &Value| v.as_str().unwrap_or("").to_string();
                Some(SubResult {
                    file_id: f["file_id"].as_u64()?,
                    file_name: st(&f["file_name"]),
                    language: st(&a["language"]),
                    release: st(&a["release"]),
                    title: fd["parent_title"].as_str().or(fd["title"].as_str()).unwrap_or("").into(),
                    year: fd["year"].as_u64().map(|y| y as u16),
                    season: fd["season_number"].as_u64().map(|x| x as u32),
                    episode: fd["episode_number"].as_u64().map(|x| x as u32),
                    downloads: a["download_count"].as_u64().unwrap_or(0),
                    rating: a["ratings"].as_f64().unwrap_or(0.0),
                    hash_match: a["moviehash_match"].as_bool().unwrap_or(false),
                    hearing_impaired: a["hearing_impaired"].as_bool().unwrap_or(false),
                    machine_translated: a["machine_translated"].as_bool().unwrap_or(false)
                        || a["ai_translated"].as_bool().unwrap_or(false),
                    uploader: st(&a["uploader"]["name"]),
                    score: 0.0,
                })
            })
            .collect();
        out.sort_by_key(|s| std::cmp::Reverse(s.downloads));
        Ok(out)
    }
    pub async fn download(&self, file_id: u64) -> Result<Download> {
        self.ensure_login().await?;
        let v = self.call(reqwest::Method::POST, "/download", &[], Some(json!({"file_id": file_id})), true).await?;
        let link = v["link"]
            .as_str()
            .ok_or_else(|| Error::Other(v["message"].as_str().unwrap_or("no download link").to_string()))?
            .to_string();
        // the link is on a file host: neither the API key nor the token is sent there
        let bytes = self.files.send(true, |c| c.get(&link)).await?;
        if bytes.len() > 10 << 20 {
            return Err(Error::Other("subtitle file is too large".into()));
        }
        Ok(Download {
            bytes,
            file_name: v["file_name"].as_str().unwrap_or("").into(),
            remaining: v["remaining"].as_i64(),
        })
    }
}

/// Rank results for one video: hash match first, then release name overlap, then popularity.
pub fn rank(results: &mut [SubResult], stem: &str, langs: &[String]) {
    let words =
        |s: &str| crate::text::normalize(s).split(' ').map(String::from).collect::<std::collections::HashSet<_>>();
    let w = words(stem);
    for r in results.iter_mut() {
        let rel = words(if r.release.is_empty() { &r.file_name } else { &r.release });
        let overlap = w.intersection(&rel).count() as f64 / w.len().max(1) as f64;
        r.score = if r.hash_match { 2.0 } else { 0.0 } + overlap + (1.0 + r.downloads as f64).log10() / 20.0
            - if r.machine_translated { 0.6 } else { 0.0 }
            - if r.hearing_impaired { 0.05 } else { 0.0 };
    }
    let li = |r: &SubResult| langs.iter().position(|l| l.eq_ignore_ascii_case(&r.language)).unwrap_or(99);
    results.sort_by(|a, b| li(a).cmp(&li(b)).then(b.score.total_cmp(&a.score)));
}
