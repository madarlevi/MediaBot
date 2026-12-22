//! Transactional file operations: plan -> validate -> journal -> execute -> undo.
//! Nothing in this module can replace an existing file.
use crate::{db::Db, model::Progress, CancellationToken, Error, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Rename,
    Move,
    Copy,
    Hardlink,
}
impl Action {
    fn name(self) -> &'static str {
        match self {
            Action::Rename => "rename",
            Action::Move => "move",
            Action::Copy => "copy",
            Action::Hardlink => "hardlink",
        }
    }
    fn vacates(self) -> bool {
        matches!(self, Action::Rename | Action::Move)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub source: String,
    pub target: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Ready,
    Unchanged,
    Conflict,
    Invalid,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Planned {
    pub source: String,
    pub target: String,
    pub status: Status,
    /// message key for the UI
    pub reason: Option<&'static str>,
    pub size: u64,
    #[serde(skip)]
    dep: Option<usize>,
}

/// Two paths with one key are one file. Elsewhere than on Windows, "a" and "A" can be two files.
#[cfg(windows)]
pub fn key(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}
#[cfg(not(windows))]
pub fn key(p: &str) -> String {
    p.trim_end_matches('/').into()
}
/// Errors other than "not found" count as existing: when in doubt, do not write.
fn occupied(p: &Path) -> bool {
    !matches!(fs::symlink_metadata(p), Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory))
}

/// Full target path. `rename` stays in the source folder and only uses the last segment of the format.
pub fn target_path(source: &Path, rendered: &str, suffix: &str, action: Action, dest: Option<&Path>) -> PathBuf {
    let parent = source.parent().unwrap_or(Path::new(""));
    let mut t = match action {
        Action::Rename => parent.join(rendered.rsplit('/').next().unwrap_or(rendered)),
        _ => rendered.split('/').fold(dest.unwrap_or(parent).to_path_buf(), |p, s| p.join(s)),
    }
    .into_os_string();
    t.push(suffix);
    t.into()
}

pub fn plan(action: Action, items: &[Item]) -> Vec<Planned> {
    let mut sources: HashMap<String, usize> = HashMap::new();
    let mut targets: HashMap<String, usize> = HashMap::new();
    for it in items {
        *targets.entry(key(&it.target)).or_default() += 1
    }
    let mut out: Vec<Planned> = items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let (src, dst) = (Path::new(&it.source), Path::new(&it.target));
            let mut p = Planned {
                source: it.source.clone(),
                target: it.target.clone(),
                status: Status::Ready,
                reason: None,
                size: 0,
                dep: None,
            };
            let mut set = |s, r| {
                p.status = s;
                p.reason = Some(r)
            };
            match fs::metadata(src) {
                Ok(m) if m.is_file() => p.size = m.len(),
                Ok(_) => {
                    set(Status::Invalid, "notAFile");
                    return p;
                }
                Err(e) => {
                    set(
                        Status::Invalid,
                        if e.kind() == io::ErrorKind::NotFound { "missingSource" } else { "unreadableSource" },
                    );
                    return p;
                }
            }
            if sources.insert(key(&it.source), i).is_some() {
                set(Status::Invalid, "duplicateSource");
                return p;
            }
            if !dst.is_absolute()
                || dst.components().any(|c| matches!(c, Component::ParentDir))
                || dst.file_name().is_none()
            {
                set(Status::Invalid, "badTarget");
                return p;
            }
            let units = |s: &str| if cfg!(windows) { s.encode_utf16().count() } else { s.len() };
            if dst.iter().any(|s| units(&s.to_string_lossy()) > 255) {
                set(Status::Invalid, "nameTooLong");
                return p;
            }
            if it.source == it.target || (key(&it.source) == key(&it.target) && !action.vacates()) {
                p.status = Status::Unchanged;
                return p;
            }
            if targets[&key(&it.target)] > 1 {
                set(Status::Conflict, "duplicateTarget")
            }
            p
        })
        .collect();
    #[allow(clippy::needless_range_loop)] // the body also writes to other entries
    for i in 0..out.len() {
        if out[i].status != Status::Ready
            || key(&out[i].source) == key(&out[i].target)
            || !occupied(Path::new(&out[i].target))
        {
            continue;
        }
        match sources.get(&key(&out[i].target)) {
            Some(&j) if action.vacates() => out[i].dep = Some(j), // allowed once j has moved away
            _ => {
                out[i].status = Status::Conflict;
                out[i].reason = Some("targetExists")
            }
        }
    }
    // a dependency must itself be able to run, and must not lead back here (A<->B)
    loop {
        let mut changed = false;
        for i in 0..out.len() {
            let Some(j) = out[i].dep.filter(|_| out[i].status == Status::Ready) else { continue };
            let (mut cur, mut steps) = (Some(j), 0);
            while let Some(k) = cur.filter(|k| *k != i && steps <= out.len()) {
                cur = out[k].dep;
                steps += 1
            }
            let r = if out[j].status != Status::Ready {
                "targetExists"
            } else if cur.is_some() {
                "cycle"
            } else {
                continue;
            };
            out[i].status = Status::Conflict;
            out[i].reason = Some(r);
            changed = true;
        }
        if !changed {
            return out;
        }
    }
}
fn order(p: &[Planned]) -> Vec<usize> {
    let (mut out, mut seen) = (vec![], vec![false; p.len()]);
    for i in 0..p.len() {
        let mut chain = vec![];
        let mut cur = Some(i);
        while let Some(k) = cur.filter(|k| !seen[*k]) {
            seen[k] = true;
            chain.push(k);
            cur = p[k].dep
        }
        out.extend(chain.into_iter().rev());
    }
    out.retain(|i| p[*i].status == Status::Ready);
    out
}

