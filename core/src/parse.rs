//! File name parser: turns release-style names into structured hints.
use crate::model::{Kind, Parsed};
use regex::Regex;
use std::{path::Path, sync::LazyLock};

macro_rules! re {
    ($name:ident, $s:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
    };
}
re!(SXE, r"(?i)\bS(\d{1,2})[ ._-]*E[Pp]?(\d{1,3})((?:[ ._]*-?[ ._]*E\d{1,3}|-\d{1,3})*)(?:v\d)?\b");
re!(NXN, r"(?i)\b(\d{1,2})x(\d{2,3})((?:-(?:\d{1,2}x)?\d{2,3}|x\d{2,3})*)\b");
re!(WORDY, r"(?i)\bseason[ ._]*(\d{1,2})[ ._,-]*episode[ ._]*(\d{1,3})\b");
re!(HUNGARIAN, r"(?i)\b(\d{1,2})[ ._]*(?:évad|evad)[ ._,-]*(\d{1,3})[ ._]*(?:rész|resz|epizód|epizod)");
re!(DATE, r"\b((?:19|20)\d{2})[ ._-](0[1-9]|1[0-2])[ ._-](0[1-9]|[12]\d|3[01])\b");
re!(ABSOLUTE, r"(?i)[ ._]-[ ._](?:e|ep[ ._]?)?(\d{2,3})(?:v\d)?(?:$|[ ._\[(-])");
re!(LEADING_EP, r"(?i)^(?:e|ep[ ._]?)?(\d{1,3})(?:$|[ ._-]+)");
re!(SEASON_DIR, r"(?i)^(?:(?:season|series|s|évad|evad)[ ._]*(\d{1,2})|(\d{1,2})[ ._]*(?:évad|evad|season))$");
re!(SEASON_IN_DIR, r"(?i)[ ._(-]+(?:S(\d{1,2})|season[ ._]*(\d{1,2})|(\d{1,2})[ ._]*[ée]vad)\b.*$");
re!(YEAR, r"\b(18[89]\d|19\d{2}|20\d{2})\b");
re!(NUM, r"\d{1,3}");
re!(
    TECH,
    r"(?i:\b(?:4320p|2160p|1440p|1080[pi]|720[pi]|576[pi]|480[pi]|4k|uhd|blu-?ray|bdrip|brrip|bdremux|remux|dvd-?rip|dvd(?:5|9|scr)|hd-?rip|web-?dl|web-?rip|hdtv|pdtv|dsr|tvrip|x\.?26[45]|h[ .]?26[45]|hevc|avc|av1|xvid|divx|10bit|hdr10?|proper|repack|unrated|extended|remastered|dts(?:-?hd)?|truehd|atmos|e?ac-?3|ddp?[ .]?[257][ .][01]|aac|dubbed|subbed|multi)\b)|\b(?:HUN|HUNGARIAN|ENG|WEB|DV|CAM|NF|AMZN|DSNP|INTERNAL|READNFO|RETAIL|LIMITED)\b"
);
re!(RES, r"(?i)\b(4320p|2160p|1440p|1080[pi]|720[pi]|576[pi]|480[pi])\b");
re!(UHD4K, r"(?i)\b(4k|uhd)\b");
re!(
    SOURCE,
    r"(?i:\b(blu-?ray|bdrip|brrip|bdremux|remux|dvd-?rip|hd-?rip|web-?dl|web-?rip|hdtv|pdtv|tvrip|dvdscr)\b)|\b(WEB)\b"
);
re!(VCODEC, r"(?i)\b(x\.?264|x\.?265|h[ .]?264|h[ .]?265|hevc|avc|av1|xvid|divx)\b");
re!(ACODEC, r"(?i)\b(dts-?hd|dts|truehd|e-?ac-?3|ac-?3|aac|flac|mp3|ddp|dd)");
re!(GROUP, r"-([A-Za-z0-9]{2,20})(?:\[[^\]]*\])?$");
re!(BRACKET_PREFIX, r"^(?:\[[^\]]{1,40}\][ ._-]*)+");
re!(SITE_PREFIX, r"(?i)^(?:www[ ._])[a-z0-9-]+[ ._][a-z]{2,4}[ ._]*-?[ ._]*");
re!(COUNTRY, r"(?:[ (]+)(US|UK|AU|NZ|CA)\)?$");
re!(
    SUB_LANG,
    r"(?i)[._ -]\(?(hu|hun|hungarian|magyar|en|eng|english|de|ger|deu|german|fr|fre|fra|french|es|spa|spanish|it|ita|italian|ro|rum|ron|sk|slk|slo|cs|cze|ces|pl|pol)\)?((?:[._ -](?:forced|sdh|cc|hi))?)(?:[._]\d)?$"
);

