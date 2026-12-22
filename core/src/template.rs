//! Naming templates: `{n} ({y})/{n} - {s00e00} - {t}`, method filters such as
//! `{n.space('.').ascii()}`, and optional groups `<...>` that disappear when
//! any variable inside them is empty.
use crate::{
    model::{Kind, MatchInfo, MediaFile},
    text::strip_accents,
    Error, Result,
};
use std::collections::HashMap;

pub type Vars = HashMap<&'static str, String>;

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Lit(String),
    Var { name: String, filters: Vec<(String, Vec<String>)> },
    Group(Vec<Node>),
}
#[derive(Debug, Clone)]
pub struct Template(Vec<Node>);

/// (variable, description key) – the UI shows this list in the format editor.
pub const VARIABLES: &[&str] = &[
    "n",
    "original",
    "y",
    "ny",
    "t",
    "s",
    "e",
    "sxe",
    "s00e00",
    "airdate",
    "genre",
    "genres",
    "director",
    "rating",
    "certification",
    "runtime",
    "tmdbid",
    "tvdbid",
    "imdbid",
    "vf",
    "vc",
    "ac",
    "channels",
    "audio",
    "source",
    "group",
    "resolution",
    "ext",
    "fn",
    "folder",
    "lang",
    "i",
];
const FILTERS: &[&str] =
    &["space", "ascii", "upper", "lower", "pad", "replace", "colon", "truncate", "default", "sort", "first"];

pub fn compile(src: &str) -> Result<Template> {
    let chars: Vec<char> = src.chars().collect();
    let mut pos = 0;
    let nodes = parse_nodes(&chars, &mut pos, false)?;
    if nodes.is_empty() {
        return Err(Error::Template("empty format".into()));
    }
    Ok(Template(nodes))
}

fn parse_nodes(c: &[char], pos: &mut usize, in_group: bool) -> Result<Vec<Node>> {
    let (mut out, mut lit) = (vec![], String::new());
    while *pos < c.len() {
        let ch = c[*pos];
        *pos += 1;
        match ch {
            // "{{" and "}}" are literal braces, e.g. Plex's {{tmdb-{tmdbid}}}
            '{' | '}' if c.get(*pos) == Some(&ch) => {
                *pos += 1;
                lit.push(ch)
            }
            '{' => {
                flush(&mut lit, &mut out);
                out.push(parse_var(c, pos)?);
            }
            '}' => return Err(Error::Template(format!("unexpected '}}' at position {pos}"))),
            '<' if !in_group => {
                flush(&mut lit, &mut out);
                out.push(Node::Group(parse_nodes(c, pos, true)?));
            }
            '<' => return Err(Error::Template("optional groups cannot be nested".into())),
            '>' if in_group => {
                flush(&mut lit, &mut out);
                return Ok(out);
            }
            '>' => return Err(Error::Template(format!("unexpected '>' at position {pos}"))),
            '\\' => lit.push('/'),
            ch => lit.push(ch),
        }
    }
    if in_group {
        return Err(Error::Template("missing '>'".into()));
    }
    flush(&mut lit, &mut out);
    Ok(out)
}
fn flush(lit: &mut String, out: &mut Vec<Node>) {
    if !lit.is_empty() {
        out.push(Node::Lit(std::mem::take(lit)));
    }
}
fn ident(c: &[char], pos: &mut usize) -> String {
    let st = *pos;
    while *pos < c.len() && c[*pos].is_ascii_alphanumeric() {
        *pos += 1;
    }
    c[st..*pos].iter().collect()
}
fn parse_var(c: &[char], pos: &mut usize) -> Result<Node> {
    let name = ident(c, pos);
    if !VARIABLES.contains(&name.as_str()) {
        return Err(Error::Template(if name.is_empty() {
            "expected a variable name after '{'".into()
        } else {
            format!("unknown variable '{name}'")
        }));
    }
    let mut filters = vec![];
    loop {
        match c.get(*pos) {
            Some('}') => {
                *pos += 1;
                return Ok(Node::Var { name, filters });
            }
            Some('.') => {
                *pos += 1;
                let f = ident(c, pos);
                if !FILTERS.contains(&f.as_str()) {
                    return Err(Error::Template(format!("unknown filter '{f}'")));
                }
                let mut args = vec![];
                if c.get(*pos) == Some(&'(') {
                    *pos += 1;
                    let mut cur = String::new();
                    let mut quote: Option<char> = None;
                    let mut any = false;
                    loop {
                        let ch = *c.get(*pos).ok_or_else(|| Error::Template(format!("missing ')' after {f}")))?;
                        *pos += 1;
                        match (quote, ch) {
                            (Some(q), ch) if ch == q => quote = None,
                            (Some(_), ch) => cur.push(ch),
                            (None, '\'' | '"') => {
                                quote = Some(ch);
                                any = true
                            }
                            (None, ',') => args.push(std::mem::take(&mut cur)),
                            (None, ')') => break,
                            (None, ' ') => {}
                            (None, ch) => {
                                cur.push(ch);
                                any = true
                            }
                        }
                    }
                    if any {
                        args.push(cur)
                    }
                }
                let need = match f.as_str() {
                    "replace" => 2,
                    "space" | "pad" | "colon" | "truncate" | "default" => 1,
                    _ => 0,
                };
                if args.len() != need {
                    return Err(Error::Template(format!("{f} takes {need} argument(s)")));
                }
                if matches!(f.as_str(), "pad" | "truncate") && args[0].parse::<u8>().is_err() {
                    return Err(Error::Template(format!("{f} needs a number from 0 to 255")));
                }
                filters.push((f, args));
            }
            _ => return Err(Error::Template(format!("missing '}}' after '{name}'"))),
        }
    }
}

