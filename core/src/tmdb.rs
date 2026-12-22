use crate::{db::Db, http::Http, model::*, Error, Result};
use regex::Regex;
use serde_json::Value;
use std::{
    sync::{Arc, LazyLock},
    time::Duration,
};

pub const BASE: &str = "https://api.themoviedb.org/3";
const DAY: i64 = 86400;
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\d+\. ?(?:epizód|rész|episode|folge)|(?:episode|épisode|folge) \d+)$").unwrap()
});

pub struct Tmdb {
    http: Http,
    base: String,
    key: String,
    db: Arc<Db>,
}

pub struct Show {
    pub info: MatchInfo,
    pub seasons: Vec<(u32, Option<String>)>,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
fn opt(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|x| !x.is_empty()).map(String::from)
}
fn year(v: &Value) -> Option<u16> {
    v.as_str()?.get(..4)?.parse().ok()
}

impl Tmdb {
    /// `key` may be a v3 API key or a v4 read access token.
    pub fn new(key: &str, db: Arc<Db>, base: Option<&str>) -> Result<Self> {
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err(Error::NotConfigured("TMDB"));
        }
        Ok(Tmdb {
            http: Http::new("TMDB", Duration::from_millis(40)),
            base: base.unwrap_or(BASE).trim_end_matches('/').into(),
            key,
            db,
        })
    }
    /// JPEG bytes of a poster; `path` is the value TMDB returned. Nothing is fetched in test mode.
    pub async fn poster(&self, path: &str) -> Result<Vec<u8>> {
        let ok = path.starts_with('/') && path[1..].chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        if !ok || self.base != BASE {
            return Err(Error::Other("no poster".into()));
        }
        let url = format!("https://image.tmdb.org/t/p/w154{path}");
        self.http.send(true, |c| c.get(&url)).await
    }
    async fn get(&self, path: &str, params: &[(&str, String)], ttl: i64) -> Result<Value> {
        let ck = format!("tmdb{path}?{}", params.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&"));
        if ttl > 0 {
            if let Some(b) = self.db.cache_get(&ck, ttl)? {
                return Ok(serde_json::from_str(&b)?);
            }
        }
        let url = format!("{}{path}", self.base);
        let bytes = self
            .http
            .send(true, |c| {
                let r = c.get(&url).query(params);
                if self.key.contains('.') {
                    r.bearer_auth(&self.key)
                } else {
                    r.query(&[("api_key", &self.key)])
                }
            })
            .await?;
        let v: Value = serde_json::from_slice(&bytes)?;
        if ttl > 0 {
            self.db.cache_put(&ck, &v.to_string())?
        }
        Ok(v)
    }
    pub async fn test(&self) -> Result<()> {
        self.get("/configuration", &[], 0).await.map(|_| ())
    }
    pub async fn search(&self, kind: Kind, query: &str, y: Option<u16>, lang: &str) -> Result<Vec<Candidate>> {
        let mut p =
            vec![("query", query.to_string()), ("language", lang.to_string()), ("include_adult", "false".into())];
        if let Some(y) = y {
            p.push((if kind == Kind::Movie { "year" } else { "first_air_date_year" }, y.to_string()))
        }
        let v = self.get(if kind == Kind::Movie { "/search/movie" } else { "/search/tv" }, &p, DAY).await?;
        Ok(v["results"].as_array().into_iter().flatten().filter_map(|r| Self::candidate(r, kind)).collect())
    }
    fn candidate(r: &Value, kind: Kind) -> Option<Candidate> {
        let (n, o, d) = if kind == Kind::Movie {
            ("title", "original_title", "release_date")
        } else {
            ("name", "original_name", "first_air_date")
        };
        Some(Candidate {
            source: Source::Tmdb,
            id: r["id"].as_u64()?,
            kind,
            name: s(&r[n]),
            original_name: s(&r[o]),
            year: year(&r[d]),
            overview: s(&r["overview"]),
            poster: opt(&r["poster_path"]),
            country: r["origin_country"].as_array().into_iter().flatten().map(s).collect(),
            votes: r["vote_count"].as_u64().unwrap_or(0),
            score: 0.0,
            aliases: vec![],
        })
    }
    pub async fn by_imdb(&self, id: &str, lang: &str) -> Result<Vec<Candidate>> {
        let p = [("external_source", "imdb_id".to_string()), ("language", lang.to_string())];
        let v = self.get(&format!("/find/{id}"), &p, DAY).await?;
        let of = |list: &str, kind| {
            v[list].as_array().into_iter().flatten().filter_map(|r| Self::candidate(r, kind)).collect::<Vec<_>>()
        };
        Ok([of("movie_results", Kind::Movie), of("tv_results", Kind::Episode)].concat())
    }
    fn base_info(v: &Value, kind: Kind) -> MatchInfo {
        let (n, o, d) = if kind == Kind::Movie {
            ("title", "original_title", "release_date")
        } else {
            ("name", "original_name", "first_air_date")
        };
        MatchInfo {
            kind,
            source: Source::Tmdb,
            id: v["id"].as_u64().unwrap_or(0),
            tmdb_id: v["id"].as_u64(),
            tvdb_id: v["external_ids"]["tvdb_id"].as_u64(),
            imdb_id: opt(&v["imdb_id"]).or_else(|| opt(&v["external_ids"]["imdb_id"])),
            name: s(&v[n]),
            original_name: s(&v[o]),
            year: year(&v[d]),
            overview: s(&v["overview"]),
            poster: opt(&v["poster_path"]),
            genres: v["genres"].as_array().into_iter().flatten().map(|g| s(&g["name"])).collect(),
            rating: v["vote_average"].as_f64().unwrap_or(0.0),
            director: None,
            certification: None,
            runtime: v["runtime"].as_u64().map(|r| r as u32),
            episodes: vec![],
        }
    }
    pub async fn movie(&self, id: u64, lang: &str) -> Result<MatchInfo> {
        let v = self
            .get(
                &format!("/movie/{id}"),
                &[("append_to_response", "credits,release_dates".into()), ("language", lang.into())],
                7 * DAY,
            )
            .await?;
        let mut m = Self::base_info(&v, Kind::Movie);
        m.director = v["credits"]["crew"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["job"] == "Director")
            .map(|c| s(&c["name"]));
        let country = lang.split('-').nth(1).unwrap_or("US");
        let cert = |cc: &str| {
            v["release_dates"]["results"].as_array()?.iter().find(|r| r["iso_3166_1"] == cc)?["release_dates"]
                .as_array()?
                .iter()
                .find_map(|r| opt(&r["certification"]))
        };
        m.certification = cert(country).or_else(|| cert("US"));
        Ok(m)
    }
    pub async fn show(&self, id: u64, lang: &str) -> Result<Show> {
        let v = self
            .get(
                &format!("/tv/{id}"),
                &[("append_to_response", "external_ids".into()), ("language", lang.into())],
                3 * DAY,
            )
            .await?;
        let mut info = Self::base_info(&v, Kind::Episode);
        info.runtime = v["episode_run_time"][0].as_u64().map(|r| r as u32);
        info.director = opt(&v["created_by"][0]["name"]);
        let mut seasons: Vec<_> = v["seasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| Some((x["season_number"].as_u64()? as u32, opt(&x["air_date"]))))
            .collect();
        seasons.sort_by_key(|x| (x.0 == 0, x.0)); // specials last
        Ok(Show { info, seasons })
    }
    /// Episode list; titles that are only "3. epizód" placeholders fall back to English.
    pub async fn season(&self, id: u64, n: u32, lang: &str) -> Result<Vec<EpisodeInfo>> {
        let one = |l: String| async move {
            let v = self.get(&format!("/tv/{id}/season/{n}"), &[("language", l)], DAY).await?;
            Ok::<_, Error>(
                v["episodes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| {
                        Some(EpisodeInfo {
                            season: n,
                            number: e["episode_number"].as_u64()? as u32,
                            title: s(&e["name"]),
                            airdate: opt(&e["air_date"]),
                            overview: s(&e["overview"]),
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let mut eps = one(lang.to_string()).await?;
        let weak = |t: &str| t.is_empty() || PLACEHOLDER.is_match(t);
        if !lang.starts_with("en") && eps.iter().any(|e| weak(&e.title)) {
            let en = one("en-US".into()).await.unwrap_or_default();
            for e in eps.iter_mut().filter(|e| weak(&e.title)) {
                if let Some(x) = en.iter().find(|x| x.number == e.number && !x.title.is_empty()) {
                    e.title = x.title.clone()
                }
            }
        }
        Ok(eps)
    }
}
