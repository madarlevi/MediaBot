//! Thin adapters between the window and mediabot-core. Errors carry a stable `code` that the UI translates.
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
    provider::Id,
    scan, subs, template,
    tvdb::Tvdb,
    Error,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Debug, Serialize)]
pub struct CmdError {
    pub code: &'static str,
    pub message: String,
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
                "badId" => "badId",
                _ => "other",
            },
            _ => "other",
        };
        CmdError { code, message: e.to_string() }
    }
}
pub type R<T> = Result<T, CmdError>;

/// What a command needs: the application state and a way to report progress to the window.
pub type Report = dyn Fn(&str, Progress) + Send + Sync;
#[derive(Clone)]
pub struct Ctx {
    pub app: Arc<App>,
    pub progress: Arc<Report>,
}

/// Progress events, at most one per 60 ms so large batches cannot flood the window.
fn reporter(h: &Ctx, job: &str) -> impl FnMut(Progress) + Send + 'static {
    let (h, job, mut last) = (h.clone(), job.to_string(), None::<Instant>);
    move |p| {
        if p.done < p.total && last.is_some_and(|t| t.elapsed() < Duration::from_millis(60)) {
            return;
        }
        last = Some(Instant::now());
        (h.progress)(&job, p);
    }
}
/// Run blocking work off the async runtime with access to the application state.
async fn blocking<T: Send + 'static>(
    h: &Ctx,
    f: impl FnOnce(&App) -> mediabot_core::Result<T> + Send + 'static,
) -> R<T> {
    let app = h.app.clone();
    tokio::task::spawn_blocking(move || f(&app)).await.map_err(|e| Error::Other(e.to_string()))?.map_err(Into::into)
}

pub fn settings_get(s: &App) -> R<Option<String>> {
    Ok(s.db.get_setting("app")?)
}
pub fn settings_set(s: &App, value: String) -> R<()> {
    serde_json::from_str::<serde_json::Value>(&value).map_err(Error::from)?;
    Ok(s.db.set_setting("app", &value)?)
}
pub fn secret_set(s: &App, key: String, value: String) -> R<()> {
    Ok(s.set_secret(&key, value.trim())?)
}
/// Secrets never travel back to the UI, only whether they are set.
pub fn secrets_present(s: &App) -> BTreeMap<&'static str, bool> {
    SECRETS.iter().map(|k| (*k, !s.secret(k).is_empty())).collect()
}
pub fn cancel(s: &App, job: String) {
    if let Some(t) = s.jobs.lock().unwrap().get(&job) {
        t.cancel()
    }
}
pub async fn test_tmdb(s: &App) -> R<()> {
    Ok(s.tmdb()?.test().await?)
}
pub async fn test_tvdb(s: &App) -> R<()> {
    Ok(s.tvdb()?.test().await?)
}
pub async fn test_opensubtitles(s: &App) -> R<Option<i64>> {
    Ok(s.os()?.test().await?)
}
pub async fn test_ffprobe(s: &App) -> R<String> {
    Ok(media::version(s.setting::<String>("ffprobePath").as_deref()).await?)
}
pub fn cache_clear(s: &App) -> R<usize> {
    Ok(s.db.cache_clear()?)
}
pub fn confirmed_clear(s: &App) -> R<usize> {
    Ok(s.db.confirmed_clear()?)
}

