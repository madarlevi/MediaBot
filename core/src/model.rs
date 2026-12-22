use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Movie,
    Episode,
}

/// Where titles come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    Tmdb,
    Tvdb,
}
impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Tmdb => "TMDB",
            Source::Tvdb => "TheTVDB",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub kind: Kind,
    pub title: String,
    pub year: Option<u16>,
    pub season: Option<u32>,
    pub episodes: Vec<u32>,
    pub airdate: Option<String>,
    pub episode_title: Option<String>,
    pub country: Option<String>,
    pub resolution: Option<String>,
    pub source: Option<String>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub group: Option<String>,
    /// Language suffix of subtitle files, e.g. "hu" or "hu.forced".
    pub sub_lang: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaFile {
    pub path: String,
    /// File name without extension.
    pub stem: String,
    pub ext: String,
    pub size: u64,
    pub is_subtitle: bool,
    pub parsed: Parsed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EpisodeInfo {
    pub season: u32,
    pub number: u32,
    pub title: String,
    pub airdate: Option<String>,
    pub overview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchInfo {
    pub source: Source,
    /// The entry's number in `source`.
    pub id: u64,
    pub kind: Kind,
    pub tmdb_id: Option<u64>,
    pub tvdb_id: Option<u64>,
    pub imdb_id: Option<String>,
    pub name: String,
    pub original_name: String,
    pub year: Option<u16>,
    pub overview: String,
    pub poster: Option<String>,
    pub genres: Vec<String>,
    pub rating: f64,
    pub director: Option<String>,
    pub certification: Option<String>,
    pub runtime: Option<u32>,
    pub episodes: Vec<EpisodeInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    #[serde(default)]
    pub source: Source,
    pub id: u64,
    pub kind: Kind,
    pub name: String,
    pub original_name: String,
    pub year: Option<u16>,
    pub overview: String,
    pub poster: Option<String>,
    pub country: Vec<String>,
    pub votes: u64,
    pub score: f64,
    /// Same work's titles in the other languages that were searched.
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[allow(clippy::large_enum_variant)] // almost every value is Matched, so boxing would not save anything
pub enum MatchResult {
    Matched { path: String, info: MatchInfo, confidence: f64, confirmed: bool },
    Ambiguous { path: String, query: String, candidates: Vec<Candidate> },
    NotFound { path: String, query: String },
    Failed { path: String, error: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    pub label: String,
}
