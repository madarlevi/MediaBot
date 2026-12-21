//! Thin adapters between the UI and mediabot-core. Errors carry a stable `code` that the UI translates.
use crate::state::{App, SECRETS};
use futures::{stream, StreamExt};
use mediabot_core::{
    dupes,
    hash::{self, Algo},
    matcher::{self, Mode},
    media::{self, MediaInfo},
    model::*,
    opensubtitles::{self, SubQuery, SubResult},
    ops::{self, Action, Item},
    scan, subs, template, Error,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Serialize)]
pub struct CmdError {
    code: &'static str,
    message: String,
}
impl From<Error> for CmdError {
    fn from(e: Error) -> Self {
        let code = match &e {
            Error::Auth { .. } => "auth",
            Error::NotConfigured(_) => "notConfigured",
            Error::Net(_) => "network",
            Error::Api { .. } => "api",
            Error::Cancelled => "cancelled",
            Error::Template(_) => "template",
            Error::Other(s) => match s.as_str() {
                "conflicts" => "conflicts",
                "nothingToDo" => "nothingToDo",
                "nothingToUndo" => "nothingToUndo",
                _ => "other",
            },
            _ => "other",
        };
        CmdError { code, message: e.to_string() }
    }
}
type R<T> = Result<T, CmdError>;
type St<'a> = State<'a, App>;

/// Progress events, at most one per 60 ms so large batches cannot flood the UI.
fn reporter(h: &AppHandle, job: &str) -> impl FnMut(Progress) + Send + 'static {
    let (h, job, mut last) = (h.clone(), job.to_string(), None::<Instant>);
    move |p| {
        if p.done < p.total && last.is_some_and(|t| t.elapsed() < Duration::from_millis(60)) {
            return;
        }
        last = Some(Instant::now());
        let _ =
            h.emit("progress", serde_json::json!({ "job": job, "done": p.done, "total": p.total, "label": p.label }));
    }
}
/// Run blocking work off the async runtime with access to the application state.
async fn blocking<T: Send + 'static>(
    h: &AppHandle,
    f: impl FnOnce(&App) -> mediabot_core::Result<T> + Send + 'static,
) -> R<T> {
    let h = h.clone();
    tauri::async_runtime::spawn_blocking(move || f(&h.state::<App>()))
        .await
        .map_err(|e| Error::Other(e.to_string()))?
        .map_err(Into::into)
}

#[tauri::command]
pub fn settings_get(s: St) -> R<Option<String>> {
    Ok(s.db.get_setting("app")?)
}
#[tauri::command]
pub fn settings_set(s: St, value: String) -> R<()> {
    serde_json::from_str::<serde_json::Value>(&value).map_err(Error::from)?;
    Ok(s.db.set_setting("app", &value)?)
}
#[tauri::command]
pub fn secret_set(s: St, key: String, value: String) -> R<()> {
    Ok(s.set_secret(&key, value.trim())?)
}
/// Secrets never travel back to the UI, only whether they are set.
#[tauri::command]
pub fn secrets_present(s: St) -> BTreeMap<&'static str, bool> {
    SECRETS.iter().map(|k| (*k, !s.secret(k).is_empty())).collect()
}
#[tauri::command]
pub fn cancel(s: St, job: String) {
    if let Some(t) = s.jobs.lock().unwrap().get(&job) {
        t.cancel()
    }
}
#[tauri::command]
pub async fn test_tmdb(s: St<'_>) -> R<()> {
    Ok(s.tmdb()?.test().await?)
}
#[tauri::command]
pub async fn test_opensubtitles(s: St<'_>) -> R<Option<i64>> {
    Ok(s.os()?.test().await?)
}
#[tauri::command]
pub async fn test_ffprobe(s: St<'_>) -> R<String> {
    Ok(media::version(s.setting::<String>("ffprobePath").as_deref()).await?)
}
#[tauri::command]
pub fn cache_clear(s: St) -> R<usize> {
    Ok(s.db.cache_clear()?)
}
#[tauri::command]
pub fn confirmed_clear(s: St) -> R<usize> {
    Ok(s.db.confirmed_clear()?)
}