#[cfg(windows)]
fn wide(p: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let abs = std::path::absolute(p)?;
    let s: Vec<u16> = abs.as_os_str().encode_wide().collect();
    let (bs, q) = (b'\\' as u16, b'?' as u16);
    let mut out: Vec<u16> = if s.starts_with(&[bs, bs, q, bs]) {
        s
    } else if s.starts_with(&[bs, bs]) {
        r"\\?\UNC\".encode_utf16().chain(s[2..].iter().copied()).collect()
    } else {
        r"\\?\".encode_utf16().chain(s).collect()
    };
    out.push(0);
    Ok(out)
}
/// Atomic rename that fails when the target exists (std::fs::rename would replace it).
#[cfg(windows)]
fn rename_no_replace(a: &Path, b: &Path) -> io::Result<()> {
    let (a, b) = (wide(a)?, wide(b)?);
    // SAFETY: both buffers are NUL-terminated and outlive the call.
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(), b.as_ptr(), 0) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
/// Atomic rename that fails when the target exists. File systems that cannot promise this (NFS, some FUSE mounts)
/// get an empty file reserved under the new name first, which only ever replaces that reservation.
#[cfg(not(windows))]
fn rename_no_replace(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::from);
        let (a, b) = (c(a)?, c(b)?);
        // SAFETY: both strings are NUL-terminated and outlive the call.
        let r =
            unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) };
        if r == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if !matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)) {
            return Err(e);
        }
    }
    rename_by_reservation(a, b)
}
#[cfg(not(windows))]
fn rename_by_reservation(a: &Path, b: &Path) -> io::Result<()> {
    fs::symlink_metadata(a)?;
    fs::OpenOptions::new().write(true).create_new(true).open(b)?;
    fs::rename(a, b).inspect_err(|_| {
        let _ = fs::remove_file(b); // still our own empty file
    })
}
fn crc_of(p: &Path, cancel: &CancellationToken) -> Result<u32> {
    let mut f = fs::File::open(p)?;
    let (mut h, mut b) = (crc32fast::Hasher::new(), vec![0; 1 << 20]);
    loop {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let n = f.read(&mut b)?;
        if n == 0 {
            return Ok(h.finalize());
        }
        h.update(&b[..n]);
    }
}
/// Copy through a temporary name, verify by reading it back, then publish without replacing.
fn copy_verified(
    src: &Path,
    dst: &Path,
    tag: &str,
    cancel: &CancellationToken,
    bytes: &mut dyn FnMut(u64),
) -> Result<()> {
    let tmp = dst.with_file_name(format!(".mediabot-{tag}.part"));
    let run = |bytes: &mut dyn FnMut(u64)| -> Result<()> {
        let mut r = fs::File::open(src)?;
        let meta = r.metadata()?;
        let mut w = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let (mut h, mut b) = (crc32fast::Hasher::new(), vec![0; 1 << 20]);
        loop {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let n = r.read(&mut b)?;
            if n == 0 {
                break;
            }
            h.update(&b[..n]);
            w.write_all(&b[..n])?;
            bytes(n as u64);
        }
        if let Ok(t) = meta.modified() {
            let _ = w.set_modified(t);
        }
        w.sync_all()?;
        drop(w);
        if crc_of(&tmp, cancel)? != h.finalize() {
            return Err(Error::Other("verification failed after copy".into()));
        }
        Ok(rename_no_replace(&tmp, dst)?)
    };
    let existed = occupied(&tmp);
    let r = run(bytes);
    if r.is_err() && !existed {
        let _ = fs::remove_file(&tmp);
    } // only our own temporary file
    r
}
fn move_file(src: &Path, dst: &Path, tag: &str, cancel: &CancellationToken, bytes: &mut dyn FnMut(u64)) -> Result<()> {
    match rename_no_replace(src, dst) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_verified(src, dst, tag, cancel, bytes)?;
            fs::remove_file(src)
                .map_err(|e| Error::Other(format!("copied, but the original could not be removed: {e}")))
        }
        r => Ok(r?),
    }
}
fn mtime(p: &Path) -> Option<i64> {
    fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as i64)
}