fn apply(v: String, f: &str, a: &[String]) -> String {
    match f {
        "space" => v.split_whitespace().collect::<Vec<_>>().join(&a[0]),
        "ascii" => strip_accents(&v).chars().filter(|c| c.is_ascii()).collect(),
        "upper" => v.to_uppercase(),
        "lower" => v.to_lowercase(),
        "pad" => {
            if v.is_empty() {
                v
            } else {
                format!("{:0>w$}", v, w = a[0].parse().unwrap_or(0))
            }
        }
        "replace" => {
            if a[0].is_empty() {
                v
            } else {
                v.replace(&a[0], &a[1])
            }
        }
        "colon" => v.replace(": ", &a[0]).replace(':', &a[0]),
        "truncate" => v.chars().take(a[0].parse().unwrap_or(255)).collect::<String>().trim_end().to_string(),
        "default" => {
            if v.is_empty() {
                a[0].clone()
            } else {
                v
            }
        }
        "first" => v.chars().next().map(|c| strip_accents(&c.to_string()).to_uppercase()).unwrap_or_default(),
        // "The Matrix" -> "Matrix, The"; also Hungarian articles
        "sort" => v
            .split_once(' ')
            .filter(|(w, r)| !r.is_empty() && ["the", "a", "an", "az"].contains(&w.to_lowercase().as_str()))
            .map(|(w, r)| format!("{r}, {w}"))
            .unwrap_or(v.clone()),
        _ => v,
    }
}

impl Template {
    /// Render to a relative path with '/' separators. Every segment is a legal Windows name.
    pub fn render(&self, vars: &Vars) -> Result<String> {
        let mut out = String::new();
        render_nodes(&self.0, vars, &mut out);
        let segs: Vec<String> = out.split('/').map(clean_segment).filter(|s| !s.is_empty()).collect();
        if segs.is_empty() {
            return Err(Error::Template("the format produced an empty name".into()));
        }
        Ok(segs.join("/"))
    }
}
/// Returns true when a variable rendered empty.
fn render_nodes(nodes: &[Node], vars: &Vars, out: &mut String) -> bool {
    let mut missing = false;
    for n in nodes {
        match n {
            Node::Lit(s) => out.push_str(s),
            Node::Var { name, filters } => {
                let mut v = vars.get(name.as_str()).cloned().unwrap_or_default();
                for (f, a) in filters {
                    v = apply(v, f, a);
                }
                missing |= v.is_empty();
                // metadata must never create folders of its own
                out.push_str(&sanitize_value(&v));
            }
            Node::Group(g) => {
                let mut tmp = String::new();
                if !render_nodes(g, vars, &mut tmp) {
                    out.push_str(&tmp);
                }
            }
        }
    }
    missing
}