pub const VIDEO_EXT: &[&str] = &[
    "mkv", "mp4", "avi", "m4v", "mov", "wmv", "ts", "m2ts", "mts", "mpg", "mpeg", "webm", "flv", "ogm", "divx", "vob",
    "3gp",
];
pub const SUB_EXT: &[&str] = &["srt", "ass", "ssa", "sub", "vtt", "smi"];

/// ISO 639-1 code for the language words people put in subtitle names.
pub fn lang_code(s: &str) -> Option<&'static str> {
    Some(match s.to_lowercase().as_str() {
        "hu" | "hun" | "hungarian" | "magyar" => "hu",
        "en" | "eng" | "english" => "en",
        "de" | "ger" | "deu" | "german" => "de",
        "fr" | "fre" | "fra" | "french" => "fr",
        "es" | "spa" | "spanish" => "es",
        "it" | "ita" | "italian" => "it",
        "ro" | "rum" | "ron" => "ro",
        "sk" | "slk" | "slo" => "sk",
        "cs" | "cze" | "ces" => "cs",
        "pl" | "pol" => "pl",
        _ => return None,
    })
}

/// Split "Movie.hu.forced" into ("Movie", Some("hu.forced")).
pub fn split_sub_lang(stem: &str) -> (&str, Option<String>) {
    let Some(c) = SUB_LANG.captures(stem) else { return (stem, None) };
    let mut lang = lang_code(&c[1]).unwrap_or("und").to_string();
    let flag = c[2].trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    if !flag.is_empty() {
        lang = format!("{lang}.{flag}");
    }
    (&stem[..c.get(0).unwrap().start()], Some(lang))
}

