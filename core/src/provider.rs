//! One face for the services that know titles, and the identifiers people paste.
use crate::{
    model::*,
    tmdb::{Show, Tmdb},
    tvdb::Tvdb,
    Error, Result,
};
use regex::Regex;
use std::sync::{Arc, LazyLock};

#[derive(Clone)]
pub enum Provider {
    Tmdb(Arc<Tmdb>),
    Tvdb(Arc<Tvdb>),
}
impl Provider {
    pub fn source(&self) -> Source {
        match self {
            Provider::Tmdb(_) => Source::Tmdb,
            Provider::Tvdb(_) => Source::Tvdb,
        }
    }
    pub async fn search(&self, kind: Kind, query: &str, y: Option<u16>, lang: &str) -> Result<Vec<Candidate>> {
        match self {
            Provider::Tmdb(p) => p.search(kind, query, y, lang).await,
            Provider::Tvdb(p) => p.search(kind, query, y, lang).await,
        }
    }
    pub async fn movie(&self, id: u64, lang: &str) -> Result<MatchInfo> {
        match self {
            Provider::Tmdb(p) => p.movie(id, lang).await,
            Provider::Tvdb(p) => p.movie(id, lang).await,
        }
    }
    pub async fn show(&self, id: u64, lang: &str) -> Result<Show> {
        match self {
            Provider::Tmdb(p) => p.show(id, lang).await,
            Provider::Tvdb(p) => p.show(id, lang).await,
        }
    }
    pub async fn season(&self, id: u64, n: u32, lang: &str) -> Result<Vec<EpisodeInfo>> {
        match self {
            Provider::Tmdb(p) => p.season(id, n, lang).await,
            Provider::Tvdb(p) => p.season(id, n, lang).await,
        }
    }
    /// Entries with this IMDb id, the wanted kind first.
    async fn by_imdb(&self, id: &str, kind: Kind, lang: &str) -> Result<Vec<Candidate>> {
        let mut r = match self {
            Provider::Tmdb(p) => p.by_imdb(id, lang).await?,
            Provider::Tvdb(p) => p.by_imdb(id).await?,
        };
        r.sort_by_key(|c| c.kind != kind);
        Ok(r)
    }
    async fn by_id(&self, kind: Kind, id: u64, lang: &str) -> Result<Vec<Candidate>> {
        let info =
            if kind == Kind::Movie { self.movie(id, lang).await } else { self.show(id, lang).await.map(|s| s.info) };
        match info {
            Ok(i) => Ok(vec![Candidate {
                source: self.source(),
                id,
                kind,
                name: i.name,
                original_name: i.original_name,
                year: i.year,
                overview: i.overview,
                poster: i.poster,
                country: vec![],
                votes: 0,
                score: 1.0,
                aliases: vec![],
            }]),
            Err(Error::Api { status: 404, .. }) => Ok(vec![]),
            Err(e) => Err(e),
        }
    }
}

