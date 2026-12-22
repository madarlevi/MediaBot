//! Turns parsed file names into confirmed entries of TMDB or TheTVDB.
use crate::{
    db::Db,
    model::*,
    provider::Provider,
    text::{normalize, similarity},
    tmdb::Show,
    CancellationToken, Error, Result,
};
use futures::{stream, StreamExt};
use std::collections::{BTreeMap, HashMap};

pub const ACCEPT: f64 = 0.85;
const MARGIN: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Auto,
    Movie,
    Episode,
}

pub fn kind_of(f: &MediaFile, mode: Mode) -> Kind {
    match mode {
        Mode::Auto => f.parsed.kind,
        Mode::Movie => Kind::Movie,
        Mode::Episode => Kind::Episode,
    }
}
pub fn confirm_key(kind: Kind, p: &Parsed) -> String {
    format!(
        "{}|{}|{}|{}",
        if kind == Kind::Movie { "movie" } else { "tv" },
        normalize(&p.title),
        p.year.map(|y| y.to_string()).unwrap_or_default(),
        p.country.as_deref().unwrap_or("")
    )
}

pub fn score(p: &Parsed, c: &Candidate) -> f64 {
    let t = std::iter::once(&c.name)
        .chain([&c.original_name])
        .chain(&c.aliases)
        .map(|n| similarity(&p.title, n))
        .fold(0.0, f64::max);
    let y = match (p.year, c.year) {
        (Some(a), Some(b)) if a == b => 1.0,
        (Some(a), Some(b)) if a.abs_diff(b) == 1 => 0.7,
        (Some(_), Some(_)) => 0.0,
        _ => 0.4,
    };
    let country = match &p.country {
        Some(cc) if c.country.contains(cc) => 0.05,
        Some(_) if !c.country.is_empty() => -0.1,
        _ => 0.0,
    };
    (0.75 * t + 0.25 * y + country).clamp(0.0, 1.0)
}

/// The best candidate, when it is clearly the best.
pub fn decide(c: &[Candidate]) -> Option<&Candidate> {
    let best = c.first().filter(|b| b.score >= ACCEPT - 1e-9)?;
    match c.get(1) {
        Some(s) if best.score - s.score < MARGIN => {
            (best.votes >= 100 && best.votes >= 10 * s.votes.max(1)).then_some(best)
        }
        _ => Some(best),
    }
}

pub async fn find_candidates(t: &Provider, kind: Kind, p: &Parsed, lang: &str) -> Result<Vec<Candidate>> {
    let mut all: Vec<Candidate> = vec![];
    let mut langs = vec![lang.to_string()];
    for l in ["en-US", "hu-HU"] {
        if l[..2] != lang[..2.min(lang.len())] {
            langs.push(l.into())
        }
    }
    for l in langs {
        let mut r = t.search(kind, &p.title, p.year, &l).await?;
        if r.is_empty() && p.year.is_some() {
            r = t.search(kind, &p.title, None, &l).await?
        }
        for c in r {
            match all.iter_mut().find(|x| x.id == c.id) {
                Some(x) => {
                    if x.name != c.name {
                        x.aliases.push(c.name)
                    }
                }
                None => all.push(c),
            }
        }
        for c in all.iter_mut() {
            c.score = score(p, c)
        }
        // stable sort: equal scores stay in the service's relevance order unless votes say otherwise
        all.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.votes.cmp(&a.votes)));
        if decide(&all).is_some() {
            break;
        }
    }
    all.truncate(20);
    Ok(all)
}

