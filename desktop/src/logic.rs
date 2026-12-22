//! Window logic without any drawing: rows, selection, settings and formatting.
use mediabot_core::{
    matcher::{self, Mode},
    model::*,
    ops::{key, Action, Status},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::commands::PreviewRow;

#[derive(Clone)]
pub struct Row {
    pub file: MediaFile,
    pub result: Option<MatchResult>,
    pub info: Option<MatchInfo>,
    pub confidence: f64,
    pub confirmed: bool,
    pub override_name: Option<String>,
    pub checked: bool,
    pub preview: Option<PreviewRow>,
}
impl Row {
    pub fn new(file: MediaFile) -> Self {
        Row {
            file,
            result: None,
            info: None,
            confidence: 0.0,
            confirmed: false,
            override_name: None,
            checked: true,
            preview: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    /// "auto", "movie" or "episode"
    pub mode: String,
    pub format: String,
    pub action: Action,
    pub dest: String,
    pub lang: String,
    /// `None`: the service from the settings
    #[serde(default)]
    pub source: Option<Source>,
}
/// A file name format somebody saved under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NameFormat {
    pub name: String,
    pub kind: Kind,
    pub format: String,
}
/// Stored as the same JSON as in version 1, so existing settings keep working.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// "en", "hu", or "system"
    pub ui: String,
    pub meta_lang: String,
    pub movie_format: String,
    pub tv_format: String,
    pub action: Action,
    pub movie_dest: String,
    pub tv_dest: String,
    pub recursive: bool,
    pub sub_langs: Vec<String>,
    pub sub_utf8: bool,
    pub ffprobe_path: String,
    pub presets: Vec<Preset>,
    pub formats: Vec<NameFormat>,
    pub movie_source: Source,
    pub tv_source: Source,
    pub remember: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings::new("en-US")
    }
}
impl Settings {
    /// What a new installation starts with on a system in this language, for example "hu-HU" or "en-GB".
    pub fn new(locale: &str) -> Self {
        let hu = is_hungarian(locale);
        let own = |en: &'static str, hungarian: &'static str| if hu { hungarian } else { en };
        let two = |l: &str| l.split(['-', '_']).next().unwrap_or("").to_lowercase();
        let meta = LANGS.iter().find(|l| two(l.0) == two(locale)).map_or("en-US", |l| l.0);
        let p = |name: &str, mode: &str, format: &str, action| Preset {
            name: name.into(),
            mode: mode.into(),
            format: format.into(),
            action,
            dest: String::new(),
            lang: meta.into(),
            source: None,
        };
        let f = |name: &str, kind, format: &str| NameFormat { name: name.into(), kind, format: format.into() };
        const TITLE: &str = "{n.ascii().colon(' ').space('.')}";
        const DETAILS: &str = "<.{audio}><.{vf}><.{source}><.{ac}.{channels}><.{vc}><-{group}>";
        Settings {
            ui: "system".into(),
            meta_lang: meta.into(),
            movie_format: "{n} ({y})/{n} ({y})".into(),
            tv_format: "{n}/Season {s.pad(2)}/{n} - {s00e00}< - {t}>".into(),
            action: Action::Rename,
            movie_dest: String::new(),
            tv_dest: String::new(),
            recursive: true,
            sub_langs: if hu { vec!["hu".into(), "en".into()] } else { vec!["en".into()] },
            sub_utf8: true,
            ffprobe_path: String::new(),
            remember: true,
            movie_source: Source::Tmdb,
            tv_source: Source::Tmdb,
            formats: vec![
                f("Release", Kind::Movie, &format!("{TITLE}.{{y}}{DETAILS}")),
                f("Release", Kind::Episode, &format!("{TITLE}.{{s00e00}}{DETAILS}")),
            ],
            presets: vec![
                p(
                    own("Plex – movies", "Plex – filmek"),
                    "movie",
                    "Movies/{n} ({y}) {{tmdb-{tmdbid}}}/{n} ({y})",
                    Action::Move,
                ),
                p(
                    own("Plex – series", "Plex – sorozatok"),
                    "episode",
                    "TV Shows/{n} ({y})/Season {s.pad(2)}/{n} - {s00e00}< - {t}>",
                    Action::Move,
                ),
                p(
                    own("Dots, no accents", "Pontozott, ékezet nélkül"),
                    "auto",
                    "{n.ascii().space('.')}<.{s00e00}>.{y}",
                    Action::Rename,
                ),
            ],
        }
    }
}
pub const UI_LANGS: [&str; 3] = ["system", "en", "hu"];
pub fn is_hungarian(locale: &str) -> bool {
    locale.split(['-', '_']).next().is_some_and(|l| l.eq_ignore_ascii_case("hu"))
}
/// Stored values over the defaults, one by one: a damaged value does not lose the others.
pub fn load_settings(json: Option<&str>, locale: &str) -> Settings {
    let mut all = serde_json::to_value(Settings::new(locale)).unwrap();
    if let Some(serde_json::Value::Object(stored)) = json.and_then(|j| serde_json::from_str(j).ok()) {
        for (k, v) in stored {
            if all.get(&k).is_none() {
                continue;
            }
            let old = std::mem::replace(&mut all[&k], v);
            if serde_json::from_value::<Settings>(all.clone()).is_err() {
                all[&k] = old;
            }
        }
    }
    serde_json::from_value(all).unwrap()
}