pub async fn scan_files(h: Ctx, job: String, paths: Vec<PathBuf>, recursive: bool) -> R<scan::ScanResult> {
    let mut rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        scan::scan(&paths, recursive, &j.token, |n| rep(Progress { done: n as u64, total: 0, label: String::new() }))
    })
    .await
}
/// `chosen` asks one service only; otherwise `prefer` says where movies and series are looked up.
pub async fn match_files(
    h: Ctx,
    job: String,
    files: Vec<MediaFile>,
    mode: Mode,
    lang: String,
    chosen: Option<Source>,
    prefer: [Source; 2],
) -> R<Vec<MatchResult>> {
    let s = &*h.app;
    let j = s.job(&job);
    let [movie, tv] = prefer.map(|p| chosen.unwrap_or_else(|| s.usable(p)));
    let by = matcher::Services { movie, tv, strict: chosen.is_some(), get: &|x| s.provider(x) };
    Ok(matcher::match_files(&by, &s.db, &files, mode, &lang, &j.token, reporter(&h, &job)).await?)
}
/// By title; an identifier with a prefix or a pasted address also works.
pub async fn search_titles(
    s: &App,
    source: Source,
    kind: Kind,
    query: String,
    year: Option<u16>,
    lang: String,
) -> R<Vec<Candidate>> {
    match Id::parse(&query, false) {
        Some(id) => find_id(s, source, kind, id, &lang).await,
        None => Ok(s.provider(source)?.search(kind, query.trim(), year, &lang).await?),
    }
}
/// By identifier: a number, an IMDb id, or the address of the page.
pub async fn search_id(s: &App, source: Source, kind: Kind, text: String, lang: String) -> R<Vec<Candidate>> {
    let id = Id::parse(&text, true).ok_or_else(|| Error::Other("badId".into()))?;
    find_id(s, source, kind, id, &lang).await
}
async fn find_id(s: &App, source: Source, kind: Kind, id: Id, lang: &str) -> R<Vec<Candidate>> {
    let p = s.provider(id.source().unwrap_or(source))?;
    Ok(id.find(&p, kind, lang).await?)
}
pub async fn poster(s: &App, path: String) -> R<Vec<u8>> {
    Ok(if Tvdb::is_artwork(&path) { s.tvdb()?.poster(&path).await? } else { s.tmdb()?.poster(&path).await? })
}
/// The entry somebody picked for these files.
pub struct Picked {
    pub source: Source,
    pub kind: Kind,
    pub id: u64,
}
pub async fn resolve_match(
    s: &App,
    files: Vec<MediaFile>,
    p: Picked,
    lang: String,
    remember: bool,
) -> R<Vec<MatchResult>> {
    let refs: Vec<&MediaFile> = files.iter().collect();
    let r = matcher::resolve(&s.provider(p.source)?, p.kind, p.id, &refs, &lang, 1.0, true).await?;
    if remember {
        for f in &files {
            s.db.confirm(&matcher::confirm_key(p.kind, &f.parsed), p.source, p.id)?
        }
    }
    Ok(r)
}
#[derive(Clone, Serialize)]
pub struct EpisodeList {
    pub info: MatchInfo,
    pub episodes: Vec<EpisodeInfo>,
}
pub async fn episode_list(s: &App, source: Source, id: u64, lang: String) -> R<EpisodeList> {
    let t = s.provider(source)?;
    let show = t.show(id, &lang).await?;
    let mut episodes = vec![];
    for (n, _) in &show.seasons {
        episodes.extend(t.season(id, *n, &lang).await?)
    }
    Ok(EpisodeList { info: show.info, episodes })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeReport {
    pub ok: usize,
    pub errors: Vec<String>,
}
pub async fn probe_files(h: Ctx, s: &App, job: String, paths: Vec<String>) -> R<ProbeReport> {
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
pub async fn probe_files_by(h: Ctx, job: String, paths: Vec<String>) -> R<ProbeReport> {
    let app = h.app.clone();
    probe_files(h, &app, job, paths).await
}
pub async fn media_info(s: &App, path: String) -> R<MediaInfo> {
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
    pub file: MediaFile,
    pub info: Option<MatchInfo>,
    pub override_name: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewReq {
    pub action: Action,
    pub movie_format: String,
    pub tv_format: String,
    pub movie_dest: Option<String>,
    pub tv_dest: Option<String>,
    pub items: Vec<PreviewItem>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    pub name: Option<String>,
    pub target: Option<String>,
    pub status: Option<ops::Status>,
    pub reason: Option<String>,
}

pub async fn preview(h: Ctx, req: PreviewReq) -> R<Vec<PreviewRow>> {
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
        source: Source::Tmdb,
        id: if tv { 1437 } else { 19 },
        kind,
        tmdb_id: Some(if tv { 1437 } else { 19 }),
        tvdb_id: Some(if tv { 78874 } else { 230 }),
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
            audio_channels: Some(6),
            audio_languages: vec!["hun".into(), "eng".into()],
            ..Default::default()
        },
    )
}
/// Live preview in the format editor: uses the selected file, or a built-in sample.
pub fn format_check(
    s: &App,
    format: String,
    kind: Kind,
    file: Option<MediaFile>,
    info: Option<MatchInfo>,
) -> R<String> {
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
pub fn list_render(format: String, from: u32, to: u32) -> R<Vec<String>> {
    if to < from || to - from >= 100_000 {
        return Err(Error::Other("invalid range".into()).into());
    }
    let t = template::compile(&format)?;
    Ok((from..=to)
        .map(|i| t.render(&template::Vars::from([("i", i.to_string())])))
        .collect::<mediabot_core::Result<_>>()?)
}

pub async fn execute(h: Ctx, job: String, action: Action, items: Vec<Item>, skip_conflicts: bool) -> R<ops::Report> {
    let rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        ops::execute(&s.db, action, &items, skip_conflicts, &j.token, rep)
    })
    .await
}
pub fn history(s: &App) -> R<Vec<ops::BatchRow>> {
    Ok(ops::history(&s.db)?)
}
pub fn history_ops(s: &App, batch: i64) -> R<Vec<ops::OpRow>> {
    Ok(ops::operations(&s.db, batch)?)
}
pub fn interrupted(s: &App) -> Vec<i64> {
    s.interrupted.clone()
}
pub async fn undo(h: Ctx, job: String, batch: i64) -> R<ops::Report> {
    let rep = reporter(&h, &job);
    blocking(&h, move |s| {
        let j = s.job(&job);
        ops::undo(&s.db, batch, &|p| trash::delete(p).map_err(|e| Error::Other(e.to_string())), &j.token, rep)
    })
    .await
}