struct ShowData {
    show: Show,
    seasons: HashMap<u32, Vec<EpisodeInfo>>,
}
impl ShowData {
    async fn load(&mut self, t: &Provider, n: u32, lang: &str) -> Result<&[EpisodeInfo]> {
        if !self.seasons.contains_key(&n) {
            let known = self.show.seasons.iter().any(|s| s.0 == n);
            let e = if known { t.season(self.show.info.id, n, lang).await? } else { vec![] };
            self.seasons.insert(n, e);
        }
        Ok(&self.seasons[&n])
    }
    async fn episodes(&mut self, t: &Provider, p: &Parsed, lang: &str) -> Result<Option<Vec<EpisodeInfo>>> {
        if let Some(d) = &p.airdate {
            let n =
                self.show.seasons.iter().filter(|s| s.0 > 0 && s.1.as_ref().is_some_and(|a| a <= d)).map(|s| s.0).max();
            let Some(n) = n else { return Ok(None) };
            return Ok(self
                .load(t, n, lang)
                .await?
                .iter()
                .find(|e| e.airdate.as_deref() == Some(d))
                .map(|e| vec![e.clone()]));
        }
        let n = p.season.unwrap_or(1);
        if p.episodes.is_empty() {
            return Ok(None);
        }
        let mut out = vec![];
        for want in &p.episodes {
            let list = self.load(t, n, lang).await?;
            if let Some(e) = list.iter().find(|e| e.number == *want) {
                out.push(e.clone());
                continue;
            }
            // "Naruto - 60": absolute number counted across the regular seasons
            let past_end = n == 1 && list.iter().all(|e| e.number < *want);
            let mut found = None;
            if past_end {
                let mut left = *want as usize;
                let regular: Vec<u32> = self.show.seasons.iter().map(|s| s.0).filter(|s| *s > 0).collect();
                for s in regular {
                    let l = self.load(t, s, lang).await?;
                    if left <= l.len() {
                        found = l.get(left - 1).cloned();
                        break;
                    }
                    left -= l.len();
                }
            }
            match found {
                Some(e) => out.push(e),
                None => return Ok(None),
            }
        }
        Ok(Some(out))
    }
}

/// Apply one entry to a group of files.
pub async fn resolve(
    t: &Provider,
    kind: Kind,
    id: u64,
    files: &[&MediaFile],
    lang: &str,
    confidence: f64,
    confirmed: bool,
) -> Result<Vec<MatchResult>> {
    if kind == Kind::Movie {
        let info = t.movie(id, lang).await?;
        return Ok(files
            .iter()
            .map(|f| MatchResult::Matched { path: f.path.clone(), info: info.clone(), confidence, confirmed })
            .collect());
    }
    let mut d = ShowData { show: t.show(id, lang).await?, seasons: HashMap::new() };
    let mut out = vec![];
    for f in files {
        let p = &f.parsed;
        out.push(match d.episodes(t, p, lang).await {
            Ok(Some(episodes)) => MatchResult::Matched {
                path: f.path.clone(),
                info: MatchInfo { episodes, ..d.show.info.clone() },
                confidence,
                confirmed,
            },
            Ok(None) => {
                let what = p
                    .airdate
                    .clone()
                    .or_else(|| p.episodes.first().map(|e| format!("S{:02}E{e:02}", p.season.unwrap_or(1))))
                    .unwrap_or_else(|| "?".into());
                MatchResult::Failed {
                    path: f.path.clone(),
                    error: format!("{}: {what} – no such episode", d.show.info.name),
                }
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => MatchResult::Failed { path: f.path.clone(), error: e.to_string() },
        });
    }
    Ok(out)
}

/// Which service to ask, and how to reach it.
pub struct Services<'a> {
    pub movie: Source,
    pub tv: Source,
    /// The service was chosen for this run, so answers remembered from another one do not count.
    pub strict: bool,
    pub get: &'a (dyn Fn(Source) -> Result<Provider> + Sync),
}

async fn match_group(
    by: &Services<'_>,
    db: &Db,
    kind: Kind,
    files: &[&MediaFile],
    lang: &str,
) -> Result<Vec<MatchResult>> {
    let p = &files[0].parsed;
    if p.title.is_empty() {
        return Ok(files
            .iter()
            .map(|f| MatchResult::NotFound { path: f.path.clone(), query: f.stem.clone() })
            .collect());
    }
    let source = if kind == Kind::Movie { by.movie } else { by.tv };
    if let Some((s, id)) = db.confirmed(&confirm_key(kind, p))?.filter(|c| !by.strict || c.0 == source) {
        match (by.get)(s) {
            Ok(t) => return resolve(&t, kind, id, files, lang, 1.0, true).await,
            Err(Error::NotConfigured(_)) => {} // its key was removed since
            Err(e) => return Err(e),
        }
    }
    let t = &(by.get)(source)?;
    let c = find_candidates(t, kind, p, lang).await?;
    if c.is_empty() {
        return Ok(files
            .iter()
            .map(|f| MatchResult::NotFound { path: f.path.clone(), query: p.title.clone() })
            .collect());
    }
    if let Some(b) = decide(&c) {
        return resolve(t, kind, b.id, files, lang, b.score, false).await;
    }
    let query = p.year.map(|y| format!("{} ({y})", p.title)).unwrap_or(p.title.clone());
    Ok(files
        .iter()
        .map(|f| MatchResult::Ambiguous { path: f.path.clone(), query: query.clone(), candidates: c.clone() })
        .collect())
}

