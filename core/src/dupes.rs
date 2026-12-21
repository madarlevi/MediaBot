//! Content duplicates: same size, then same head/tail, then same full SHA-256.
use crate::{
    hash::{checksum, Algo},
    CancellationToken, Error, Result,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DupeGroup {
    pub size: u64,
    pub hash: String,
    pub paths: Vec<String>,
}

fn quick(p: &Path, size: u64) -> std::io::Result<u32> {
    let mut f = std::fs::File::open(p)?;
    let mut h = crc32fast::Hasher::new();
    let mut b = vec![0; 65536];
    for pos in [0, size.saturating_sub(65536)] {
        f.seek(SeekFrom::Start(pos))?;
        let n = f.read(&mut b)?;
        h.update(&b[..n]);
    }
    Ok(h.finalize())
}

pub fn find(
    files: &[(String, u64)],
    cancel: &CancellationToken,
    mut progress: impl FnMut(u64, u64),
) -> Result<(Vec<DupeGroup>, Vec<String>)> {
    let mut errors = vec![];
    let mut by: HashMap<u64, Vec<&String>> = HashMap::new();
    for (p, s) in files.iter().filter(|f| f.1 > 0) {
        by.entry(*s).or_default().push(p)
    }
    let mut cand: HashMap<(u64, u32), Vec<&String>> = HashMap::new();
    for (size, ps) in by.into_iter().filter(|x| x.1.len() > 1) {
        for p in ps {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            match quick(Path::new(p), size) {
                Ok(h) => cand.entry((size, h)).or_default().push(p),
                Err(e) => errors.push(format!("{p}: {e}")),
            }
        }
    }
    cand.retain(|_, v| v.len() > 1);
    let total: u64 = cand.iter().map(|((s, _), v)| s * v.len() as u64).sum();
    let mut done = 0;
    let mut full: HashMap<(u64, String), Vec<String>> = HashMap::new();
    for ((size, _), ps) in cand {
        for p in ps {
            match checksum(Path::new(p), Algo::Sha256, cancel, |n| {
                done += n;
                progress(done, total)
            }) {
                Ok(h) => full.entry((size, h)).or_default().push(p.clone()),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => errors.push(format!("{p}: {e}")),
            }
        }
    }
    let mut out: Vec<_> = full
        .into_iter()
        .filter(|x| x.1.len() > 1)
        .map(|((size, hash), mut paths)| {
            paths.sort();
            DupeGroup { size, hash, paths }
        })
        .collect();
    out.sort_by(|a, b| b.size.cmp(&a.size).then(a.paths.cmp(&b.paths)));
    Ok((out, errors))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_identical_content_counts() {
        let d = tempfile::tempdir().unwrap();
        let mut a = vec![7u8; 300_000];
        let w = |n: &str, b: &[u8]| {
            let p = d.path().join(n);
            std::fs::write(&p, b).unwrap();
            (p.to_string_lossy().into_owned(), b.len() as u64)
        };
        let mut f = vec![w("a", &a), w("b", &a)];
        a[150_000] = 8; // same size, head and tail - different middle
        f.push(w("c", &a));
        f.push(("missing".into(), 300_000));
        let (g, e) = find(&f, &CancellationToken::new(), |_, _| {}).unwrap();
        assert_eq!((g.len(), g[0].paths.len(), e.len()), (1, 2, 1));
    }
}