#[tauri::command]
pub async fn scan_files(h: AppHandle, job: String, paths: Vec<PathBuf>, recursive: bool) -> R<scan::ScanResult> {
    let mut rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        scan::scan(&paths, recursive, &j.token, |n| rep(Progress { done: n as u64, total: 0, label: String::new() }))
    })
    .await
}
#[tauri::command]
pub async fn match_files(
    h: AppHandle,
    s: St<'_>,
    job: String,
    files: Vec<MediaFile>,
    mode: Mode,
    lang: String,
) -> R<Vec<MatchResult>> {
    let j = s.job(&job);
    let t = s.tmdb()?;
    Ok(matcher::match_files(&t, &s.db, &files, mode, &lang, &j.token, reporter(&h, &job)).await?)
}
#[tauri::command]
pub async fn search_titles(s: St<'_>, kind: Kind, query: String, year: Option<u16>, lang: String) -> R<Vec<Candidate>> {
    let q = query.trim();
    // "tmdb:603" or a bare number inside a tmdb link would be ambiguous with titles, so only the prefix is special
    if let Some(id) = q.strip_prefix("tmdb:").and_then(|x| x.trim().parse::<u64>().ok()) {
        let t = s.tmdb()?;
        let i = if kind == Kind::Movie { t.movie(id, &lang).await? } else { t.show(id, &lang).await?.info };
        return Ok(vec![Candidate {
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
        }]);
    }
    Ok(s.tmdb()?.search(kind, q, year, &lang).await?)
}
#[tauri::command]
pub async fn resolve_match(
    s: St<'_>,
    files: Vec<MediaFile>,
    kind: Kind,
    id: u64,
    lang: String,
    remember: bool,
) -> R<Vec<MatchResult>> {
    let refs: Vec<&MediaFile> = files.iter().collect();
    let r = matcher::resolve(&*s.tmdb()?, kind, id, &refs, &lang, 1.0, true).await?;
    if remember {
        for f in &files {
            s.db.confirm(&matcher::confirm_key(kind, &f.parsed), id)?
        }
    }
    Ok(r)
}
#[derive(Serialize)]
pub struct EpisodeList {
    info: MatchInfo,
    episodes: Vec<EpisodeInfo>,
}
#[tauri::command]
pub async fn episode_list(s: St<'_>, id: u64, lang: String, season: Option<u32>) -> R<EpisodeList> {
    let t = s.tmdb()?;
    let show = t.show(id, &lang).await?;
    let mut episodes = vec![];
    for (n, _) in show.seasons.iter().filter(|x| season.is_none_or(|s| s == x.0)) {
        episodes.extend(t.season(id, *n, &lang).await?)
    }
    Ok(EpisodeList { info: show.info, episodes })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeReport {
    ok: usize,
    errors: Vec<String>,
}
#[tauri::command]
pub async fn probe_files(h: AppHandle, s: St<'_>, job: String, paths: Vec<String>) -> R<ProbeReport> {
    let j = s.job(&job);
    let exe: Option<String> = s.setting("ffprobePath");
    let todo: Vec<String> = {
        let m = s.probes.lock().unwrap();
        paths.into_iter().filter(|p| !m.contains_key(p)).collect()
    };
    let (total, mut done, mut errors, mut rep) = (todo.len() as u64, 0, vec![], reporter(&h, &job));
    let mut st = stream::iter(todo.into_iter().map(|p| {
        let exe = exe.clone();
        async move {
            let r = media::probe(exe.as_deref(), Path::new(&p)).await;
            (p, r)
        }
    }))
    .buffer_unordered(4);
    loop {
        let n = tokio::select! { _ = j.token.cancelled() => return Err(Error::Cancelled.into()), n = st.next() => n };
        let Some((p, r)) = n else { break };
        done += 1;
        rep(Progress { done, total, label: p.clone() });
        match r {
            Ok(m) => {
                s.probes.lock().unwrap().insert(p, m);
            }
            Err(e @ Error::NotConfigured(_)) => return Err(e.into()),
            Err(e) => errors.push(format!("{p}: {e}")),
        }
    }
    Ok(ProbeReport { ok: done as usize - errors.len(), errors })
}
#[tauri::command]
pub async fn media_info(s: St<'_>, path: String) -> R<MediaInfo> {
    if let Some(m) = s.probes.lock().unwrap().get(&path) {
        return Ok(m.clone());
    }
    let m = media::probe(s.setting::<String>("ffprobePath").as_deref(), Path::new(&path)).await?;
    s.probes.lock().unwrap().insert(path, m.clone());
    Ok(m)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewItem {
    file: MediaFile,
    info: Option<MatchInfo>,
    override_name: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewReq {
    action: Action,
    movie_format: String,
    tv_format: String,
    movie_dest: Option<String>,
    tv_dest: Option<String>,
    items: Vec<PreviewItem>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    name: Option<String>,
    target: Option<String>,
    status: Option<ops::Status>,
    reason: Option<String>,
}

#[tauri::command]
pub async fn preview(h: AppHandle, req: PreviewReq) -> R<Vec<PreviewRow>> {
    blocking(&h, move |s| {
        let (mf, tf) = (template::compile(&req.movie_format)?, template::compile(&req.tv_format)?);
        let dest = |d: &Option<String>| d.as_ref().filter(|d| !d.trim().is_empty()).map(PathBuf::from);
        let (md, td) = (dest(&req.movie_dest), dest(&req.tv_dest));
        let probes = s.probes.lock().unwrap();
        let mut rows: Vec<PreviewRow> = vec![];
        let (mut items, mut at) = (vec![], vec![]);
        for (i, it) in req.items.iter().enumerate() {
            let tv = it.info.as_ref().is_some_and(|m| m.kind == Kind::Episode);
            let rendered = match (&it.override_name, &it.info) {
                (Some(o), _) => {
                    let n = o
                        .split(['/', '\\'])
                        .map(template::clean_segment)
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join("/");
                    if n.is_empty() {
                        Err(Error::Template("empty name".into()))
                    } else {
                        Ok(n)
                    }
                }
                (None, Some(m)) => (if tv { &tf } else { &mf }).render(&template::vars(
                    &it.file,
                    Some(m),
                    probes.get(&it.file.path),
                    i + 1,
                )),
                _ => {
                    rows.push(PreviewRow { name: None, target: None, status: None, reason: None });
                    continue;
                }
            };
            match rendered {
                Err(e) => rows.push(PreviewRow {
                    name: None,
                    target: None,
                    status: Some(ops::Status::Invalid),
                    reason: Some(e.to_string()),
                }),
                Ok(name) => {
                    let suffix = match &it.file.parsed.sub_lang {
                        Some(l) if it.file.is_subtitle => format!(".{l}.{}", it.file.ext),
                        _ => format!(".{}", it.file.ext),
                    };
                    let t = ops::target_path(
                        Path::new(&it.file.path),
                        &name,
                        &suffix,
                        req.action,
                        (if tv { &td } else { &md }).as_deref(),
                    )
                    .to_string_lossy()
                    .into_owned();
                    items.push(Item { source: it.file.path.clone(), target: t.clone() });
                    at.push(i);
                    rows.push(PreviewRow { name: Some(name), target: Some(t), status: None, reason: None });
                }
            }
        }
        drop(probes);
        for (p, i) in ops::plan(req.action, &items).into_iter().zip(at) {
            rows[i].status = Some(p.status);
            rows[i].reason = p.reason.map(String::from);
        }
        Ok(rows)
    })
    .await
}
fn sample(kind: Kind) -> (MediaFile, MatchInfo, MediaInfo) {
    let tv = kind == Kind::Episode;
    let f = scan::media_file(
        Path::new(if tv {
            "D:/Media/Firefly.S01E01.1080p.BluRay.x264-GRP.mkv"
        } else {
            "D:/Media/Metropolis.1927.1080p.BluRay.x264-GRP.mkv"
        }),
        1,
    );
    let m = MatchInfo {
        kind,
        tmdb_id: if tv { 1437 } else { 19 },
        imdb_id: Some(if tv { "tt0303461" } else { "tt0017136" }.into()),
        name: if tv { "Firefly" } else { "Metropolis" }.into(),
        original_name: if tv { "Firefly" } else { "Metropolis" }.into(),
        year: Some(if tv { 2002 } else { 1927 }),
        overview: String::new(),
        poster: None,
        genres: vec![if tv { "Sci-Fi" } else { "Drama" }.into()],
        rating: 8.1,
        director: Some(if tv { "Joss Whedon" } else { "Fritz Lang" }.into()),
        certification: Some("PG-13".into()),
        runtime: Some(if tv { 45 } else { 153 }),
        episodes: if tv {
            vec![EpisodeInfo {
                season: 1,
                number: 1,
                title: "Serenity".into(),
                airdate: Some("2002-12-20".into()),
                overview: String::new(),
            }]
        } else {
            vec![]
        },
    };
    (
        f,
        m,
        MediaInfo {
            width: Some(1920),
            height: Some(1080),
            video_codec: Some("h264".into()),
            audio_codec: Some("ac3".into()),
            ..Default::default()
        },
    )
}
/// Live preview in the format editor: uses the selected file, or a built-in sample.
#[tauri::command]
pub fn format_check(s: St, format: String, kind: Kind, file: Option<MediaFile>, info: Option<MatchInfo>) -> R<String> {
    let t = template::compile(&format)?;
    Ok(match (file, info) {
        (Some(f), Some(i)) if i.kind == kind => {
            let p = s.probes.lock().unwrap();
            t.render(&template::vars(&f, Some(&i), p.get(&f.path), 1))
        }
        _ => {
            let (f, i, p) = sample(kind);
            t.render(&template::vars(&f, Some(&i), Some(&p), 1))
        }
    }?)
}
#[tauri::command]
pub fn list_render(format: String, from: u32, to: u32) -> R<Vec<String>> {
    if to < from || to - from >= 100_000 {
        return Err(Error::Other("invalid range".into()).into());
    }
    let t = template::compile(&format)?;
    Ok((from..=to)
        .map(|i| t.render(&template::Vars::from([("i", i.to_string())])))
        .collect::<mediabot_core::Result<_>>()?)
}

#[tauri::command]
pub async fn execute(
    h: AppHandle,
    job: String,
    action: Action,
    items: Vec<Item>,
    skip_conflicts: bool,
) -> R<ops::Report> {
    let rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        ops::execute(&s.db, action, &items, skip_conflicts, &j.token, rep)
    })
    .await
}
#[tauri::command]
pub fn history(s: St) -> R<Vec<ops::BatchRow>> {
    Ok(ops::history(&s.db)?)
}
#[tauri::command]
pub fn history_ops(s: St, batch: i64) -> R<Vec<ops::OpRow>> {
    Ok(ops::operations(&s.db, batch)?)
}
#[tauri::command]
pub fn interrupted(s: St) -> Vec<i64> {
    s.interrupted.clone()
}
#[tauri::command]
pub async fn undo(h: AppHandle, job: String, batch: i64) -> R<ops::Report> {
    let rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        ops::undo(&s.db, batch, &|p| trash::delete(p).map_err(|e| Error::Other(e.to_string())), &j.token, rep)
    })
    .await
}