/// Match everything. Files that share a title are looked up once. Results keep the input order.
pub async fn match_files(
    by: &Services<'_>,
    db: &Db,
    files: &[MediaFile],
    mode: Mode,
    lang: &str,
    cancel: &CancellationToken,
    mut progress: impl FnMut(Progress),
) -> Result<Vec<MatchResult>> {
    let mut groups: BTreeMap<(Kind2, String), Vec<usize>> = BTreeMap::new();
    for (i, f) in files.iter().enumerate() {
        let k = kind_of(f, mode);
        groups.entry((Kind2(k == Kind::Episode), confirm_key(k, &f.parsed))).or_default().push(i);
    }
    let mut out: Vec<Option<MatchResult>> = vec![None; files.len()];
    let jobs = groups.into_iter().map(|((k, _), idx)| async move {
        let kind = if k.0 { Kind::Episode } else { Kind::Movie };
        let fs: Vec<&MediaFile> = idx.iter().map(|i| &files[*i]).collect();
        let r = match_group(by, db, kind, &fs, lang).await;
        (idx, r)
    });
    let mut s = stream::iter(jobs).buffer_unordered(6);
    let mut done = 0;
    loop {
        let next = tokio::select! { _ = cancel.cancelled() => return Err(Error::Cancelled), n = s.next() => n };
        let Some((idx, r)) = next else { break };
        done += idx.len() as u64;
        progress(Progress { done, total: files.len() as u64, label: files[idx[0]].parsed.title.clone() });
        match r {
            Ok(rs) => {
                for (i, r) in idx.into_iter().zip(rs) {
                    out[i] = Some(r)
                }
            }
            Err(e @ (Error::Auth { .. } | Error::NotConfigured(_) | Error::Db(_))) => return Err(e),
            Err(e) => {
                for i in idx {
                    out[i] = Some(MatchResult::Failed { path: files[i].path.clone(), error: e.to_string() })
                }
            }
        }
    }
    Ok(out.into_iter().flatten().collect())
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Kind2(bool);

#[cfg(test)]
mod tests {
    use super::*;
    fn cand(id: u64, n: &str, o: &str, y: Option<u16>, votes: u64) -> Candidate {
        Candidate {
            source: Source::Tmdb,
            id,
            kind: Kind::Movie,
            name: n.into(),
            original_name: o.into(),
            year: y,
            overview: String::new(),
            poster: None,
            country: vec![],
            votes,
            score: 0.0,
            aliases: vec![],
        }
    }
    fn pick(name: &str, mut c: Vec<Candidate>) -> Option<u64> {
        let p = crate::parse::parse_name(name, &[]);
        for x in c.iter_mut() {
            x.score = score(&p, x)
        }
        c.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.votes.cmp(&a.votes)));
        decide(&c).map(|c| c.id)
    }
    #[test]
    fn decisions() {
        assert_eq!(
            pick(
                "Inception.2010",
                vec![
                    cand(1, "Eredet", "Inception", Some(2010), 9),
                    cand(2, "Inception: The Cobol Job", "x", Some(2010), 5)
                ]
            ),
            Some(1)
        );
        // several films called Dune, no year: ask
        assert_eq!(
            pick("Dune", vec![cand(1, "Dune", "Dune", Some(2021), 13000), cand(2, "Dune", "Dune", Some(1984), 3000)]),
            None
        );
        assert_eq!(
            pick(
                "Dune.1984",
                vec![cand(1, "Dune", "Dune", Some(2021), 13000), cand(2, "Dune", "Dune", Some(1984), 3000)]
            ),
            Some(2)
        );
        // one clearly dominant entry
        assert_eq!(
            pick(
                "Firefly",
                vec![cand(1, "Firefly", "Firefly", Some(2002), 2000), cand(2, "Firefly", "Firefly", Some(2015), 3)]
            ),
            Some(1)
        );
        // wrong year is never accepted silently
        assert_eq!(pick("A.tanu.1969", vec![cand(1, "A tanú", "A tanú", Some(1979), 50)]), None);
        assert_eq!(pick("Game.of.Thrones", vec![cand(1, "The Game", "The Game", None, 9999)]), None);
    }
}
