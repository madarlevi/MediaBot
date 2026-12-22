//! TheTVDB API v4. Documentation: https://thetvdb.github.io/v4-api/
use crate::{db::Db, http::Http, model::*, tmdb::Show, Error, Result};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use tokio::sync::Mutex;

pub const BASE: &str = "https://api4.thetvdb.com/v4";
const ARTWORK: &str = "https://artworks.thetvdb.com/";
const DAY: i64 = 86400;

pub struct Tvdb {
    http: Http,
    base: String,
    key: String,
    /// Only keys of the "user-supported" kind need the subscriber's PIN.
    pin: String,
    /// Valid for a month, so one sign-in per run is enough.
    token: Mutex<Option<String>>,
    db: Arc<Db>,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
fn opt(v: &Value) -> Option<String> {
    Some(s(v)).filter(|x| !x.is_empty())
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
/// Numbers arrive as numbers or as text, depending on the endpoint.
fn num(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}
fn year(v: &Value) -> Option<u16> {
    let y = opt(&v["year"]).or_else(|| opt(&v["firstAired"])).or_else(|| opt(&v["first_release"]["date"]))?;
    y.get(..4)?.parse().ok()
}
/// "hu-HU" to the three-letter codes TheTVDB uses.
fn code(lang: &str) -> &str {
    match lang.get(..2).unwrap_or("") {
        "hu" => "hun",
        "de" => "deu",
        "fr" => "fra",
        "es" => "spa",
        "it" => "ita",
        "ro" => "ron",
        "sk" => "slk",
        "ja" => "jpn",
        _ => "eng",
    }
}
/// Countries as in file names and in TMDB: "usa" to "US".
fn country(v: &Value) -> Vec<String> {
    let c = s(v).to_lowercase();
    let two = match c.as_str() {
        "" => return vec![],
        "usa" => "US",
        "gbr" => "GB",
        "hun" => "HU",
        "can" => "CA",
        "aus" => "AU",
        "nzl" => "NZ",
        "deu" => "DE",
        "fra" => "FR",
        "ita" => "IT",
        "esp" => "ES",
        "jpn" => "JP",
        "kor" => "KR",
        "irl" => "IE",
        "swe" => "SE",
        "dnk" => "DK",
        "nor" => "NO",
        _ => return vec![c.to_uppercase()],
    };
    vec![two.into()]
}
/// Titles such as "Doctor Who (2005)" carry the year, which the name format adds itself.
fn plain(name: String, year: Option<u16>) -> String {
    let end = year.map(|y| format!(" ({y})")).unwrap_or_default();
    match name.strip_suffix(&end) {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => name,
    }
}
/// "The Office (US)" is also found as "The Office".
fn without_note(name: &str) -> Option<String> {
    let (a, b) = name.strip_suffix(')')?.rsplit_once(" (")?;
    (!a.is_empty() && b.len() <= 4).then(|| a.to_string())
}
fn artwork(v: &Value) -> Option<String> {
    opt(v).map(|u| if u.starts_with('/') { format!("{}{}", ARTWORK.trim_end_matches('/'), u) } else { u })
}
/// Address of an entry: the two kinds are counted separately.
fn folder(kind: Kind) -> &'static str {
    if kind == Kind::Movie {
        "movies"
    } else {
        "series"
    }
}
fn translated(v: &Value, list_name: &str, field: &str, langs: &[&str]) -> Option<String> {
    langs.iter().find_map(|l| {
        list(&v["translations"][list_name])
            .find(|t| t["language"] == *l && t["isAlias"] != true)
            .and_then(|t| opt(&t[field]))
    })
}

impl Tvdb {
    pub fn new(key: &str, pin: &str, db: Arc<Db>, base: Option<&str>) -> Result<Self> {
        let key = key.trim().to_string();
        if key.is_empty() {
            return Err(Error::NotConfigured("TheTVDB"));
        }
        Ok(Tvdb {
            http: Http::new("TheTVDB", Duration::from_millis(60)),
            base: base.unwrap_or(BASE).trim_end_matches('/').into(),
            key,
            pin: pin.trim().into(),
            token: Mutex::new(None),
            db,
        })
    }
    async fn sign_in(&self, renew: bool) -> Result<String> {
        let mut t = self.token.lock().await;
        if let Some(t) = t.as_ref().filter(|_| !renew) {
            return Ok(t.clone());
        }
        let mut body = json!({"apikey": self.key});
        if !self.pin.is_empty() {
            body["pin"] = json!(self.pin); // the key must be absent when there is no PIN
        }
        let r = self.http.send(true, |c| c.post(format!("{}/login", self.base)).json(&body)).await?;
        let v: Value = serde_json::from_slice(&r)?;
        let new = opt(&v["data"]["token"]).ok_or(Error::Auth { service: "TheTVDB" })?;
        *t = Some(new.clone());
        Ok(new)
    }
    /// The `data` part of an answer; `null` when there is no such entry.
    async fn get(&self, path: &str, params: &[(&str, String)], ttl: i64) -> Result<Value> {
        let ck = format!("tvdb{path}?{}", params.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&"));
        if ttl > 0 {
            if let Some(b) = self.db.cache_get(&ck, ttl)? {
                return Ok(serde_json::from_str(&b)?);
            }
        }
        let url = format!("{}{path}", self.base);
        let mut renew = false;
        let bytes = loop {
            let token = self.sign_in(renew).await?;
            match self.http.send(true, |c| c.get(&url).query(params).bearer_auth(&token)).await {
                Err(Error::Auth { .. }) if !renew => renew = true, // the token has expired
                Err(Error::Api { status: 400 | 404, .. }) => {
                    if path.contains("/episodes/") {
                        self.db.cache_put(&ck, "null")? // there is no translation; do not ask every time
                    }
                    return Ok(Value::Null);
                }
                r => break r?,
            }
        };
        let mut v: Value = serde_json::from_slice(&bytes)?;
        let mut data = v["data"].take();
        if path.contains("/episodes/") {
            // the translated list is inside the series, the plain one beside it
            let e = if data["episodes"].is_array() { &mut data["episodes"] } else { &mut data["series"]["episodes"] };
            data = json!({"episodes": e.take(), "more": opt(&v["links"]["next"]).is_some()});
        }
        if ttl > 0 {
            self.db.cache_put(&ck, &data.to_string())?
        }
        Ok(data)
    }
    pub async fn test(&self) -> Result<()> {
        self.sign_in(true).await.map(|_| ())
    }
    pub async fn search(&self, kind: Kind, query: &str, y: Option<u16>, lang: &str) -> Result<Vec<Candidate>> {
        let what = if kind == Kind::Movie { "movie" } else { "series" };
        let mut p = vec![("query", query.to_string()), ("type", what.to_string()), ("limit", "25".into())];
        if let Some(y) = y {
            p.push(("year", y.to_string()))
        }
        let v = self.get("/search", &p, DAY).await?;
        let l = code(lang);
        Ok(list(&v)
            .filter_map(|r| {
                let year = year(r);
                let own = plain(s(&r["name"]), year);
                let pick = |v: &Value| opt(&v[l]).or_else(|| opt(&v["eng"]));
                let name = plain(pick(&r["translations"]).unwrap_or(own.clone()), year);
                let other =
                    r["translations"].as_object().into_iter().flat_map(|o| o.values()).chain(list(&r["aliases"]));
                let mut aliases: Vec<String> = other.map(|a| plain(s(a), year)).collect();
                aliases.extend([&own, &name].into_iter().filter_map(|n| without_note(n)));
                aliases.sort();
                aliases.dedup();
                aliases.retain(|a| !a.is_empty() && *a != name && *a != own);
                Some(Candidate {
                    source: Source::Tvdb,
                    id: num(&r["tvdb_id"]).or_else(|| s(&r["id"]).rsplit('-').next()?.parse().ok())?,
                    kind,
                    name,
                    original_name: own,
                    year,
                    overview: pick(&r["overviews"]).unwrap_or(s(&r["overview"])),
                    poster: artwork(&r["thumbnail"]).or_else(|| artwork(&r["image_url"])),
                    country: country(&r["country"]),
                    votes: 0,
                    score: 0.0,
                    aliases,
                })
            })
            .collect())
    }
    async fn info(&self, kind: Kind, id: u64, lang: &str) -> Result<(MatchInfo, Value)> {
        let mut p = vec![("meta", "translations".to_string())];
        if kind == Kind::Episode {
            p.push(("short", "true".into()))
        }
        let v = self.get(&format!("/{}/{id}/extended", folder(kind)), &p, 3 * DAY).await?;
        let Some(id) = num(&v["id"]) else {
            return Err(Error::Api { service: "TheTVDB", status: 404, message: "not found".into() });
        };
        let year = year(&v);
        let own = plain(s(&v["name"]), year);
        let langs = [code(lang), "eng"];
        let remote = |name: &str| {
            list(&v["remoteIds"])
                .find(|r| s(&r["sourceName"]).to_lowercase().starts_with(name))
                .and_then(|r| opt(&r["id"]))
        };
        let rated = |c: &str| list(&v["contentRatings"]).find(|r| r["country"] == c).and_then(|r| opt(&r["name"]));
        let info = MatchInfo {
            source: Source::Tvdb,
            id,
            kind,
            tmdb_id: remote("themoviedb").and_then(|x| x.parse().ok()),
            tvdb_id: Some(id),
            imdb_id: remote("imdb"),
            name: plain(translated(&v, "nameTranslations", "name", &langs).unwrap_or(own.clone()), year),
            original_name: own,
            year,
            overview: translated(&v, "overviewTranslations", "overview", &langs).unwrap_or(s(&v["overview"])),
            poster: artwork(&v["image"]),
            genres: list(&v["genres"]).map(|g| s(&g["name"])).collect(),
            rating: 0.0, // TheTVDB only has a popularity score
            director: list(&v["characters"])
                .find(|c| c["peopleType"] == "Director")
                .and_then(|c| opt(&c["personName"])),
            certification: rated(langs[0]).or_else(|| rated("usa")),
            runtime: num(&v["runtime"]).or_else(|| num(&v["averageRuntime"])).map(|r| r as u32),
            episodes: vec![],
        };
        Ok((info, v))
    }
    pub async fn movie(&self, id: u64, lang: &str) -> Result<MatchInfo> {
        Ok(self.info(Kind::Movie, id, lang).await?.0)
    }
    pub async fn show(&self, id: u64, lang: &str) -> Result<Show> {
        let (info, _) = self.info(Kind::Episode, id, lang).await?;
        let mut first: BTreeMap<u32, Option<String>> = BTreeMap::new();
        for e in self.episodes(id, "").await? {
            let a = first.entry(e.season).or_default();
            if e.airdate.is_some() && (a.is_none() || *a > e.airdate) {
                *a = e.airdate
            }
        }
        let mut seasons: Vec<_> = first.into_iter().collect();
        seasons.sort_by_key(|x| (x.0 == 0, x.0)); // specials last
        Ok(Show { info, seasons })
    }
    /// All episodes in the order the series page shows by default; without a language, in the original one.
    async fn episodes(&self, id: u64, lang: &str) -> Result<Vec<EpisodeInfo>> {
        let path = format!("/series/{id}/episodes/default{}{lang}", if lang.is_empty() { "" } else { "/" });
        let mut out = vec![];
        for page in 0..40 {
            let v = self.get(&path, &[("page", page.to_string())], DAY).await?;
            out.extend(list(&v["episodes"]).filter_map(|e| {
                Some(EpisodeInfo {
                    season: num(&e["seasonNumber"])? as u32,
                    number: num(&e["number"])? as u32,
                    title: s(&e["name"]),
                    airdate: opt(&e["aired"]),
                    overview: s(&e["overview"]),
                })
            }));
            if v["more"] != true {
                break;
            }
        }
        Ok(out)
    }
    /// Titles in the wanted language, then English, then the original one.
    pub async fn season(&self, id: u64, n: u32, lang: &str) -> Result<Vec<EpisodeInfo>> {
        let mut eps = self.episodes(id, "").await?;
        eps.retain(|e| e.season == n);
        let l = code(lang);
        for l in if l == "eng" { vec!["eng"] } else { vec!["eng", l] } {
            let better = self.episodes(id, l).await?;
            for e in &mut eps {
                let Some(b) = better.iter().find(|b| b.season == n && b.number == e.number) else { continue };
                if !b.title.is_empty() {
                    e.title = b.title.clone()
                }
                if !b.overview.is_empty() {
                    e.overview = b.overview.clone()
                }
            }
        }
        eps.sort_by_key(|e| e.number);
        Ok(eps)
    }
    fn candidate(kind: Kind, v: &Value) -> Option<Candidate> {
        let year = year(v);
        let name = plain(s(&v["name"]), year);
        Some(Candidate {
            source: Source::Tvdb,
            id: num(&v["id"])?,
            kind,
            original_name: name.clone(),
            name,
            year,
            overview: s(&v["overview"]),
            poster: artwork(&v["image"]),
            country: country(&v["originalCountry"]),
            votes: 0,
            score: 1.0,
            aliases: vec![],
        })
    }
    pub async fn by_imdb(&self, id: &str) -> Result<Vec<Candidate>> {
        let v = self.get(&format!("/search/remoteid/{id}"), &[], DAY).await?;
        let one = |r: &Value| {
            Self::candidate(Kind::Movie, &r["movie"]).or_else(|| Self::candidate(Kind::Episode, &r["series"]))
        };
        Ok(list(&v).filter_map(one).collect())
    }
    /// The last part of a page address, e.g. "breaking-bad".
    pub async fn by_slug(&self, kind: Kind, slug: &str) -> Result<Vec<Candidate>> {
        let v = self.get(&format!("/{}/slug/{slug}", folder(kind)), &[], DAY).await?;
        Ok(Self::candidate(kind, &v).into_iter().collect())
    }
    /// JPEG bytes; `url` is the value TheTVDB returned. Nothing is fetched in test mode.
    pub async fn poster(&self, url: &str) -> Result<Vec<u8>> {
        if !Self::is_artwork(url) || self.base != BASE {
            return Err(Error::Other("no poster".into()));
        }
        self.http.send(true, |c| c.get(url)).await
    }
    pub fn is_artwork(url: &str) -> bool {
        url.strip_prefix(ARTWORK)
            .is_some_and(|p| !p.contains("..") && p.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)))
    }
}