#[tauri::command]
pub async fn sub_existing(h: AppHandle, paths: Vec<String>) -> R<Vec<Vec<subs::LocalSub>>> {
    blocking(&h, move |_| Ok(paths.iter().map(|p| subs::existing(Path::new(p))).collect())).await
}
/// With a file: hash + name (and TMDB id when known). Without: free text search.
#[tauri::command]
pub async fn sub_search(
    h: AppHandle,
    s: St<'_>,
    file: Option<MediaFile>,
    info: Option<MatchInfo>,
    mut query: SubQuery,
) -> R<Vec<SubResult>> {
    let os = s.os()?;
    let mut stem = query.query.clone().unwrap_or_default();
    if let Some(f) = &file {
        stem = f.stem.clone();
        let p = &f.parsed;
        query.is_episode = p.kind == Kind::Episode;
        query.season = p.season;
        query.episode = p.episodes.first().copied();
        query.year = p.year;
        query.query = Some(p.title.clone());
        if let Some(i) = &info {
            query.tmdb_id = Some(i.tmdb_id);
            query.is_episode = i.kind == Kind::Episode;
            if let Some(e) = i.episodes.first() {
                query.season = Some(e.season);
                query.episode = Some(e.number)
            }
        }
        let path = f.path.clone();
        query.moviehash = blocking(&h, move |_| hash::movie_hash(Path::new(&path))).await?;
    }
    let mut r = os.search(&query).await?;
    opensubtitles::rank(&mut r, &stem, &query.languages);
    Ok(r)
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    path: String,
    encoding: &'static str,
    remaining: Option<i64>,
}
#[tauri::command]
pub async fn sub_download(h: AppHandle, s: St<'_>, video: String, file_id: u64, lang: String) -> R<Saved> {
    if !Path::new(&video).is_file() {
        return Err(Error::Other(format!("{video}: not found")).into());
    }
    let d = s.os()?.download(file_id).await?;
    let utf8 = s.setting("subUtf8").unwrap_or(true);
    let remaining = d.remaining;
    blocking(&h, move |_| {
        let enc = subs::to_utf8(&d.bytes, Some(&lang)).1;
        let p = subs::save(Path::new(&video), &lang, &d.bytes, utf8)?;
        Ok(Saved { path: p.to_string_lossy().into_owned(), encoding: enc, remaining })
    })
    .await
}

