//! OpenSubtitles movie hash and verification checksums.
use crate::{CancellationToken, Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

/// OpenSubtitles hash: size + 64-bit little-endian sums of the first and last 64 KiB.
pub fn movie_hash(path: &Path) -> Result<Option<String>> {
    const CHUNK: usize = 65536;
    let mut f = File::open(path)?;
    let size = f.metadata()?.len();
    if size < CHUNK as u64 {
        return Ok(None);
    }
    let mut h = size;
    let mut buf = vec![0u8; CHUNK];
    for pos in [SeekFrom::Start(0), SeekFrom::Start(size - CHUNK as u64)] {
        f.seek(pos)?;
        f.read_exact(&mut buf)?;
        h = buf.chunks_exact(8).fold(h, |h, c| h.wrapping_add(u64::from_le_bytes(c.try_into().unwrap())));
    }
    Ok(Some(format!("{h:016x}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Algo {
    Sfv,
    Md5,
    Sha1,
    Sha256,
}

pub fn checksum(path: &Path, algo: Algo, cancel: &CancellationToken, mut progress: impl FnMut(u64)) -> Result<String> {
    use sha2::Digest;
    let mut f = File::open(path)?;
    let mut buf = vec![0u8; 1 << 20];
    let mut crc = crc32fast::Hasher::new();
    let (mut md5, mut s1, mut s2) = (md5::Md5::new(), sha1::Sha1::new(), sha2::Sha256::new());
    loop {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        match algo {
            Algo::Sfv => crc.update(&buf[..n]),
            Algo::Md5 => md5.update(&buf[..n]),
            Algo::Sha1 => s1.update(&buf[..n]),
            Algo::Sha256 => s2.update(&buf[..n]),
        }
        progress(n as u64);
    }
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    Ok(match algo {
        Algo::Sfv => format!("{:08X}", crc.finalize()),
        Algo::Md5 => hex(&md5.finalize()),
        Algo::Sha1 => hex(&s1.finalize()),
        Algo::Sha256 => hex(&s2.finalize()),
    })
}

/// Lines of a verification file: SFV is "name CRC", the others are "hash *name".
pub fn format_line(algo: Algo, name: &str, hash: &str) -> String {
    if algo == Algo::Sfv {
        format!("{name} {hash}")
    } else {
        format!("{hash} *{name}")
    }
}
pub fn algo_for_ext(ext: &str) -> Option<Algo> {
    Some(match ext.to_lowercase().as_str() {
        "sfv" => Algo::Sfv,
        "md5" => Algo::Md5,
        "sha1" => Algo::Sha1,
        "sha256" | "sha2" => Algo::Sha256,
        _ => return None,
    })
}
pub fn parse_lines(algo: Algo, text: &str) -> Vec<(String, String)> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(';'))
        .filter_map(|l| {
            let (name, hash) = if algo == Algo::Sfv {
                let (n, h) = l.rsplit_once(' ')?;
                (n.trim(), h)
            } else {
                let (h, n) = l.split_once(' ')?;
                (n.trim_start().trim_start_matches('*'), h)
            };
            hash.chars().all(|c| c.is_ascii_hexdigit()).then(|| (name.replace('\\', "/"), hash.to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_values() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.bin");
        std::fs::write(&p, b"123456789").unwrap();
        let c = |a| checksum(&p, a, &CancellationToken::new(), |_| {}).unwrap();
        assert_eq!(c(Algo::Sfv), "CBF43926");
        assert_eq!(c(Algo::Md5), "25f9e794323b453885f5181f1b624d0b");
        assert_eq!(c(Algo::Sha1), "f7c3bc1d808e04732adf679965ccc34ca7ae3441");
        assert_eq!(movie_hash(&p).unwrap(), None);
        // all-zero file: the hash is just the size
        std::fs::write(&p, vec![0u8; 131072]).unwrap();
        assert_eq!(movie_hash(&p).unwrap().unwrap(), "0000000000020000");
        let mut b = vec![0u8; 131072];
        b[0] = 1;
        b[131071] = 1;
        std::fs::write(&p, b).unwrap();
        assert_eq!(movie_hash(&p).unwrap().unwrap(), "0100000000020001");
    }
    #[test]
    fn verification_files_round_trip() {
        for a in [Algo::Sfv, Algo::Md5] {
            let l = format!("; comment\n{}\n", format_line(a, "dir/Árvíz 1.mkv", "AABBCCDD"));
            assert_eq!(parse_lines(a, &l), vec![("dir/Árvíz 1.mkv".into(), "AABBCCDD".into())]);
        }
    }
}