fn make_dirs(db: &Db, batch: i64, dir: &Path) -> Result<()> {
    let missing: Vec<&Path> = dir.ancestors().take_while(|d| !d.as_os_str().is_empty() && !d.exists()).collect();
    fs::create_dir_all(dir)?;
    for d in missing.iter().rev() {
        db.conn().execute("INSERT INTO created_dirs VALUES (?1, ?2)", params![batch, d.to_string_lossy()])?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpRow {
    pub seq: i64,
    pub source: String,
    pub target: String,
    pub status: String,
    pub error: Option<String>,
    pub size: i64,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRow {
    pub id: i64,
    pub created: String,
    pub action: String,
    pub status: String,
    pub total: i64,
    pub done: i64,
    pub failed: i64,
    pub folder: String,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub batch_id: i64,
    pub status: String,
    pub done: usize,
    pub failed: usize,
    pub skipped: usize,
    pub ops: Vec<OpRow>,
}

fn set_op(db: &Db, batch: i64, seq: i64, status: &str, error: Option<&str>, mt: Option<i64>) -> Result<()> {
    db.conn().execute(
        "UPDATE ops SET status = ?3, error = ?4, mtime = COALESCE(?5, mtime) WHERE batch_id = ?1 AND seq = ?2",
        params![batch, seq, status, error, mt],
    )?;
    Ok(())
}
fn set_batch(db: &Db, batch: i64, status: &str) -> Result<()> {
    db.conn().execute("UPDATE batches SET status = ?2 WHERE id = ?1", params![batch, status])?;
    Ok(())
}

/// Re-validates, journals the whole batch, then runs it. Conflicts are only skipped when asked to.
pub fn execute(
    db: &Db,
    action: Action,
    items: &[Item],
    skip_conflicts: bool,
    cancel: &CancellationToken,
    mut progress: impl FnMut(Progress),
) -> Result<Report> {
    let p = plan(action, items);
    if !skip_conflicts && p.iter().any(|x| matches!(x.status, Status::Conflict | Status::Invalid)) {
        return Err(Error::Other("conflicts".into()));
    }
    let ord = order(&p);
    if ord.is_empty() {
        return Err(Error::Other("nothingToDo".into()));
    }
    let batch = {
        let mut c = db.conn();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO batches (created, action, status) VALUES (?1, ?2, 'running')",
            params![chrono::Local::now().to_rfc3339(), action.name()],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut st = tx.prepare(
                "INSERT INTO ops (batch_id, seq, source, target, status, size) VALUES (?1, ?2, ?3, ?4, 'planned', ?5)",
            )?;
            for (seq, &i) in ord.iter().enumerate() {
                st.execute(params![id, seq as i64, p[i].source, p[i].target, p[i].size as i64])?;
            }
        }
        tx.commit()?;
        id
    };
    let total: u64 = ord.iter().map(|&i| p[i].size.max(1)).sum();
    let (mut base, mut failed) = (0u64, 0);
    let mut cancelled = false;
    for (seq, &i) in ord.iter().enumerate() {
        let seq = seq as i64;
        if cancelled || cancel.is_cancelled() {
            cancelled = true;
            set_op(db, batch, seq, "skipped", None, None)?;
            continue;
        }
        let (src, dst) = (Path::new(&p[i].source), Path::new(&p[i].target));
        let label = dst.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        progress(Progress { done: base, total, label: label.clone() });
        set_op(db, batch, seq, "running", None, None)?;
        let mut part = 0;
        let mut bytes = |n: u64| {
            part += n;
            progress(Progress { done: base + part, total, label: label.clone() })
        };
        let tag = format!("{batch}-{seq}");
        let r = dst.parent().map_or(Ok(()), |d| make_dirs(db, batch, d)).and_then(|_| match action {
            Action::Rename | Action::Move => move_file(src, dst, &tag, cancel, &mut bytes),
            Action::Copy => copy_verified(src, dst, &tag, cancel, &mut bytes),
            Action::Hardlink => Ok(fs::hard_link(src, dst)?),
        });
        match r {
            Ok(()) => set_op(db, batch, seq, "done", None, mtime(dst))?,
            Err(Error::Cancelled) => {
                cancelled = true;
                set_op(db, batch, seq, "skipped", None, None)?
            }
            Err(e) => {
                failed += 1;
                set_op(db, batch, seq, "failed", Some(&e.to_string()), None)?
            }
        }
        base += p[i].size.max(1);
    }
    progress(Progress { done: base, total, label: String::new() });
    set_batch(
        db,
        batch,
        if cancelled {
            "cancelled"
        } else if failed > 0 {
            "partial"
        } else {
            "done"
        },
    )?;
    report(db, batch)
}

pub fn operations(db: &Db, batch: i64) -> Result<Vec<OpRow>> {
    let c = db.conn();
    let mut st =
        c.prepare("SELECT seq, source, target, status, error, size FROM ops WHERE batch_id = ?1 ORDER BY seq")?;
    let r = st
        .query_map([batch], |r| {
            Ok(OpRow {
                seq: r.get(0)?,
                source: r.get(1)?,
                target: r.get(2)?,
                status: r.get(3)?,
                error: r.get(4)?,
                size: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}
fn report(db: &Db, batch: i64) -> Result<Report> {
    let ops = operations(db, batch)?;
    let n = |s: &str| ops.iter().filter(|o| o.status == s).count();
    let status = db.conn().query_row("SELECT status FROM batches WHERE id = ?1", [batch], |r| r.get(0))?;
    Ok(Report { batch_id: batch, status, done: n("done"), failed: n("failed"), skipped: n("skipped"), ops })
}
pub fn history(db: &Db) -> Result<Vec<BatchRow>> {
    let c = db.conn();
    let mut st = c.prepare("SELECT b.id, b.created, b.action, b.status, COUNT(o.seq), SUM(o.status = 'done'), SUM(o.status = 'failed'), MIN(o.source) FROM batches b JOIN ops o ON o.batch_id = b.id GROUP BY b.id ORDER BY b.id DESC LIMIT 1000")?;
    let r = st
        .query_map([], |r| {
            Ok(BatchRow {
                id: r.get(0)?,
                created: r.get(1)?,
                action: r.get(2)?,
                status: r.get(3)?,
                total: r.get(4)?,
                done: r.get(5)?,
                failed: r.get(6)?,
                folder: r.get::<_, String>(7).map(|s| {
                    Path::new(&s)
                        .parent()
                        .and_then(|p| p.file_name())
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default()
                })?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(r)
}

/// Undo a batch in reverse order. Files changed since then are left alone and reported.
/// `recycle` disposes of copies; the application passes the recycle bin.
pub fn undo(
    db: &Db,
    batch: i64,
    recycle: &dyn Fn(&Path) -> Result<()>,
    cancel: &CancellationToken,
    mut progress: impl FnMut(Progress),
) -> Result<Report> {
    let action: String = db.conn().query_row("SELECT action FROM batches WHERE id = ?1", [batch], |r| r.get(0))?;
    let rows: Vec<(i64, String, String, i64, Option<i64>)> = {
        let c = db.conn();
        let mut st = c.prepare("SELECT seq, source, target, size, mtime FROM ops WHERE batch_id = ?1 AND status = 'done' ORDER BY seq DESC")?;
        let r = st
            .query_map([batch], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<rusqlite::Result<_>>()?;
        r
    };
    if rows.is_empty() {
        return Err(Error::Other("nothingToUndo".into()));
    }
    let total = rows.len() as u64;
    let mut problems = 0;
    for (n, (seq, source, target, size, mt)) in rows.iter().enumerate() {
        if cancel.is_cancelled() {
            problems += 1;
            break;
        }
        progress(Progress { done: n as u64, total, label: source.clone() });
        let (src, dst) = (Path::new(source), Path::new(target));
        let r = (|| -> Result<()> {
            let m = fs::metadata(dst).map_err(|_| Error::Other("the renamed file is no longer there".into()))?;
            if m.len() as i64 != *size || (mt.is_some() && mtime(dst) != *mt) {
                return Err(Error::Other("the file was modified afterwards".into()));
            }
            if action == "copy" || action == "hardlink" {
                if !src.exists() {
                    return Err(Error::Other("the original is missing, so the copy is kept".into()));
                }
                return recycle(dst);
            }
            if occupied(src) && key(source) != key(target) {
                return Err(Error::Other("the original name is in use again".into()));
            }
            if let Some(d) = src.parent() {
                fs::create_dir_all(d)?
            }
            move_file(dst, src, &format!("undo-{batch}-{seq}"), cancel, &mut |_| {})
        })();
        match r {
            Ok(()) => set_op(db, batch, *seq, "undone", None, None)?,
            Err(e) => {
                problems += 1;
                db.conn().execute(
                    "UPDATE ops SET error = ?3 WHERE batch_id = ?1 AND seq = ?2",
                    params![batch, seq, e.to_string()],
                )?;
            }
        }
    }
    let dirs: Vec<String> = {
        let c = db.conn();
        let mut st = c.prepare("SELECT path FROM created_dirs WHERE batch_id = ?1 ORDER BY rowid DESC")?;
        let r = st.query_map([batch], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        r
    };
    for d in dirs {
        let _ = fs::remove_dir(d);
    } // only succeeds for empty folders that this batch created
    set_batch(db, batch, if problems > 0 { "partiallyUndone" } else { "undone" })?;
    progress(Progress { done: total, total, label: String::new() });
    report(db, batch)
}

/// After a crash: compare the journal with the disk. Returns the affected batches.
pub fn recover(db: &Db) -> Result<Vec<i64>> {
    let ids: Vec<i64> = {
        let c = db.conn();
        let mut st = c.prepare("SELECT id FROM batches WHERE status = 'running'")?;
        let r = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        r
    };
    for id in &ids {
        for o in operations(db, *id)? {
            let (s, d) = (Path::new(&o.source), Path::new(&o.target));
            match o.status.as_str() {
                "running" if !s.exists() && d.exists() => set_op(db, *id, o.seq, "done", None, mtime(d))?,
                "running" => set_op(db, *id, o.seq, "failed", Some("interrupted"), None)?,
                "planned" => set_op(db, *id, o.seq, "skipped", None, None)?,
                _ => {}
            }
        }
        set_batch(db, *id, "interrupted")?;
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct T {
        d: tempfile::TempDir,
        db: Db,
    }
    impl T {
        fn new() -> Self {
            T { d: tempfile::tempdir().unwrap(), db: Db::memory().unwrap() }
        }
        fn p(&self, n: &str) -> String {
            n.split('/').fold(self.d.path().to_path_buf(), |p, s| p.join(s)).to_string_lossy().into_owned()
        }
        fn w(&self, n: &str, c: &str) {
            let p = self.p(n);
            fs::create_dir_all(Path::new(&p).parent().unwrap()).unwrap();
            fs::write(p, c).unwrap()
        }
        fn r(&self, n: &str) -> Option<String> {
            fs::read_to_string(self.p(n)).ok()
        }
        fn it(&self, l: &[(&str, &str)]) -> Vec<Item> {
            l.iter().map(|(a, b)| Item { source: self.p(a), target: self.p(b) }).collect()
        }
        fn go(&self, a: Action, l: &[(&str, &str)], skip: bool) -> Result<Report> {
            execute(&self.db, a, &self.it(l), skip, &CancellationToken::new(), |_| {})
        }
        fn undo(&self, id: i64) -> Report {
            undo(&self.db, id, &|p| Ok(fs::remove_file(p)?), &CancellationToken::new(), |_| {}).unwrap()
        }
        fn st(&self, a: Action, l: &[(&str, &str)]) -> Vec<(Status, Option<&'static str>)> {
            plan(a, &self.it(l)).into_iter().map(|p| (p.status, p.reason)).collect()
        }
    }
    use Status::*;

    #[test]
    fn os_rename_refuses_to_replace() {
        let t = T::new();
        t.w("a", "A");
        t.w("b", "B");
        assert_eq!(
            rename_no_replace(Path::new(&t.p("a")), Path::new(&t.p("b"))).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!((t.r("a"), t.r("b")), (Some("A".into()), Some("B".into())));
        assert!(copy_verified(Path::new(&t.p("a")), Path::new(&t.p("b")), "x", &CancellationToken::new(), &mut |_| {})
            .is_err());
        assert_eq!(t.r("b").as_deref(), Some("B"));
        assert_eq!(fs::read_dir(t.d.path()).unwrap().count(), 2, "temporary file removed");
    }
    #[cfg(not(windows))]
    #[test]
    fn reservation_never_replaces_a_file() {
        let t = T::new();
        t.w("a", "A");
        t.w("b", "B");
        let go = |a: &str, b: &str| rename_by_reservation(Path::new(&t.p(a)), Path::new(&t.p(b)));
        assert_eq!(go("a", "b").unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert!(go("missing", "c").is_err() && t.r("c").is_none());
        go("a", "c").unwrap();
        assert_eq!((t.r("a"), t.r("b").as_deref(), t.r("c").as_deref()), (None, Some("B"), Some("A")));
    }
    #[test]
    fn planning() {
        let t = T::new();
        for f in ["a", "b", "c", "x"] {
            t.w(f, f)
        }
        assert_eq!(t.st(Action::Rename, &[("a", "n1"), ("b", "n1")]), [(Conflict, Some("duplicateTarget")); 2]);
        assert_eq!(t.st(Action::Rename, &[("a", "x")]), [(Conflict, Some("targetExists"))]);
        assert_eq!(t.st(Action::Rename, &[("a", "a")]), [(Unchanged, None)]);
        assert_eq!(t.st(Action::Rename, &[("a", "A")]), [(Ready, None)]);
        #[cfg(target_os = "linux")]
        {
            t.w("X", "another file");
            assert_eq!(t.st(Action::Rename, &[("x", "X")]), [(Conflict, Some("targetExists"))]);
            assert_eq!(t.st(Action::Rename, &[("a", "q"), ("b", "Q")]), [(Ready, None); 2]);
        }
        assert_eq!(t.st(Action::Rename, &[("zz", "q")]), [(Invalid, Some("missingSource"))]);
        assert_eq!(t.st(Action::Rename, &[("a", "b"), ("b", "c"), ("c", "d")]), [(Ready, None); 3]);
        assert_eq!(t.st(Action::Copy, &[("a", "b"), ("b", "q")]), [(Conflict, Some("targetExists")), (Ready, None)]);
        assert!(t.st(Action::Rename, &[("a", "b"), ("b", "a")]).iter().all(|s| s.0 == Conflict));
        // c cannot move, so neither can b, so neither can a
        assert!(t.st(Action::Rename, &[("a", "b"), ("b", "c"), ("c", "x")]).iter().all(|s| s.0 == Conflict));
        assert_eq!(t.st(Action::Move, &[("a", "../y")])[0].1, Some("badTarget"));
        assert_eq!(t.st(Action::Rename, &[("a", &"n".repeat(300))])[0].1, Some("nameTooLong"));
        assert_eq!(t.st(Action::Rename, &[("a", "q"), ("a", "r")])[1].1, Some("duplicateSource"));
    }
    #[test]
    fn chain_runs_in_the_right_order_and_undoes() {
        let t = T::new();
        for f in ["a", "b", "c"] {
            t.w(f, f)
        }
        let r = t.go(Action::Rename, &[("a", "b"), ("b", "c"), ("c", "d")], false).unwrap();
        assert_eq!((r.done, r.failed, r.status.as_str()), (3, 0, "done"));
        assert_eq!(
            (t.r("a"), t.r("b").as_deref(), t.r("c").as_deref(), t.r("d").as_deref()),
            (None, Some("a"), Some("b"), Some("c"))
        );
        assert_eq!(t.undo(r.batch_id).status, "undone");
        assert_eq!(
            (t.r("a").as_deref(), t.r("b").as_deref(), t.r("c").as_deref(), t.r("d")),
            (Some("a"), Some("b"), Some("c"), None)
        );
    }
    #[test]
    fn move_into_folders_and_undo_removes_only_own_empty_folders() {
        let t = T::new();
        t.w("in/Őrült.mkv", "1");
        t.w("in/b.mkv", "2");
        t.w("lib/keep.txt", "k");
        let r = t
            .go(
                Action::Move,
                &[("in/Őrült.mkv", "lib/Film (2010)/Őrült.mkv"), ("in/b.mkv", "lib/Más/1. évad/b.mkv")],
                false,
            )
            .unwrap();
        assert_eq!(t.r("lib/Film (2010)/Őrült.mkv").as_deref(), Some("1"));
        t.w("lib/Más/user.txt", "mine");
        t.undo(r.batch_id);
        assert_eq!(
            (t.r("in/Őrült.mkv").as_deref(), t.r("lib/keep.txt").as_deref(), t.r("lib/Más/user.txt").as_deref()),
            (Some("1"), Some("k"), Some("mine"))
        );
        assert!(!Path::new(&t.p("lib/Film (2010)")).exists() && !Path::new(&t.p("lib/Más/1. évad")).exists());
    }
    #[test]
    fn conflicts_block_unless_skipped() {
        let t = T::new();
        t.w("a", "A");
        t.w("b", "B");
        t.w("x", "X");
        assert!(t.go(Action::Rename, &[("a", "x"), ("b", "y")], false).is_err());
        assert_eq!(t.r("b").as_deref(), Some("B"));
        let r = t.go(Action::Rename, &[("a", "x"), ("b", "y")], true).unwrap();
        assert_eq!(
            (r.done, t.r("a").as_deref(), t.r("x").as_deref(), t.r("y").as_deref()),
            (1, Some("A"), Some("X"), Some("B"))
        );
    }
    #[test]
    fn partial_failure_is_reported_per_file() {
        let t = T::new();
        t.w("a", "A");
        t.w("b", "B");
        t.w("file", "F");
        // the "folder" of the first target is really a file
        let r = t.go(Action::Move, &[("a", "file/a"), ("b", "ok/b")], false).unwrap();
        assert_eq!((r.status.as_str(), r.done, r.failed), ("partial", 1, 1));
        assert!(r.ops[0].error.is_some());
        assert_eq!(
            (t.r("a").as_deref(), t.r("ok/b").as_deref(), t.r("file").as_deref()),
            (Some("A"), Some("B"), Some("F"))
        );
    }
    #[test]
    fn copy_and_hardlink_keep_the_source() {
        let t = T::new();
        t.w("a", "A");
        let r = t.go(Action::Copy, &[("a", "c/a")], false).unwrap();
        assert_eq!((t.r("a").as_deref(), t.r("c/a").as_deref()), (Some("A"), Some("A")));
        assert_eq!(mtime(Path::new(&t.p("a"))), mtime(Path::new(&t.p("c/a"))));
        t.undo(r.batch_id);
        assert_eq!((t.r("a").as_deref(), t.r("c/a")), (Some("A"), None));
        let r = t.go(Action::Hardlink, &[("a", "h")], false).unwrap();
        assert_eq!(t.r("h").as_deref(), Some("A"));
        t.undo(r.batch_id);
        assert_eq!(t.r("a").as_deref(), Some("A"));
    }
    #[test]
    fn undo_leaves_changed_or_blocked_files_alone() {
        let t = T::new();
        t.w("a", "A");
        t.w("b", "B");
        let r = t.go(Action::Rename, &[("a", "a2"), ("b", "b2")], false).unwrap();
        t.w("a2", "edited");
        t.w("b", "new file with the old name");
        let u = t.undo(r.batch_id);
        assert_eq!((u.status.as_str(), u.done), ("partiallyUndone", 2));
        assert!(u.ops.iter().all(|o| o.error.is_some()));
        assert_eq!(
            (t.r("a2").as_deref(), t.r("b").as_deref(), t.r("b2").as_deref()),
            (Some("edited"), Some("new file with the old name"), Some("B"))
        );
    }
    #[test]
    fn cancel_stops_and_reports() {
        let t = T::new();
        for i in 0..5 {
            t.w(&format!("f{i}"), "x")
        }
        let c = CancellationToken::new();
        let l: Vec<_> = (0..5).map(|i| Item { source: t.p(&format!("f{i}")), target: t.p(&format!("g{i}")) }).collect();
        let mut n = 0;
        let r = execute(&t.db, Action::Rename, &l, false, &c, |_| {
            n += 1;
            if n == 3 {
                c.cancel()
            }
        })
        .unwrap();
        assert_eq!((r.status.as_str(), r.done + r.skipped), ("cancelled", 5));
        assert!(r.done >= 2 && r.skipped >= 1);
        assert_eq!(t.undo(r.batch_id).status, "undone");
        assert!((0..5).all(|i| t.r(&format!("f{i}")).is_some()));
    }
    #[test]
    fn cancelled_copy_leaves_no_partial_file() {
        let t = T::new();
        t.w("a", &"x".repeat(3 << 20));
        let c = CancellationToken::new();
        let r = execute(&t.db, Action::Copy, &t.it(&[("a", "out/b")]), false, &c, |p| {
            if p.done > 0 && p.done < p.total {
                c.cancel()
            }
        })
        .unwrap();
        assert_eq!((r.status.as_str(), r.done), ("cancelled", 0));
        assert_eq!(fs::read_dir(t.p("out")).unwrap().count(), 0);
    }
    #[test]
    fn recovery_after_a_crash() {
        let t = T::new();
        t.w("b2", "B");
        t.w("c", "C");
        t.db.conn().execute_batch("INSERT INTO batches VALUES (7, 'now', 'rename', 'running')").unwrap();
        for (i, (s, d, st)) in [("b", "b2", "running"), ("c", "c2", "planned")].iter().enumerate() {
            t.db.conn()
                .execute(
                    "INSERT INTO ops (batch_id, seq, source, target, status, size) VALUES (7, ?1, ?2, ?3, ?4, 1)",
                    params![i as i64, t.p(s), t.p(d), st],
                )
                .unwrap();
        }
        assert_eq!(recover(&t.db).unwrap(), [7]);
        let o = operations(&t.db, 7).unwrap();
        assert_eq!((o[0].status.as_str(), o[1].status.as_str()), ("done", "skipped"));
        t.undo(7);
        assert_eq!(t.r("b").as_deref(), Some("B"));
        assert!(recover(&t.db).unwrap().is_empty());
    }
    #[test]
    fn long_paths_and_case_changes() {
        let t = T::new();
        t.w("film.mkv", "1");
        let deep = format!("{}/{}/Film.mkv", "á".repeat(if cfg!(windows) { 150 } else { 120 }), "b".repeat(150));
        let r = t.go(Action::Move, &[("film.mkv", &deep)], false).unwrap();
        assert_eq!((r.done, t.r(&deep).as_deref()), (1, Some("1")), "{:?}", r.ops[0].error);
        t.undo(r.batch_id);
        let r = t.go(Action::Rename, &[("film.mkv", "FILM.mkv")], false).unwrap();
        assert_eq!(r.done, 1);
        assert!(fs::read_dir(t.d.path()).unwrap().any(|e| e.unwrap().file_name() == "FILM.mkv"));
        assert_eq!(t.undo(r.batch_id).status, "undone");
    }
    #[test]
    fn target_paths() {
        let s = Path::new("C:/in/a.mkv");
        assert_eq!(target_path(s, "F (1)/F", ".mkv", Action::Rename, None), Path::new("C:/in").join("F.mkv"));
        assert_eq!(
            target_path(s, "F v1.5/F", ".hu.srt", Action::Copy, Some(Path::new("D:/m"))),
            Path::new("D:/m").join("F v1.5").join("F.hu.srt")
        );
    }
}