#[derive(Serialize)]
pub struct HashRow {
    name: String,
    path: String,
    hash: Option<String>,
    expected: Option<String>,
    error: Option<String>,
}
/// `expected` pairs come from verify_load; without them the checksums are just computed.
#[tauri::command]
pub async fn checksums(h: AppHandle, job: String, paths: Vec<PathBuf>, algo: Algo) -> R<Vec<HashRow>> {
    let mut rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        let mut list = vec![];
        for p in &paths {
            let base = if p.is_dir() { p.clone() } else { p.parent().unwrap_or(p).to_path_buf() };
            for f in walk(p) {
                list.push((f.strip_prefix(&base).unwrap_or(&f).to_string_lossy().replace('\\', "/"), f, None))
            }
        }
        hash_all(list, algo, &j.token, &mut rep)
    })
    .await
}
#[tauri::command]
pub async fn verify_load(h: AppHandle, job: String, path: PathBuf) -> R<(Algo, Vec<HashRow>)> {
    let mut rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        let algo = path
            .extension()
            .and_then(|e| hash::algo_for_ext(&e.to_string_lossy()))
            .ok_or_else(|| Error::Other("unsupported checksum file".into()))?;
        let text = subs::to_utf8(&std::fs::read(&path)?, None).0;
        let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let list =
            hash::parse_lines(algo, &text).into_iter().map(|(n, e)| (n.clone(), dir.join(&n), Some(e))).collect();
        Ok((algo, hash_all(list, algo, &j.token, &mut rep)?))
    })
    .await
}
fn walk(p: &Path) -> Vec<PathBuf> {
    if p.is_file() {
        return vec![p.into()];
    }
    let mut e: Vec<_> = std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink()))
        .map(|e| e.path())
        .collect();
    e.sort();
    e.iter().flat_map(|p| walk(p)).collect()
}
fn hash_all(
    list: Vec<(String, PathBuf, Option<String>)>,
    algo: Algo,
    c: &mediabot_core::CancellationToken,
    rep: &mut impl FnMut(Progress),
) -> mediabot_core::Result<Vec<HashRow>> {
    let total: u64 = list.iter().map(|f| std::fs::metadata(&f.1).map(|m| m.len()).unwrap_or(0)).sum();
    let mut done = 0;
    let mut out = vec![];
    for (name, path, expected) in list {
        let r = hash::checksum(&path, algo, c, |n| {
            done += n;
            rep(Progress { done, total, label: name.clone() })
        });
        let (hash, error) = match r {
            Ok(h) => (Some(h), None),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => (None, Some(e.to_string())),
        };
        out.push(HashRow { name, path: path.to_string_lossy().into_owned(), hash, expected, error });
    }
    Ok(out)
}
#[tauri::command]
pub fn checksum_text(algo: Algo, rows: Vec<(String, String)>) -> String {
    rows.iter().map(|(n, h)| hash::format_line(algo, n, h) + "\r\n").collect()
}
/// Target chosen in the native save dialog, which asks before replacing.
#[tauri::command]
pub fn save_text(path: PathBuf, text: String) -> R<()> {
    Ok(std::fs::write(path, text).map_err(Error::from)?)
}
#[tauri::command]
pub async fn find_duplicates(
    h: AppHandle,
    job: String,
    files: Vec<(String, u64)>,
) -> R<(Vec<dupes::DupeGroup>, Vec<String>)> {
    let mut rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        dupes::find(&files, &j.token, |done, total| rep(Progress { done, total, label: String::new() }))
    })
    .await
}
/// Opens one of a fixed set of pages in the default browser; the UI cannot pass an arbitrary address.
#[tauri::command]
pub fn open_link(which: String) -> R<()> {
    let url = match which.as_str() {
        "tmdbKey" => "https://www.themoviedb.org/settings/api",
        "osKey" => "https://www.opensubtitles.com/en/consumers",
        "tmdb" => "https://www.themoviedb.org",
        "source" => "https://github.com/madarlevi/MediaBot",
        _ => return Err(Error::Other("unknown link".into()).into()),
    };
    std::process::Command::new("explorer").arg(url).spawn().map_err(Error::from)?;
    Ok(())
}
#[tauri::command]
pub fn reveal(path: String) -> R<()> {
    let p = Path::new(&path);
    if !p.exists() || path.contains('"') {
        return Err(Error::Other(format!("{path}: not found")).into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.replace('/', "\\")))
            .spawn()
            .map_err(Error::from)?;
    }
    Ok(())
}