/// What someone typed or pasted to name one exact entry.
#[derive(Debug, Clone, PartialEq)]
pub enum Id {
    /// A bare number: an entry of the service that is selected.
    Number(u64),
    Of(Source, Option<Kind>, u64),
    TvdbPage(Kind, String),
    Imdb(String),
}
impl Id {
    /// `bare`: accept a number alone. Off for titles, because "1917" and "300" are films.
    pub fn parse(text: &str, bare: bool) -> Option<Id> {
        static TMDB: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)themoviedb\.org/(?:\w\w(?:-\w\w)?/)?(movie|tv)/(\d+)").unwrap());
        static TVDB: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)thetvdb\.com/(?:dereferrer/)?(movie|series)s?/([\w-]+)").unwrap());
        static IMDB: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)(?:^|imdb\.com/(?:\w\w/)?title/|^imdb[:\s-]\s*)(tt\d{5,10})(?:$|[/?#])").unwrap()
        });
        static PREFIX: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^(tmdb|tvdb)(?:id)?\s*[:=-]\s*(\d+)$").unwrap());
        let t = text.trim().trim_matches(['{', '}', '[', ']']).trim();
        let kind = |k: &str| if k.eq_ignore_ascii_case("movie") { Kind::Movie } else { Kind::Episode };
        if let Some(c) = IMDB.captures(t) {
            return Some(Id::Imdb(c[1].to_lowercase()));
        }
        if let Some(c) = PREFIX.captures(t) {
            let source = if c[1].eq_ignore_ascii_case("tmdb") { Source::Tmdb } else { Source::Tvdb };
            return Some(Id::Of(source, None, c[2].parse().ok()?));
        }
        if let Some(c) = TMDB.captures(t) {
            return Some(Id::Of(Source::Tmdb, Some(kind(&c[1])), c[2].parse().ok()?));
        }
        if let Some(c) = TVDB.captures(t) {
            let k = kind(&c[1]);
            return Some(match c[2].parse() {
                Ok(n) => Id::Of(Source::Tvdb, Some(k), n),
                Err(_) => Id::TvdbPage(k, c[2].to_lowercase()),
            });
        }
        if bare && !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
            return t.parse().ok().map(Id::Number);
        }
        None
    }
    /// The service this can only be looked up in, if any.
    pub fn source(&self) -> Option<Source> {
        match self {
            Id::Of(s, ..) => Some(*s),
            Id::TvdbPage(..) => Some(Source::Tvdb),
            _ => None,
        }
    }
    /// Look the entry up; `p` must be the service from [`Id::source`] when that is set.
    pub async fn find(&self, p: &Provider, kind: Kind, lang: &str) -> Result<Vec<Candidate>> {
        match (self, p) {
            (Id::Number(id), _) => p.by_id(kind, *id, lang).await,
            (Id::Of(_, k, id), _) => p.by_id(k.unwrap_or(kind), *id, lang).await,
            (Id::Imdb(id), _) => p.by_imdb(id, kind, lang).await,
            (Id::TvdbPage(k, slug), Provider::Tvdb(t)) => t.by_slug(*k, slug).await,
            (Id::TvdbPage(..), _) => Ok(vec![]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers() {
        let p = |t| Id::parse(t, false);
        let of = |s, k, n| Some(Id::Of(s, k, n));
        assert_eq!(p(" tmdb:603 "), of(Source::Tmdb, None, 603));
        assert_eq!(p("{tvdb-81189}"), of(Source::Tvdb, None, 81189));
        assert_eq!(p("[tmdbid=603]"), of(Source::Tmdb, None, 603));
        assert_eq!(
            p("https://www.themoviedb.org/movie/603-the-matrix?language=hu"),
            of(Source::Tmdb, Some(Kind::Movie), 603)
        );
        assert_eq!(p("themoviedb.org/tv/1396"), of(Source::Tmdb, Some(Kind::Episode), 1396));
        assert_eq!(
            p("https://thetvdb.com/series/Breaking-Bad"),
            Some(Id::TvdbPage(Kind::Episode, "breaking-bad".into()))
        );
        assert_eq!(p("https://www.thetvdb.com/movies/inception"), Some(Id::TvdbPage(Kind::Movie, "inception".into())));
        assert_eq!(p("https://thetvdb.com/dereferrer/series/81189"), of(Source::Tvdb, Some(Kind::Episode), 81189));
        for t in ["tt0903747", "https://www.imdb.com/title/tt0903747/?ref_=x", "imdb:TT0903747"] {
            assert_eq!(p(t), Some(Id::Imdb("tt0903747".into())), "{t}");
        }
        // titles stay titles
        for t in ["1917", "300", "Matilda", "tt", "Movie 43", "Apollo 13", "", "tmdb:", "letter tt0903747"] {
            assert_eq!(p(t), None, "{t}");
        }
        assert_eq!(Id::parse("1917", true), Some(Id::Number(1917)));
        assert_eq!(Id::parse("99999999999999999999999", true), None);
    }
}