pub fn sanitize_value(v: &str) -> String {
    let v = v.replace(": ", " - ").replace([':', '/', '\\', '|'], "-").replace('"', "'");
    v.chars().filter(|c| !matches!(c, '<' | '>' | '?' | '*') && !c.is_control()).collect()
}

/// Make one path segment legal on Windows (no trailing dots/spaces, reserved names, bad characters).
pub fn clean_segment(s: &str) -> String {
    let s = sanitize_value(s);
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut s = s.trim_end_matches(['.', ' ']).to_string();
    let base = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit()
            && !base.ends_with('0'));
    if reserved {
        s.insert(base.len(), '_');
    }
    // leave room for ".hu.forced.srt" inside the limit: 255 UTF-16 units on Windows, 255 bytes elsewhere
    while (if cfg!(windows) { s.encode_utf16().count() } else { s.len() }) > 230 {
        s.pop();
    }
    s.trim_end_matches(['.', ' ']).to_string()
}

/// Video details from ffprobe win over what the file name claims.
pub fn vars(f: &MediaFile, m: Option<&MatchInfo>, probe: Option<&crate::media::MediaInfo>, index: usize) -> Vars {
    let mut v = Vars::new();
    let p = &f.parsed;
    let mut set = |k: &'static str, s: String| {
        v.insert(k, s);
    };
    set("fn", f.stem.clone());
    set("ext", f.ext.clone());
    set("i", index.to_string());
    set(
        "folder",
        std::path::Path::new(&f.path)
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    set("lang", p.sub_lang.clone().unwrap_or_default());
    set("group", p.group.clone().unwrap_or_default());
    set("source", p.source.clone().unwrap_or_default());
    set("vf", probe.and_then(|x| x.video_format()).or(p.resolution.clone()).unwrap_or_default());
    set(
        "vc",
        probe
            .and_then(|x| x.video_codec.clone())
            .map(|c| match c.as_str() {
                "h264" => "x264".into(),
                "hevc" => "x265".into(),
                _ => c.to_uppercase(),
            })
            .or(p.vcodec.clone())
            .unwrap_or_default(),
    );
    set(
        "ac",
        probe.and_then(|x| x.audio_codec.clone()).map(|c| c.to_uppercase()).or(p.acodec.clone()).unwrap_or_default(),
    );
    set("channels", probe.and_then(|x| x.channel_layout()).unwrap_or_default());
    set("audio", probe.map(|x| x.audio_tags()).unwrap_or_default());
    set("resolution", probe.and_then(|x| Some(format!("{}x{}", x.width?, x.height?))).unwrap_or_default());
    let (name, year) = m.map(|m| (m.name.clone(), m.year)).unwrap_or((p.title.clone(), p.year));
    let y = year.map(|y| y.to_string()).unwrap_or_default();
    set("ny", if y.is_empty() { name.clone() } else { format!("{name} ({y})") });
    set("n", name.clone());
    set("y", y);
    set("original", m.map(|m| m.original_name.clone()).unwrap_or(name));
    if let Some(m) = m {
        set("genre", m.genres.first().cloned().unwrap_or_default());
        set("genres", m.genres.join(", "));
        set("director", m.director.clone().unwrap_or_default());
        set("rating", if m.rating > 0.0 { format!("{:.1}", m.rating) } else { String::new() });
        set("certification", m.certification.clone().unwrap_or_default());
        set("runtime", m.runtime.filter(|r| *r > 0).map(|r| r.to_string()).unwrap_or_default());
        let id = |x: Option<u64>| x.map(|x| x.to_string()).unwrap_or_default();
        set("tmdbid", id(m.tmdb_id));
        set("tvdbid", id(m.tvdb_id));
        set("imdbid", m.imdb_id.clone().unwrap_or_default());
    }
    let (season, eps, title, airdate) = match m {
        Some(m) if m.kind == Kind::Episode && !m.episodes.is_empty() => (
            Some(m.episodes[0].season),
            m.episodes.iter().map(|e| e.number).collect::<Vec<_>>(),
            m.episodes.iter().map(|e| e.title.as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" & "),
            m.episodes[0].airdate.clone(),
        ),
        _ => (p.season, p.episodes.clone(), p.episode_title.clone().unwrap_or_default(), p.airdate.clone()),
    };
    set("t", title);
    set("airdate", airdate.unwrap_or_default());
    if let (Some(s), Some(first), Some(last)) = (season, eps.first(), eps.last()) {
        set("s", s.to_string());
        set("e", if first == last { first.to_string() } else { format!("{first}-{last}") });
        set(
            "s00e00",
            if first == last { format!("S{s:02}E{first:02}") } else { format!("S{s:02}E{first:02}-E{last:02}") },
        );
        set("sxe", if first == last { format!("{s}x{first:02}") } else { format!("{s}x{first:02}-{last:02}") });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(kv: &[(&'static str, &str)]) -> Vars {
        kv.iter().map(|(k, v)| (*k, v.to_string())).collect()
    }
    fn r(t: &str, kv: &[(&'static str, &str)]) -> String {
        compile(t).unwrap().render(&v(kv)).unwrap()
    }

    #[test]
    fn basics_and_filters() {
        assert_eq!(r("{n} ({y})/{n} ({y})", &[("n", "Eredet"), ("y", "2010")]), "Eredet (2010)/Eredet (2010)");
        assert_eq!(r("{n.space('.').ascii()}.{y}", &[("n", "Totál szívás"), ("y", "2008")]), "Total.szivas.2008");
        assert_eq!(r("Season {s.pad(2)}", &[("s", "3")]), "Season 03");
        assert_eq!(r("{n.sort()}", &[("n", "The Matrix")]), "Matrix, The");
        assert_eq!(r("{n.replace('a','b').upper()}", &[("n", "abc")]), "BBC");
        assert_eq!(r("{n.default('x, y')}", &[]), "x, y");
        assert_eq!(r("{n.first()}/{n}", &[("n", "Éjjel")]), "E/Éjjel");
    }
    #[test]
    fn optional_groups() {
        assert_eq!(r("{n}< ({y})>< [{vf}]>", &[("n", "Dune"), ("vf", "1080p")]), "Dune [1080p]");
    }
    #[test]
    fn literal_braces() {
        assert_eq!(r("{n} {{tmdb-{tmdbid}}}", &[("n", "Dune"), ("tmdbid", "438631")]), "Dune {tmdb-438631}");
    }
    #[test]
    fn values_cannot_escape_or_create_folders() {
        assert_eq!(r("{n}", &[("n", "../../Windows/x")]), "..-..-Windows-x");
        assert_eq!(r("../{n}", &[("n", "a")]), "a");
        assert_eq!(r("{n}", &[("n", "Dune: Part Two?")]), "Dune - Part Two");
        assert_eq!(r("C:/{n}", &[("n", "a")]), "C-/a");
    }
    #[test]
    fn windows_names() {
        assert_eq!(clean_segment("CON"), "CON_");
        assert_eq!(clean_segment("nul.x"), "nul_.x");
        assert_eq!(clean_segment("Console"), "Console");
        assert_eq!(clean_segment("End... "), "End");
        assert!(clean_segment(&"ő".repeat(400)).encode_utf16().count() <= 230);
    }
    #[test]
    fn errors_are_reported() {
        for bad in [
            "",
            "{",
            "{foo}",
            "{n",
            "{n.bar()}",
            "{n.pad()}",
            "{n.pad(x)}",
            "<{n}",
            "}",
            "{n.replace('a')}",
            "{n.space('.)}",
        ] {
            assert!(compile(bad).is_err(), "{bad}");
        }
        assert!(compile("{t}").unwrap().render(&v(&[])).is_err());
    }
}