fn clean(s: &str) -> String {
    let s = s.replace(['.', '_'], " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.trim_matches(|c: char| c.is_whitespace() || "-–,;[({".contains(c)).trim().to_string()
}

/// Remove a trailing year / country from a series or movie title.
fn split_title(raw: &str) -> (String, Option<u16>, Option<String>) {
    let mut t = clean(raw);
    let mut country = None;
    let mut year = None;
    for _ in 0..2 {
        if let Some(c) = COUNTRY.captures(&t) {
            let start = c.get(0).unwrap().start();
            if start > 0 {
                country = Some(if &c[1] == "UK" { "GB".into() } else { c[1].to_string() });
                t = clean(&t[..start]);
            }
        }
        if let Some(m) = YEAR.find_iter(&t).last() {
            let y: u16 = m.as_str().parse().unwrap_or(0);
            let rest = t[m.end()..].trim_matches(|c: char| ") ]".contains(c));
            if year.is_none() && m.start() > 0 && rest.is_empty() && plausible_year(y) {
                year = Some(y);
                t = clean(&t[..m.start()]);
            }
        }
    }
    (t.trim_end_matches([')', ']']).trim().to_string(), year, country)
}

fn plausible_year(y: u16) -> bool {
    use chrono::Datelike;
    (1888..=chrono::Local::now().year() as u16 + 2).contains(&y)
}

fn extra_episodes(first: u32, tail: &str) -> Vec<u32> {
    let mut eps = vec![first];
    let mut last_end = 0;
    for m in NUM.find_iter(tail) {
        // "1x03-1x04": the number before an 'x' is the season again
        if tail[m.end()..].starts_with(['x', 'X']) && tail[..m.start()].ends_with('-') {
            last_end = m.end();
            continue;
        }
        let n: u32 = m.as_str().parse().unwrap();
        let prev = *eps.last().unwrap();
        let sep = &tail[last_end..m.start()];
        last_end = m.end();
        if n <= prev || n - prev > 30 {
            break;
        }
        if sep.contains('-') {
            eps.extend(prev + 1..=n); // a range: E01-E03
        } else {
            eps.push(n);
        }
    }
    eps
}

pub fn parse_path(path: &Path) -> Parsed {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let dirs: Vec<&str> =
        path.parent().map(|p| p.iter().rev().take(3).filter_map(|s| s.to_str()).collect()).unwrap_or_default();
    let (stem, sub_lang) = if SUB_EXT.contains(&ext.as_str()) { split_sub_lang(stem) } else { (stem, None) };
    let mut p = parse_name(stem, &dirs);
    p.sub_lang = sub_lang;
    p
}

pub fn parse_name(stem: &str, dirs: &[&str]) -> Parsed {
    let s0 = BRACKET_PREFIX.replace(stem, "");
    let s0 = SITE_PREFIX.replace(&s0, "");
    let s: &str = if s0.trim().is_empty() { stem } else { &s0 };
    // '_' is a word character for \b, so treat it as a space for matching (same byte length)
    let s = &s.replace('_', " ");
    let cap = |r: &Regex| r.captures(s).map(|c| c.iter().skip(1).flatten().next().unwrap().as_str().to_string());
    let tech_at = TECH.find_iter(s).map(|m| m.start()).find(|&i| i > 0);
    let mut p = Parsed {
        kind: Kind::Movie,
        title: String::new(),
        year: None,
        season: None,
        episodes: vec![],
        airdate: None,
        episode_title: None,
        country: None,
        resolution: cap(&RES).map(|r| r.to_lowercase()).or_else(|| UHD4K.is_match(s).then(|| "2160p".into())),
        source: cap(&SOURCE).map(|x| canonical_source(&x)),
        vcodec: cap(&VCODEC).map(|x| canonical_vcodec(&x)),
        acodec: cap(&ACODEC).map(|x| x.to_uppercase()),
        group: tech_at
            .and_then(|t| GROUP.captures(s).filter(|c| c.get(0).unwrap().start() > t))
            .map(|c| c[1].to_string())
            .filter(|g| !TECH.is_match(g) && !g.eq_ignore_ascii_case("DL")),
        sub_lang: None,
    };
    let season_dir = dirs
        .first()
        .and_then(|d| SEASON_DIR.captures(d.trim()))
        .and_then(|c| c.get(1).or(c.get(2)))
        .and_then(|m| m.as_str().parse::<u32>().ok());

    // (span in s, season, episodes)
    let mut hit: Option<(usize, usize, Option<u32>, Vec<u32>)> = None;
    for r in [&*SXE, &*NXN] {
        if hit.is_none() {
            hit = r.captures(s).map(|c| {
                let m = c.get(0).unwrap();
                (m.start(), m.end(), c[1].parse().ok(), extra_episodes(c[2].parse().unwrap_or(0), &c[3]))
            });
        }
    }
    for r in [&*WORDY, &*HUNGARIAN] {
        if hit.is_none() {
            hit = r.captures(s).map(|c| {
                let m = c.get(0).unwrap();
                (m.start(), m.end(), c[1].parse().ok(), vec![c[2].parse().unwrap_or(0)])
            });
        }
    }
    if hit.is_none() {
        if let Some(c) = DATE.captures(s) {
            let m = c.get(0).unwrap();
            p.airdate = Some(format!("{}-{}-{}", &c[1], &c[2], &c[3]));
            hit = Some((m.start(), m.end(), None, vec![]));
        }
    }
    if hit.is_none() {
        if let Some(c) = ABSOLUTE.captures(s).filter(|c| tech_at.is_none_or(|t| c.get(0).unwrap().start() < t)) {
            let m = c.get(1).unwrap();
            hit = Some((
                c.get(0).unwrap().start(),
                m.end(),
                season_dir.or(Some(1)),
                vec![m.as_str().parse().unwrap_or(0)],
            ));
        } else if let Some(c) = LEADING_EP.captures(s).filter(|_| season_dir.is_some()) {
            hit = Some((0, c.get(0).unwrap().end(), season_dir, vec![c[1].parse().unwrap_or(0)]));
        }
    }

    if let Some((start, end, season, episodes)) = hit {
        p.kind = Kind::Episode;
        p.season = season;
        p.episodes = episodes;
        let (mut title, year, country) = split_title(&s[..start]);
        p.year = year;
        p.country = country;
        if title.is_empty() {
            for d in dirs {
                if SEASON_DIR.is_match(d.trim()) {
                    continue;
                }
                let d = SEASON_IN_DIR.replace(d, "");
                let d = TECH
                    .find(&d)
                    .filter(|m| m.start() > 0)
                    .map(|m| d[..m.start()].to_string())
                    .unwrap_or(d.to_string());
                (title, p.year, p.country) = split_title(&d);
                break;
            }
        }
        p.title = title;
        let rest = &s[end..];
        let cut = TECH.find(rest).map(|m| m.start()).unwrap_or(rest.len());
        let et = clean(&rest[..cut]);
        let et = et.trim_end_matches([')', ']']).trim();
        if et.chars().filter(|c| c.is_alphabetic()).count() >= 2 {
            p.episode_title = Some(et.to_string());
        }
        return p;
    }

    let (title, year) = movie_title(&s[..tech_at.unwrap_or(s.len())]);
    p.title = title;
    p.year = year;
    // The folder often carries the better name: "Inception (2010)/inception.mkv"
    if p.year.is_none() {
        if let Some(d) = dirs.first() {
            let cut = TECH.find_iter(d).map(|m| m.start()).find(|&i| i > 0).unwrap_or(d.len());
            let (dt, dy) = movie_title(&d[..cut]);
            if dy.is_some() && (p.title.chars().count() < 3 || crate::text::similarity(&dt, &p.title) > 0.8) {
                p.title = dt;
                p.year = dy;
            }
        }
    }
    if p.title.is_empty() {
        p.title = clean(stem);
    }
    p
}

fn movie_title(head: &str) -> (String, Option<u16>) {
    let y = YEAR.find_iter(head).filter(|m| m.start() > 0 && m.as_str().parse().is_ok_and(plausible_year)).last();
    let y = y.filter(|m| !clean(&head[..m.start()]).is_empty());
    match y {
        Some(m) => (clean(&head[..m.start()]).trim_end_matches([')', ']']).trim().to_string(), m.as_str().parse().ok()),
        None => (clean(head).trim_end_matches([')', ']']).trim().to_string(), None),
    }
}

fn canonical_source(s: &str) -> String {
    let k = s.to_lowercase().replace('-', "");
    match k.as_str() {
        "bluray" => "BluRay",
        "bdrip" => "BDRip",
        "brrip" => "BRRip",
        "bdremux" | "remux" => "Remux",
        "dvdrip" => "DVDRip",
        "dvdscr" => "DVDScr",
        "hdrip" => "HDRip",
        "webdl" | "web" => "WEB-DL",
        "webrip" => "WEBRip",
        "hdtv" => "HDTV",
        "pdtv" => "PDTV",
        _ => "TVRip",
    }
    .into()
}
fn canonical_vcodec(s: &str) -> String {
    let k = s.to_lowercase().replace(['.', ' '], "");
    match k.as_str() {
        "x264" | "h264" | "avc" => "x264",
        "x265" | "h265" | "hevc" => "x265",
        "av1" => "AV1",
        "xvid" => "XviD",
        _ => "DivX",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> Parsed {
        parse_path(Path::new(s))
    }
    fn movie(s: &str, t: &str, y: Option<u16>) {
        let r = p(s);
        assert_eq!((r.kind, r.title.as_str(), r.year), (Kind::Movie, t, y), "{s}");
    }
    fn ep(s: &str, t: &str, se: u32, e: &[u32]) {
        let r = p(s);
        assert_eq!((r.kind, r.title.as_str(), r.season, r.episodes.as_slice()), (Kind::Episode, t, Some(se), e), "{s}");
    }

    #[test]
    fn movies() {
        movie("Inception.2010.1080p.BluRay.x264-GRP.mkv", "Inception", Some(2010));
        movie("Blade.Runner.2049.2017.2160p.UHD.mkv", "Blade Runner 2049", Some(2017));
        movie("Blade.Runner.2049.mkv", "Blade Runner 2049", None);
        movie("2001.A.Space.Odyssey.1968.mkv", "2001 A Space Odyssey", Some(1968));
        movie("1917.2019.mkv", "1917", Some(2019));
        movie("1917.mkv", "1917", None);
        movie("Macskafogó (1986).mkv", "Macskafogó", Some(1986));
        movie("A.tanu.1969.DVDRip.avi", "A tanu", Some(1969));
        movie("Dune.mkv", "Dune", None);
        movie("Charlottes.Web.2006.mkv", "Charlottes Web", Some(2006));
        movie("Egy_kupac_kufli_2012_HUN_1080p.mkv", "Egy kupac kufli", Some(2012));
        movie("www.site.com - Heat.1995.mkv", "Heat", Some(1995));
    }
    #[test]
    fn movie_from_folder() {
        movie("X/Inception (2010)/inception.mkv", "Inception", Some(2010));
        movie("X/Heat.1995.1080p.BluRay/ab.mkv", "Heat", Some(1995));
        movie("Movies 2010/Dune.mkv", "Dune", None);
    }
    #[test]
    fn episodes() {
        ep("Breaking.Bad.S01E02.720p.HDTV.x264.mkv", "Breaking Bad", 1, &[2]);
        ep("Breaking.Bad.1x03.mkv", "Breaking Bad", 1, &[3]);
        ep("Game.of.Thrones.S01E01E02.1080p.mkv", "Game of Thrones", 1, &[1, 2]);
        ep("Show.S01E01-E03.mkv", "Show", 1, &[1, 2, 3]);
        ep("Show.S01E01-03.mkv", "Show", 1, &[1, 2, 3]);
        ep("Show.S01E01-720p.mkv", "Show", 1, &[1]);
        ep("Show 1x03-1x04.mkv", "Show", 1, &[3, 4]);
        ep("Firefly/Season 1/Firefly - 01.mkv", "Firefly", 1, &[1]);
        ep("Firefly/Season 2/03 - Trash.mkv", "Firefly", 2, &[3]);
        ep("Total szivas/1. évad/S01E04.mkv", "Total szivas", 1, &[4]);
        ep("Barátok közt 3. évad 12. rész.mkv", "Barátok közt", 3, &[12]);
        ep("[Group] Naruto - 05 [1080p].mkv", "Naruto", 1, &[5]);
        ep("Show Season 2 Episode 7.mkv", "Show", 2, &[7]);
        ep("Fargo.S02.1080p.WEB-DL/S02E01.mkv", "Fargo", 2, &[1]);
        ep("sg_atlantis_s01e01.avi", "sg atlantis", 1, &[1]);
    }
    #[test]
    fn episode_details() {
        let r = p("The Office US - 2x04 - The Fire.mkv");
        assert_eq!(
            (r.title.as_str(), r.country.as_deref(), r.episode_title.as_deref()),
            ("The Office", Some("US"), Some("The Fire"))
        );
        let r = p("Battlestar.Galactica.2004.S01E01.mkv");
        assert_eq!((r.title.as_str(), r.year), ("Battlestar Galactica", Some(2004)));
        let r = p("The.Daily.Show.2024.05.13.1080p.mkv");
        assert_eq!((r.title.as_str(), r.airdate.as_deref()), ("The Daily Show", Some("2024-05-13")));
    }
    #[test]
    fn tech_and_subtitles() {
        let r = p("Inception.2010.1080p.WEB-DL.DTS.H.265-GRP.mkv");
        assert_eq!(
            (
                r.resolution.as_deref(),
                r.source.as_deref(),
                r.vcodec.as_deref(),
                r.acodec.as_deref(),
                r.group.as_deref()
            ),
            (Some("1080p"), Some("WEB-DL"), Some("x265"), Some("DTS"), Some("GRP"))
        );
        let r = p("The.Matrix.1999.hun.srt");
        assert_eq!((r.title.as_str(), r.year, r.sub_lang.as_deref()), ("The Matrix", Some(1999), Some("hu")));
        assert_eq!(p("Heat.1995.en.forced.srt").sub_lang.as_deref(), Some("en.forced"));
    }
    #[test]
    fn never_panics_on_odd_names() {
        for s in [
            "",
            ".mkv",
            "...",
            "[].mkv",
            "é.mkv",
            "S01E01",
            "-",
            "(2010).mkv",
            "2010.mkv",
            "ſ S1E1ő.mkv",
            "🎬🎬 - 01🎬.mkv",
        ] {
            p(s);
        }
    }
}
