//! Recursive scanner.
use crate::{
    model::MediaFile,
    parse::{self, SUB_EXT, VIDEO_EXT},
    CancellationToken, Error, Result,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub files: Vec<MediaFile>,
    pub errors: Vec<String>,
}

pub fn media_file(path: &Path, size: u64) -> MediaFile {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
    MediaFile {
        path: path.to_string_lossy().into_owned(),
        stem: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        size,
        is_subtitle: SUB_EXT.contains(&ext.to_lowercase().as_str()),
        parsed: parse::parse_path(path),
        ext,
    }
}
fn wanted(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .is_some_and(|e| VIDEO_EXT.contains(&e.as_str()) || SUB_EXT.contains(&e.as_str()))
}

/// Walk files and folders. Unreadable entries are reported, never fatal. Links are not followed.
pub fn scan(
    inputs: &[PathBuf],
    recursive: bool,
    cancel: &CancellationToken,
    mut progress: impl FnMut(usize),
) -> Result<ScanResult> {
    let mut out = ScanResult::default();
    let mut seen = HashSet::new();
    for input in inputs {
        if !input.exists() {
            out.errors.push(format!("{}: not found", input.display()));
            continue;
        }
        let walk = walkdir::WalkDir::new(input)
            .max_depth(if recursive { usize::MAX } else { 1 })
            .sort_by(|a, b| natural(&a.file_name().to_string_lossy(), &b.file_name().to_string_lossy()));
        for e in walk {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            match e {
                Ok(e) if e.file_type().is_file() && wanted(e.path()) => {
                    if seen.insert(crate::ops::key(&e.path().to_string_lossy())) {
                        out.files.push(media_file(e.path(), e.metadata().map(|m| m.len()).unwrap_or(0)));
                        if out.files.len() % 100 == 0 {
                            progress(out.files.len())
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => out.errors.push(e.to_string()),
            }
        }
    }
    progress(out.files.len());
    Ok(out)
}

/// "Episode 2" before "Episode 10".
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn key(s: &str) -> Vec<(u8, u64, String)> {
        let mut out = vec![];
        let mut it = s.chars().peekable();
        while let Some(&c) = it.peek() {
            let digit = c.is_ascii_digit();
            let mut run = String::new();
            while let Some(&c) = it.peek().filter(|c| c.is_ascii_digit() == digit) {
                run.extend(c.to_lowercase());
                it.next();
            }
            out.push(if digit { (0, run.parse().unwrap_or(u64::MAX), run) } else { (1, 0, run) });
        }
        out
    }
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scans_recursively_and_reports_missing() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("a/b")).unwrap();
        for f in ["Ep 10.mkv", "Ep 2.mkv", "a/b/Őrült.MKV", "a/x.srt", "a/readme.txt"] {
            std::fs::write(d.path().join(f), b"x").unwrap();
        }
        let c = CancellationToken::new();
        let r = scan(&[d.path().into(), d.path().join("a"), d.path().join("nope")], true, &c, |_| {}).unwrap();
        let mut n: Vec<_> = r.files.iter().map(|f| f.stem.as_str()).collect();
        assert_eq!(n.iter().position(|x| *x == "Ep 2").unwrap() + 1, n.iter().position(|x| *x == "Ep 10").unwrap());
        n.sort();
        assert_eq!(n, ["Ep 10", "Ep 2", "x", "Őrült"]);
        assert_eq!(r.errors.len(), 1);
        assert_eq!(scan(&[d.path().into()], false, &c, |_| {}).unwrap().files.len(), 2);
        c.cancel();
        assert!(matches!(scan(&[d.path().into()], true, &c, |_| {}), Err(Error::Cancelled)));
    }
}