pub async fn sub_existing(h: Ctx, paths: Vec<String>) -> R<Vec<Vec<subs::LocalSub>>> {
    blocking(&h, move |_| Ok(paths.iter().map(|p| subs::existing(Path::new(p))).collect())).await
}
/// With a file: hash + name (and TMDB id when known). Without: free text search.
pub async fn sub_search(
    h: Ctx,
    s: &App,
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
            query.tmdb_id = i.tmdb_id;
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
    pub path: String,
    pub encoding: &'static str,
    pub remaining: Option<i64>,
}
pub async fn sub_download(h: Ctx, s: &App, video: String, file_id: u64, lang: String) -> R<Saved> {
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

#[derive(Clone, Serialize)]
pub struct HashRow {
    pub name: String,
    pub path: String,
    pub hash: Option<String>,
    pub expected: Option<String>,
    pub error: Option<String>,
}
/// `expected` pairs come from verify_load; without them the checksums are just computed.
pub async fn checksums(h: Ctx, job: String, paths: Vec<PathBuf>, algo: Algo) -> R<Vec<HashRow>> {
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
pub async fn verify_load(h: Ctx, job: String, path: PathBuf) -> R<(Algo, Vec<HashRow>)> {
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
pub fn checksum_text(algo: Algo, rows: Vec<(String, String)>) -> String {
    rows.iter().map(|(n, h)| hash::format_line(algo, n, h) + "\r\n").collect()
}
/// Target chosen in the native save dialog, which asks before replacing.
pub fn save_text(path: PathBuf, text: String) -> R<()> {
    Ok(std::fs::write(path, text).map_err(Error::from)?)
}
pub async fn find_duplicates(
    h: Ctx,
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
pub fn open_link(which: String) -> R<()> {
    let url = match which.as_str() {
        "tmdbKey" => "https://www.themoviedb.org/settings/api",
        "osKey" => "https://www.opensubtitles.com/en/consumers",
        "tvdbKey" => "https://www.thetvdb.com/dashboard/account/apikey",
        "tmdb" => "https://www.themoviedb.org",
        "tvdb" => "https://www.thetvdb.com",
        "source" => "https://github.com/madarlevi/MediaBot",
        _ => return Err(Error::Other("unknown link".into()).into()),
    };
    Ok(crate::shell::open_url(url).map_err(Error::from)?)
}
pub fn reveal(path: String) -> R<()> {
    let p = Path::new(&path);
    if !p.exists() || path.contains('"') {
        return Err(Error::Other(format!("{path}: not found")).into());
    }
    Ok(crate::shell::show_in_folder(p).map_err(Error::from)?)
}
