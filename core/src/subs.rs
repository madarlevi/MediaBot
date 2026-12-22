//! Local subtitle handling: encoding, format sniffing, association and naming.
use crate::{
    parse::{split_sub_lang, SUB_EXT},
    Error, Result,
};
use encoding_rs::{Encoding, UTF_8, WINDOWS_1250};
use serde::Serialize;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

/// Detect the text encoding. `lang` steers the guess: Hungarian text is Windows-1250, not 1252.
pub fn detect_encoding(bytes: &[u8], lang: Option<&str>) -> &'static Encoding {
    if let Some((e, _)) = Encoding::for_bom(bytes) {
        return e;
    }
    if std::str::from_utf8(bytes).is_ok() {
        return UTF_8;
    }
    if lang.is_some_and(|l| l.starts_with("hu")) {
        return WINDOWS_1250;
    }
    let mut d = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Allow);
    d.feed(bytes, true);
    d.guess(lang.map(|l| l.as_bytes()).filter(|l| l.len() == 2 && *l != b"en"), chardetng::Utf8Detection::Deny)
}
pub fn to_utf8(bytes: &[u8], lang: Option<&str>) -> (String, &'static str) {
    let enc = detect_encoding(bytes, lang);
    (enc.decode(bytes).0.trim_start_matches('\u{feff}').to_string(), enc.name())
}

/// Extension from content; None when it is not a text subtitle (HTML error page, archive...).
pub fn sniff_format(text: &str) -> Option<&'static str> {
    let head: String = text.trim_start().chars().take(4000).collect();
    if head.contains("[Script Info]") {
        Some(if head.contains("[V4 Styles]") { "ssa" } else { "ass" })
    } else if head.starts_with("WEBVTT") {
        Some("vtt")
    } else if head.contains("-->") {
        Some("srt")
    } else if head.starts_with('{') && head[1..].starts_with(|c: char| c.is_ascii_digit()) {
        Some("sub")
    } else {
        None
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSub {
    pub path: String,
    pub lang: Option<String>,
    pub ext: String,
    pub encoding: Option<String>,
}

/// Subtitles next to a video that share its base name.
pub fn existing(video: &Path) -> Vec<LocalSub> {
    let (Some(dir), Some(stem)) = (video.parent(), video.file_stem()) else { return vec![] };
    let stem = stem.to_string_lossy().to_lowercase();
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !SUB_EXT.contains(&ext.as_str()) {
            continue;
        }
        let s = p.file_stem().unwrap().to_string_lossy().to_string();
        let (base, lang) = split_sub_lang(&s);
        if s.to_lowercase() == stem || base.to_lowercase() == stem {
            let lang = if s.to_lowercase() == stem { None } else { lang };
            // idx/sub pairs are binary; only small text files are read
            let encoding = std::fs::metadata(&p)
                .ok()
                .filter(|m| m.len() < 4 << 20 && ext != "sub")
                .and_then(|_| std::fs::read(&p).ok())
                .map(|b| detect_encoding(&b, lang.as_deref()).name().to_string());
            out.push(LocalSub { path: p.to_string_lossy().into_owned(), lang, ext, encoding });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Save next to the video as `Name.hu.srt`. An existing file is never replaced: a number is added.
pub fn save(video: &Path, lang: &str, bytes: &[u8], utf8: bool) -> Result<PathBuf> {
    let (text, _) = to_utf8(bytes, Some(lang));
    let ext = sniff_format(&text).ok_or_else(|| Error::Other("the downloaded file is not a text subtitle".into()))?;
    let dir = video.parent().ok_or_else(|| Error::Other("no parent folder".into()))?;
    let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let lang: String = lang.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    for i in 1..100 {
        let name = if i == 1 { format!("{stem}.{lang}.{ext}") } else { format!("{stem}.{lang}.{i}.{ext}") };
        let p = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                f.write_all(if utf8 { text.as_bytes() } else { bytes })?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(Error::Other("too many subtitles with the same name".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SRT: &str = "1\r\n00:00:01,000 --> 00:00:02,000\r\nÁrvíztűrő tükörfúrógép\r\n";
    #[test]
    fn hungarian_windows_1250() {
        let (b, _, _) = WINDOWS_1250.encode(SRT);
        assert!(std::str::from_utf8(&b).is_err());
        assert_eq!(to_utf8(&b, Some("hu")), (SRT.to_string(), "windows-1250"));
        assert_eq!(to_utf8(SRT.as_bytes(), Some("hu")).1, "UTF-8");
        let mut u16le = vec![0xff, 0xfe];
        u16le.extend(SRT.encode_utf16().flat_map(|u| u.to_le_bytes()));
        assert_eq!(to_utf8(&u16le, None), (SRT.to_string(), "UTF-16LE"));
    }
    #[test]
    fn sniffing() {
        assert_eq!(sniff_format(SRT), Some("srt"));
        assert_eq!(sniff_format("[Script Info]\n[V4+ Styles]"), Some("ass"));
        assert_eq!(sniff_format("[Script Info]\n[V4 Styles]"), Some("ssa"));
        assert_eq!(sniff_format("<html>nope"), None);
    }
    #[test]
    fn save_never_overwrites_and_is_detected() {
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("Film.mkv");
        std::fs::write(&v, b"x").unwrap();
        std::fs::write(d.path().join("Film 2.hu.srt"), SRT).unwrap();
        let (b, _, _) = WINDOWS_1250.encode(SRT);
        let a = save(&v, "hu", &b, true).unwrap();
        let c = save(&v, "hu", b"1\n00:00:01,000 --> 00:00:02,000\nx", true).unwrap();
        assert_eq!(
            (a.file_name().unwrap().to_str(), c.file_name().unwrap().to_str()),
            (Some("Film.hu.srt"), Some("Film.hu.2.srt"))
        );
        assert_eq!(std::fs::read_to_string(&a).unwrap(), SRT);
        let ex = existing(&v);
        assert_eq!(ex.len(), 2);
        assert!(ex.iter().all(|s| s.lang.as_deref() == Some("hu")));
        assert!(save(&v, "hu", b"<html>", true).is_err());
    }
}