pub fn add_files(rows: &mut Vec<Row>, files: Vec<MediaFile>) {
    let mut seen: HashSet<String> = rows.iter().map(|r| key(&r.file.path)).collect();
    rows.extend(files.into_iter().filter(|f| seen.insert(key(&f.path))).map(Row::new));
}
fn path_of(r: &MatchResult) -> &str {
    match r {
        MatchResult::Matched { path, .. }
        | MatchResult::Ambiguous { path, .. }
        | MatchResult::NotFound { path, .. }
        | MatchResult::Failed { path, .. } => path,
    }
}
pub fn apply_results(rows: &mut [Row], results: Vec<MatchResult>) {
    let mut by: HashMap<String, MatchResult> = results.into_iter().map(|r| (path_of(&r).to_string(), r)).collect();
    for row in rows {
        let Some(r) = by.remove(&row.file.path) else { continue };
        row.override_name = None;
        if let MatchResult::Matched { info, confidence, confirmed, .. } = &r {
            (row.info, row.confidence, row.confirmed) = (Some(info.clone()), *confidence, *confirmed);
        } else {
            (row.info, row.confidence, row.confirmed, row.preview) = (None, 0.0, false, None);
        }
        row.result = Some(r);
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// Several entries fit.
    Ambiguous,
    NotFound,
    /// The user wants to type the title.
    Asked,
}
#[derive(Clone)]
pub struct Group {
    pub why: Why,
    pub source: Source,
    pub kind: Kind,
    pub query: String,
    pub files: Vec<MediaFile>,
    pub candidates: Vec<Candidate>,
}
/// One question per title, however many files share it. `source` is the service that was asked for each kind.
pub fn questions<'a>(
    rows: impl Iterator<Item = &'a Row>,
    mode: Mode,
    asked: bool,
    source: impl Fn(Kind) -> Source,
) -> Vec<Group> {
    let (mut out, mut at): (Vec<Group>, HashMap<_, usize>) = Default::default();
    for r in rows {
        let kind = matcher::kind_of(&r.file, mode);
        let p = &r.file.parsed;
        let (why, query, candidates) = match &r.result {
            _ if asked => (Why::Asked, if p.title.is_empty() { &r.file.stem } else { &p.title }, vec![]),
            Some(MatchResult::Ambiguous { query, candidates, .. }) => (Why::Ambiguous, query, candidates.clone()),
            Some(MatchResult::NotFound { query, .. }) => (Why::NotFound, query, vec![]),
            _ => continue,
        };
        let source = candidates.first().map_or_else(|| source(kind), |c| c.source);
        let i = *at.entry((kind, query.clone(), p.year, p.country.clone())).or_insert_with(|| {
            out.push(Group { why, source, kind, query: query.clone(), files: vec![], candidates });
            out.len() - 1
        });
        out[i].files.push(r.file.clone());
    }
    out
}
/// What pressing "Rename" would do; indexes into the rows.
#[derive(Default, Debug, PartialEq)]
pub struct Summary {
    pub ready: Vec<usize>,
    pub bad: Vec<usize>,
    pub unchanged: usize,
    pub excluded: usize,
}
pub fn summarize(rows: &[Row]) -> Summary {
    let mut s = Summary::default();
    for (i, r) in rows.iter().enumerate() {
        match r.preview.as_ref().filter(|_| r.checked).and_then(|p| p.status) {
            None => s.excluded += 1,
            Some(Status::Ready) => s.ready.push(i),
            Some(Status::Unchanged) => s.unchanged += 1,
            Some(_) => s.bad.push(i),
        }
    }
    s
}
/// Explorer-style selection.
#[derive(Default, Clone)]
pub struct Selection {
    pub set: BTreeSet<usize>,
    pub anchor: Option<usize>,
}
impl Selection {
    pub fn click(&mut self, i: usize, ctrl: bool, shift: bool) {
        if let (true, Some(a)) = (shift, self.anchor) {
            if !ctrl {
                self.set.clear()
            }
            self.set.extend(a.min(i)..=a.max(i));
            return;
        }
        if ctrl {
            if !self.set.remove(&i) {
                self.set.insert(i);
            }
        } else {
            self.set = [i].into();
        }
        self.anchor = Some(i);
    }
    pub fn first(&self) -> Option<usize> {
        self.set.first().copied()
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
}
/// "1,2 / 4-6" style episode numbers, without repeats.
pub fn parse_episodes(s: &str) -> Vec<u32> {
    let mut out = vec![];
    for part in s.split(|c: char| c.is_whitespace() || ",&+".contains(c)) {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let num = |x: &str| (x.len() <= 4 && x.bytes().all(|b| b.is_ascii_digit())).then(|| x.parse().ok()).flatten();
        let (Some(a), Some(b)) = (num(a), num(b)) else { continue };
        for i in a..=u32::min(b, a + 50) {
            if !out.contains(&i) {
                out.push(i)
            }
        }
    }
    out
}
/// "Title (1999)" becomes the title and the year.
pub fn split_year(q: &str) -> (&str, Option<u16>) {
    let q = q.trim();
    q.strip_suffix(')')
        .and_then(|x| x.rsplit_once('('))
        .filter(|(_, y)| y.len() == 4)
        .and_then(|(t, y)| Some((t.trim(), Some(y.parse().ok()?))))
        .unwrap_or((q, None))
}
/// "Title S01E02" or "Title 1x02".
pub fn split_episode(q: &str) -> Option<(&str, u32, u32)> {
    let q = q.trim();
    let digits = |s: &str| s.bytes().rev().take_while(u8::is_ascii_digit).count();
    let e = digits(q);
    let rest = &q[..q.len() - e];
    let rest2 = rest.strip_suffix(['x', 'X', 'e', 'E'])?;
    let s = digits(rest2);
    if !(1..=3).contains(&e) || !(1..=2).contains(&s) {
        return None;
    }
    let title = &rest2[..rest2.len() - s];
    let title = title.strip_suffix(['s', 'S']).unwrap_or(title).trim();
    Some((title, rest2[rest2.len() - s..].parse().ok()?, q[q.len() - e..].parse().ok()?))
}
pub fn uses_probe(f: &str) -> bool {
    ["vf", "vc", "ac", "resolution", "channels", "audio"].iter().any(|v| {
        f.match_indices(&format!("{{{v}"))
            .any(|(i, m)| !f[i + m.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}
pub fn fmt_size(n: u64) -> String {
    let (mut x, mut i) = (n as f64, 0);
    while x >= 1024.0 && i < 4 {
        x /= 1024.0;
        i += 1
    }
    let u = ["B", "KB", "MB", "GB", "TB"][i];
    if i > 0 && x < 100.0 {
        format!("{x:.1} {u}")
    } else {
        format!("{x:.0} {u}")
    }
}
pub fn fmt_duration(s: f64) -> String {
    let t = s.round() as u64;
    format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}
pub fn base_name(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}
pub fn dir_name(p: &str) -> &str {
    p.rfind(['/', '\\']).map_or(p, |i| &p[..i])
}
pub fn title_year(name: &str, year: Option<u16>) -> String {
    year.map_or(name.into(), |y| format!("{name} ({y})"))
}
pub fn ep_label(i: &MatchInfo) -> String {
    if i.kind == Kind::Movie {
        return title_year(&i.name, i.year);
    }
    let e: Vec<_> = i.episodes.iter().map(|e| format!("{}x{:02} - {}", e.season, e.number, e.title)).collect();
    format!("{} - {}", i.name, e.join(" & "))
}
pub fn mode_of(s: &str) -> Mode {
    match s {
        "movie" => Mode::Movie,
        "episode" => Mode::Episode,
        _ => Mode::Auto,
    }
}
pub const LANGS: &[(&str, &str)] = &[
    ("hu-HU", "Magyar"),
    ("en-US", "English"),
    ("de-DE", "Deutsch"),
    ("fr-FR", "Français"),
    ("es-ES", "Español"),
    ("it-IT", "Italiano"),
    ("ro-RO", "Română"),
    ("sk-SK", "Slovenčina"),
    ("ja-JP", "日本語"),
];

/// Texts in both languages: key -> [English, Hungarian].
pub struct Texts(HashMap<String, [String; 2]>);
impl Texts {
    pub fn load() -> Self {
        Texts(serde_json::from_str(include_str!("../i18n.json")).expect("i18n.json"))
    }
    pub fn get(&self, key: &str, hungarian: bool) -> &str {
        self.0.get(key).map_or("", |t| &t[hungarian as usize])
    }
    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
}
/// The system words its errors in its own language; the usual ones have a text in the language of the program.
pub fn read_error(e: &str) -> Option<&'static str> {
    match e.rsplit_once("(os error ")?.1.split(')').next()? {
        "2" | "3" => Some("r_missingSource"),
        "5" | "13" | "32" => Some("r_unreadableSource"),
        _ => None,
    }
}
/// "1 file" instead of "1 files" in English texts.
pub fn singular(text: &str, vars: &[(&str, String)]) -> String {
    let mut t = text.to_string();
    for (k, _) in vars.iter().filter(|v| v.1 == "1") {
        for (many, one) in [
            ("files", "file"),
            ("operations", "operation"),
            ("downloads", "download"),
            ("entries", "entry"),
            ("videos", "video"),
            ("groups", "group"),
            ("errors", "error"),
        ] {
            t = t.replace(&format!("{{{k}}} {many}"), &format!("{{{k}}} {one}"));
        }
    }
    t
}
/// Fills `{name}` places in one pass, so a value containing braces is never expanded again.
pub fn fill(text: &str, vars: &[(&str, String)]) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        match rest.find('}').and_then(|e| Some((e, vars.iter().find(|v| v.0 == &rest[1..e])?))) {
            Some((e, v)) => {
                out.push_str(&v.1);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use mediabot_core::scan::media_file;
    fn file(p: &str) -> MediaFile {
        media_file(std::path::Path::new(p), 1)
    }
    fn preview(status: Status) -> Option<PreviewRow> {
        Some(PreviewRow { name: None, target: None, status: Some(status), reason: None })
    }
    fn candidate(id: u64) -> Candidate {
        serde_json::from_value(serde_json::json!({"id": id, "kind": "movie", "name": "Dune", "originalName": "Dune",
            "year": 2021, "overview": "", "poster": null, "country": [], "votes": 1, "score": 0.5}))
        .unwrap()
    }

    #[test]
    fn files_are_added_once() {
        let mut r = vec![];
        add_files(&mut r, vec![file("D:/a.mkv"), file("D:/A.mkv"), file("D:/b.mkv")]);
        add_files(&mut r, vec![file("d:/B.mkv")]);
        assert_eq!(r.len(), if cfg!(windows) { 2 } else { 4 });
    }
    #[test]
    fn results_and_questions() {
        let mut r = vec![];
        add_files(&mut r, vec![file("D:/Dune.a.mkv"), file("D:/Dune.b.mkv"), file("D:/x.mkv")]);
        r[0].override_name = Some("kept?".into());
        let amb = |p: &str| MatchResult::Ambiguous {
            path: p.into(),
            query: "Dune".into(),
            candidates: vec![candidate(1), candidate(2)],
        };
        apply_results(&mut r, vec![amb("D:/Dune.a.mkv"), amb("D:/Dune.b.mkv")]);
        assert!(r[0].override_name.is_none() && r[2].result.is_none());
        r[2].result = Some(MatchResult::NotFound { path: "D:/x.mkv".into(), query: "x".into() });
        let g = questions(r.iter(), Mode::Auto, false, |_| Source::Tvdb);
        assert_eq!((g.len(), g[0].files.len(), g[0].candidates.len(), g[0].source), (2, 2, 2, Source::Tmdb));
        assert_eq!((g[1].why, g[1].query.as_str(), g[1].source), (Why::NotFound, "x", Source::Tvdb));
        let g = questions(r.iter(), Mode::Episode, true, |_| Source::Tmdb);
        assert!(g.iter().all(|g| g.why == Why::Asked && g.kind == Kind::Episode && g.candidates.is_empty()));
    }
    #[test]
    fn saved_formats() {
        use mediabot_core::template;
        let s = Settings::new("hu-HU");
        assert!(s.formats.iter().all(|f| template::compile(&f.format).is_ok() && uses_probe(&f.format)));
        // settings of version 1 know neither formats nor services
        let old = r#"{"presets":[{"name":"a","mode":"auto","format":"{n}","action":"copy","dest":"","lang":"en-US"}]}"#;
        let l = load_settings(Some(old), "en-US");
        assert_eq!((l.presets.len(), l.presets[0].source, l.formats.len()), (1, None, 2));
        let f = file("D:/Dűne.Második.rész.2024.1080p.WEB-DL.x264-GRP.mkv");
        let name = template::compile(&s.formats[0].format).unwrap().render(&template::vars(&f, None, None, 1)).unwrap();
        assert!(name.starts_with("Dune.Masodik.resz.2024.1080p.") && name.ends_with("-GRP"), "{name}");
    }
    #[test]
    fn only_checked_ready_files_run() {
        let mut r: Vec<Row> = (0..5).map(|i| Row::new(file(&format!("D:/{i}.mkv")))).collect();
        r[0].preview = preview(Status::Ready);
        r[1].preview = preview(Status::Conflict);
        r[2].preview = preview(Status::Unchanged);
        r[3].preview = preview(Status::Ready);
        r[3].checked = false;
        assert_eq!(summarize(&r), Summary { ready: vec![0], bad: vec![1], unchanged: 1, excluded: 2 });
    }
    #[test]
    fn selection_like_explorer() {
        let mut s = Selection::default();
        s.click(2, false, false);
        s.click(5, false, true);
        assert_eq!(s.set, (2..=5).collect());
        s.click(3, true, false);
        s.click(9, true, false);
        assert_eq!(s.set, [2, 4, 5, 9].into());
        s.click(0, false, true);
        assert_eq!(s.set, (0..=9).collect());
        s.click(1, false, false);
        assert_eq!(s.set, [1].into());
    }
    #[test]
    fn settings_survive_damage() {
        let d = Settings::new("hu-HU");
        let load_settings = |j| load_settings(j, "hu-HU");
        assert_eq!(load_settings(None), d);
        assert_eq!(load_settings(Some("{broken")), d);
        let s = load_settings(Some(r#"{"ui":"en","recursive":"yes","action":"burn","movieFormat":"{n}","old":1}"#));
        assert_eq!((s.ui.as_str(), s.recursive, s.action, s.movie_format.as_str()), ("en", true, d.action, "{n}"));
        assert_eq!(load_settings(Some(&serde_json::to_string(&s).unwrap())), s);
    }
    #[test]
    fn a_new_installation_follows_the_system() {
        let of = |l: &str| {
            let s = Settings::new(l);
            assert_eq!((s.ui.as_str(), &s.presets[0].lang), ("system", &s.meta_lang));
            (s.meta_lang, s.sub_langs.concat(), s.presets[0].name.clone())
        };
        let v = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(of("hu"), v("hu-HU", "huen", "Plex – filmek"));
        assert_eq!(of("en-GB"), v("en-US", "en", "Plex – movies"));
        assert_eq!(of("de-AT"), v("de-DE", "en", "Plex – movies"));
        assert_eq!(of("C"), of("en-US"));
        assert!(is_hungarian("hu-HU") && is_hungarian("HU_hu") && !is_hungarian("hur") && !is_hungarian(""));
        // whoever already uses a language keeps it
        assert_eq!(load_settings(Some(r#"{"ui":"hu"}"#), "en-US").ui, "hu");
    }
    #[test]
    fn system_errors_are_translated() {
        assert_eq!(read_error("A rendszer nem találja a megadott fájlt. (os error 2)"), Some("r_missingSource"));
        assert_eq!(read_error("Permission denied (os error 13)"), Some("r_unreadableSource"));
        assert_eq!((read_error("disk full (os error 112)"), read_error("bad line")), (None, None));
    }
    #[test]
    fn one_file_is_not_files() {
        let one = [("n", "1".to_string())];
        assert_eq!(fill(&singular("Undone: {n} files", &one), &one), "Undone: 1 file");
        let many = [("n", "11".to_string())];
        assert_eq!(fill(&singular("{n} files", &many), &many), "11 files");
    }
    #[test]
    fn typed_input() {
        assert_eq!(parse_episodes("1, 3-5 & 4 x 7-"), [1, 3, 4, 5]);
        assert_eq!(parse_episodes("1-9999").len(), 51);
        assert_eq!(split_year("Dune (2021) "), ("Dune", Some(2021)));
        assert_eq!(split_year("Movie (cut)"), ("Movie (cut)", None));
        assert_eq!(split_episode("Firefly S01E02"), Some(("Firefly", 1, 2)));
        assert_eq!(split_episode("Árvíz 1x02"), Some(("Árvíz", 1, 2)));
        assert_eq!(split_episode("Apollo 13"), None);
        assert_eq!(split_episode(""), None);
    }
    #[test]
    fn formatting() {
        assert!(uses_probe("{n} {vf}") && uses_probe("{ac.upper()}") && !uses_probe("{n} {source}"));
        assert!(!uses_probe("{vfx}"));
        assert_eq!(
            (fmt_size(500), fmt_size(1536), fmt_size(5 << 30)),
            ("500 B".into(), "1.5 KB".into(), "5.0 GB".into())
        );
        assert_eq!(fmt_duration(3725.4), "1:02:05");
        assert_eq!((base_name("D:\\a/b.mkv"), dir_name("D:\\a/b.mkv")), ("b.mkv", "D:\\a"));
        assert_eq!(fill("{a} / {n} {x}", &[("a", "{n}".into()), ("n", "2".into())]), "{n} / 2 {x}");
    }
    #[test]
    fn every_text_has_both_languages_and_the_same_places() {
        let places = |s: &str| {
            let mut v: Vec<String> = s.split('{').skip(1).filter_map(|x| Some(x.split_once('}')?.0.into())).collect();
            v.sort();
            v
        };
        for (k, [en, hu]) in Texts::load().0 {
            assert!(!en.is_empty() && !hu.is_empty(), "{k}");
            assert_eq!(places(&en), places(&hu), "{k}");
        }
    }
}
