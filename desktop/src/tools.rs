//! Episodes, subtitles, checksums, filter and list pages.
use crate::{
    back,
    commands::{self, EpisodeList, HashRow},
    logic::*,
    rename::candidate_row,
    ui::*,
    ListRow, TableRow,
};
use mediabot_core::{
    dupes::DupeGroup,
    hash::Algo,
    model::*,
    opensubtitles::{SubQuery, SubResult},
    subs::LocalSub,
};
use slint::{ModelRc, VecModel};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
};

const ALGOS: [Algo; 4] = [Algo::Sfv, Algo::Md5, Algo::Sha1, Algo::Sha256];
const ALGO_NAMES: [&str; 4] = ["sfv", "md5", "sha1", "sha256"];

#[derive(Default)]
pub struct State {
    // episodes
    pub ep_lang: i32,
    pub ep_source: i32,
    shows: Vec<EpisodeList>,
    show: usize,
    season: Option<u32>,
    episodes: Vec<usize>,
    found: Vec<Candidate>,
    found_sel: usize,
    // subtitles
    videos: Vec<MediaFile>,
    existing: HashMap<String, Vec<LocalSub>>,
    vsel: Selection,
    sub_lang: i32,
    subs: Vec<SubResult>,
    sub_sel: Option<usize>,
    sub_video: Option<String>,
    searched: bool,
    // checksums
    algo: usize,
    sums: Vec<HashRow>,
    sum_src: Vec<PathBuf>,
    // filter
    files: Vec<MediaFile>,
    tab: i32,
    groups: Vec<(String, Vec<usize>)>,
    group: Option<String>,
    shown: Vec<usize>,
    videos_only: Vec<usize>,
    dupes: Option<Vec<DupeGroup>>,
    /// group, and the file in it; `None` is the group's heading
    dupe_rows: Vec<(usize, Option<usize>)>,
    pub list: Vec<String>,
}

pub fn episode_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let l = &st.shows[st.show];
    let e = &l.episodes[st.episodes[i]];
    ListRow {
        text: w.episode_line(l, e).into(),
        right: e.airdate.as_deref().unwrap_or_default().into(),
        tip: (&e.overview).into(),
        ..Default::default()
    }
}
pub fn found_row(w: &Rc<Win>, i: usize) -> ListRow {
    let (c, sel) = {
        let st = w.tools.borrow();
        (st.found[i].clone(), st.found_sel == i)
    };
    candidate_row(w, &c, sel)
}
pub fn video_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let f = &st.videos[i];
    let have = st.existing.get(&f.path).map(Vec::as_slice).unwrap_or_default();
    let langs: BTreeSet<String> = have
        .iter()
        .map(|s| s.lang.as_ref().map_or(s.ext.clone(), |l| l.chars().take(2).collect()))
        .collect();
    let mut tip = f.path.clone();
    for s in have {
        let enc = s.encoding.as_deref().unwrap_or(&s.ext);
        tip += &format!(" · {}: {} ({enc})", w.t("existing"), base_name(&s.path));
    }
    ListRow {
        text: (&f.stem).into(),
        badge: langs.into_iter().collect::<Vec<_>>().join(" ").into(),
        badge_green: true,
        sel: st.vsel.set.contains(&i),
        tip: tip.into(),
        ..Default::default()
    }
}
fn grouped(n: u64, sep: char) -> String {
    let s = n.to_string();
    if sep != ',' && s.len() < 5 {
        return s; // Hungarian groups from five digits
    }
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(sep)
        }
        out.push(c)
    }
    out
}
pub fn sub_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let s = &st.subs[i];
    let mut sub = title_year(&s.title, s.year);
    if let Some(n) = s.season {
        sub += &format!(" {n}x{:02}", s.episode.unwrap_or(0));
    }
    let hi = if s.hearing_impaired { format!(" · {}", w.t("hi")) } else { String::new() };
    let mut mark = String::new();
    if s.hash_match {
        mark += &format!(" · {}", w.t("hashMatch"));
    }
    if s.machine_translated {
        mark += &format!(" · {}", w.t("machine"));
    }
    if mark.is_empty() {
        sub += &hi
    } else {
        mark += &hi
    }
    let name = if s.release.is_empty() { &s.file_name } else { &s.release };
    ListRow {
        tag: s.language.to_uppercase().into(),
        text: name.into(),
        sub: sub.into(),
        mark: mark.into(),
        mark_good: s.hash_match,
        right: format!("↓ {}", grouped(s.downloads, if w.hungarian() { '\u{a0}' } else { ',' })).into(),
        sel: st.sub_sel == Some(i),
        tip: name.into(),
        ..Default::default()
    }
}
pub fn sum_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let r = &st.sums[i];
    let wrong = r.hash.as_ref().zip(r.expected.as_ref()).is_some_and(|(h, e)| !h.eq_ignore_ascii_case(e));
    let bad = match (&r.error, &r.expected) {
        (Some(e), _) => e.clone(),
        (_, Some(e)) if wrong => format!("≠ {e}"),
        _ => String::new(),
    };
    ListRow {
        icon: if r.error.is_some() || r.hash.is_none() || wrong { "bad" } else { "ok" }.into(),
        text: (&r.name).into(),
        right: r.hash.as_deref().unwrap_or_default().into(),
        right_bad: bad.into(),
        mono: true,
        tip: (&r.path).into(),
        ..Default::default()
    }
}
pub fn file_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let f = &st.files[st.shown[i]];
    ListRow {
        text: (&f.stem).into(),
        badge: f.ext.to_lowercase().into(),
        tip: (&f.path).into(),
        ..Default::default()
    }
}
pub fn group_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let (k, files) = &st.groups[i];
    let size = fmt_size(files.iter().map(|f| st.files[*f].size).sum());
    ListRow {
        icon: "folder".into(),
        text: k.into(),
        after_dim: true,
        after: format!("  ({} {}, {size})", files.len(), w.t("filesWord")).into(),
        sel: st.group.as_ref() == Some(k),
        ..Default::default()
    }
}
pub fn dupe_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.tools.borrow();
    let (g, p) = st.dupe_rows[i];
    let g = &st.dupes.as_ref().unwrap()[g];
    match p {
        None => ListRow {
            icon: "copy".into(),
            bold: true,
            text: format!("{} · {}", w.tf("copies", &[("n", g.paths.len().to_string())]), fmt_size(g.size)).into(),
            ..Default::default()
        },
        Some(p) => ListRow {
            icon: "file".into(),
            text: base_name(&g.paths[p]).into(),
            right: dir_name(&g.paths[p]).into(),
            tip: (&g.paths[p]).into(),
            ..Default::default()
        },
    }
}
pub fn media_row(w: &Rc<Win>, i: usize) -> TableRow {
    let st = w.tools.borrow();
    let f = &st.files[st.videos_only[i]];
    let m = w.ctx.app.probes.lock().unwrap().get(&f.path).cloned().unwrap_or_default();
    TableRow {
        c: strings([
            f.stem.clone(),
            m.width.zip(m.height).map(|(w, h)| format!("{w}×{h}")).unwrap_or_default(),
            m.video_codec.unwrap_or_default(),
            m.audio_codec.unwrap_or_default(),
            m.audio_languages.join(", "),
            m.subtitle_languages.join(", "),
            m.duration.map(fmt_duration).unwrap_or_default(),
            fmt_size(f.size),
        ]),
        sel: false,
        tip: (&f.path).into(),
    }
}

impl Win {
    pub fn show_tools(self: &Rc<Self>) {
        let s = self.s();
        if s.get_lst_format().is_empty() {
            s.set_lst_format("Lista - {i.pad(2)}".into());
            s.set_lst_from("1".into());
            s.set_lst_to("24".into());
            self.render_list();
        }
        self.show_episodes();
        self.show_subs();
        self.show_sums();
        self.show_filter();
    }

    // ---- episodes
    fn episode_line(&self, l: &EpisodeList, e: &EpisodeInfo) -> String {
        let n = if e.season == 0 {
            format!("{} {}", self.t("special"), e.number)
        } else {
            format!("{}x{:02}", e.season, e.number)
        };
        format!("{} - {n} - {}", l.info.name, e.title)
    }
    fn seasons(&self) -> Vec<u32> {
        let st = self.tools.borrow();
        let all: BTreeSet<u32> = st.shows.get(st.show).into_iter().flat_map(|l| &l.episodes).map(|e| e.season).collect();
        all.into_iter().collect()
    }
    fn show_episodes(self: &Rc<Self>) {
        let seasons = self.seasons();
        let name = |s: &u32| if *s == 0 { self.t("special") } else { format!("{} {s}", self.t("season")) };
        let options = std::iter::once(self.t("allSeasons")).chain(seasons.iter().map(name));
        let s = self.s();
        s.set_ep_seasons(strings(options));
        let n = {
            let mut guard = self.tools.borrow_mut();
            let st = &mut *guard;
            let at = st.season.and_then(|x| seasons.iter().position(|y| *y == x));
            s.set_ep_season(at.map_or(0, |i| i as i32 + 1));
            s.set_ep_lang(st.ep_lang);
            s.set_ep_source(st.ep_source);
            s.set_ep_tab(st.show as i32);
            s.set_ep_tabs(strings(st.shows.iter().map(|l| l.info.name.clone())));
            let on = |e: &EpisodeInfo| st.season.is_none_or(|x| x == e.season);
            let all = st.shows.get(st.show).map(|l| l.episodes.as_slice()).unwrap_or_default();
            st.episodes = (0..all.len()).filter(|i| on(&all[*i])).collect();
            st.episodes.len()
        };
        self.m.episodes.refresh(n);
    }
    fn find_show(self: &Rc<Self>) {
        let q = self.s().get_ep_q().to_string();
        if q.trim().is_empty() || self.busy() {
            return;
        }
        let (me, lang) = (self.clone(), LANGS[self.tools.borrow().ep_lang as usize].0.to_string());
        let source = SOURCES[self.tools.borrow().ep_source as usize];
        Win::go(async move {
            let work = |_| back!(me, |c| commands::search_titles(&c.app, source, Kind::Episode, q, None, lang));
            let Some(r) = me.job("search", work).await else { return };
            match r.len() {
                0 => me.toast(me.t("noResults"), false),
                1 => me.add_show(&r[0]),
                n => {
                    {
                        let mut st = me.tools.borrow_mut();
                        (st.found, st.found_sel) = (r, 0);
                    }
                    me.m.found.refresh(n);
                    me.open("found")
                }
            }
        })
    }
    fn add_show(self: &Rc<Self>, c: &Candidate) {
        let (id, source) = (c.id, c.source);
        let (me, lang) = (self.clone(), LANGS[self.tools.borrow().ep_lang as usize].0.to_string());
        Win::go(async move {
            let work = |_| back!(me, |c| commands::episode_list(&c.app, source, id, lang));
            let Some(l) = me.job("working", work).await else { return };
            {
                let mut st = me.tools.borrow_mut();
                st.shows.push(l);
                (st.show, st.season) = (st.shows.len() - 1, None);
            }
            me.show_episodes()
        })
    }
    fn episode_text(&self) -> (String, String) {
        let st = self.tools.borrow();
        let Some(l) = st.shows.get(st.show) else { return Default::default() };
        let lines: Vec<_> = st.episodes.iter().map(|i| self.episode_line(l, &l.episodes[*i])).collect();
        let name = l.info.name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "");
        (format!("{name}.txt"), lines.join("\r\n"))
    }
    fn found_pick(self: &Rc<Self>) {
        let c = {
            let st = self.tools.borrow();
            st.found.get(st.found_sel).cloned()
        };
        self.open("");
        if let Some(c) = c {
            self.add_show(&c)
        }
    }

    // ---- subtitles
    fn show_subs(self: &Rc<Self>) {
        let (v, r) = (self.tools.borrow().videos.len(), self.tools.borrow().subs.len());
        self.m.videos.refresh(v);
        self.m.subs.refresh(r);
        let (s, st) = (self.s(), self.tools.borrow());
        let target = st.sub_target();
        s.set_sub_target(target.as_deref().map(base_name).unwrap_or_default().into());
        s.set_sub_sel(st.vsel.first().is_some());
        s.set_sub_can_load(target.is_some() && st.sub_sel.is_some());
        s.set_sub_empty(if st.searched { self.t("noResults").into() } else { "".into() });
        s.set_sub_lang(st.sub_lang);
    }
    fn sub_langs(&self) -> Vec<String> {
        match self.tools.borrow().sub_lang {
            1 => vec!["hu".into()],
            2 => vec!["en".into()],
            _ => self.settings().sub_langs,
        }
    }
    fn find_existing(self: &Rc<Self>, paths: Vec<String>) {
        let me = self.clone();
        Win::go(async move {
            let p = paths.clone();
            match me.call(back!(me, |c| commands::sub_existing(c, p))).await {
                Ok(r) => {
                    me.tools.borrow_mut().existing.extend(paths.into_iter().zip(r));
                    me.show_subs()
                }
                Err(e) => me.fail(e),
            }
        })
    }
    pub fn load_videos(self: &Rc<Self>, paths: Vec<PathBuf>) {
        let (me, deep) = (self.clone(), self.settings().recursive);
        Win::go(async move {
            let r = me.job("scanning", |id| back!(me, |c| commands::scan_files(c, id, paths, deep))).await;
            let Some(r) = r else { return };
            let new: Vec<String> = {
                let mut st = me.tools.borrow_mut();
                let first = st.videos.is_empty();
                let mut seen: HashSet<String> = st.videos.iter().map(|f| f.path.clone()).collect();
                let v: Vec<_> =
                    r.files.into_iter().filter(|f| !f.is_subtitle && seen.insert(f.path.clone())).collect();
                let paths = v.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
                st.videos.extend(v);
                if first && !st.videos.is_empty() {
                    st.vsel.click(0, false, false)
                }
                paths
            };
            me.show_subs();
            me.find_existing(new);
            if let Some(e) = r.errors.into_iter().next() {
                me.toast(e, true)
            }
        })
    }
    fn found_subs(self: &Rc<Self>, video: Option<String>, r: Vec<SubResult>) {
        {
            let mut st = self.tools.borrow_mut();
            st.sub_sel = (!r.is_empty()).then_some(0);
            (st.sub_video, st.subs, st.searched) = (video, r, true);
        }
        self.show_subs()
    }
    fn find_subs(self: &Rc<Self>) {
        let f = {
            let st = self.tools.borrow();
            st.vsel.first().and_then(|i| st.videos.get(i)).cloned()
        };
        let (Some(f), false) = (f, self.busy()) else { return };
        let (me, q) = (self.clone(), SubQuery { languages: self.sub_langs(), ..Default::default() });
        Win::go(async move {
            let path = f.path.clone();
            let work = |_| back!(me, |c| async { commands::sub_search(c.clone(), &c.app, Some(f), None, q).await });
            if let Some(r) = me.job("search", work).await {
                me.found_subs(Some(path), r)
            }
        })
    }
    fn find_subs_free(self: &Rc<Self>) {
        let text = self.s().get_sub_q().to_string();
        if text.trim().is_empty() || self.busy() {
            return;
        }
        let mut q = SubQuery { languages: self.sub_langs(), ..Default::default() };
        match split_episode(&text) {
            Some((t, s, e)) => {
                (q.query, q.is_episode, q.season, q.episode) = (Some(t.into()), true, Some(s), Some(e))
            }
            None => q.query = Some(text),
        }
        let me = self.clone();
        Win::go(async move {
            let work = |_| back!(me, |c| async { commands::sub_search(c.clone(), &c.app, None, None, q).await });
            if let Some(r) = me.job("search", work).await {
                let first = {
                    let st = me.tools.borrow();
                    st.vsel.first().and_then(|i| st.videos.get(i)).map(|f| f.path.clone())
                };
                me.found_subs(first, r)
            }
        })
    }
    fn download_sub(self: &Rc<Self>) {
        let (video, sub) = {
            let st = self.tools.borrow();
            (st.sub_target(), st.sub_sel.and_then(|i| st.subs.get(i)).cloned())
        };
        let (Some(video), Some(sub), false) = (video, sub, self.busy()) else { return };
        let me = self.clone();
        Win::go(async move {
            let v = video.clone();
            let work = |_| {
                back!(me, |c| async {
                    commands::sub_download(c.clone(), &c.app, v, sub.file_id, sub.language).await
                })
            };
            let Some(r) = me.job("download", work).await else { return };
            let mut text = format!("{} ({})", me.tf("subSaved", &[("f", base_name(&r.path).into())]), r.encoding);
            if let Some(n) = r.remaining {
                text += &format!(" · {}", me.tf("dlLeft", &[("n", n.to_string())]))
            }
            me.toast(text, false);
            me.find_existing(vec![video]);
        })
    }
    /// First preferred language only; files that already have it are left alone.
    fn batch_subs(self: &Rc<Self>) {
        let want = self.sub_langs().remove(0);
        let todo: Vec<MediaFile> = {
            let st = self.tools.borrow();
            let some = st.vsel.set.len() > 1;
            let has = |f: &MediaFile| {
                let have = st.existing.get(&f.path).map(Vec::as_slice).unwrap_or_default();
                have.iter().any(|s| s.lang.as_ref().is_some_and(|l| l.starts_with(&want)))
            };
            let v = st.videos.iter().enumerate();
            v.filter(|(i, f)| (!some || st.vsel.set.contains(i)) && !has(f)).map(|(_, f)| f.clone()).collect()
        };
        if todo.is_empty() {
            return self.toast(self.t("e_nothingToDo"), false);
        }
        let me = self.clone();
        Win::go(async move {
            let q = me.tf("quotaConfirm", &[("n", todo.len().to_string())]);
            if !me.ask(me.t("subtitles"), q, me.t("start")).await {
                return;
            }
            let (mut ok, mut none, mut bad, mut stop) = (0, 0, 0, None);
            let id = me.job_start("download");
            let total = todo.len() as u64;
            for (i, f) in todo.iter().enumerate() {
                if me.job_cancelled(&id) {
                    break;
                }
                me.progress(&id, Progress { done: i as u64, total, label: f.stem.clone() });
                let (file, q) = (f.clone(), SubQuery { languages: vec![want.clone()], ..Default::default() });
                let one = back!(me, |c| async {
                    let path = file.path.clone();
                    let r = commands::sub_search(c.clone(), &c.app, Some(file), None, q).await?;
                    let Some(s) = r.into_iter().find(|s| s.hash_match || s.score >= 0.5) else { return Ok(false) };
                    commands::sub_download(c.clone(), &c.app, path, s.file_id, s.language).await.map(|_| true)
                });
                match me.call(one).await {
                    Ok(true) => ok += 1,
                    Ok(false) => none += 1,
                    Err(e) => {
                        bad += 1;
                        if ["auth", "notConfigured", "api"].contains(&e.code) {
                            stop = Some(e);
                            break;
                        }
                    }
                }
            }
            me.job_end(&id);
            let v = [("a", ok.to_string()), ("b", none.to_string()), ("c", bad.to_string())];
            me.toast(me.tf("batchSubs", &v), bad > 0);
            if let Some(e) = stop {
                me.fail(e)
            }
            me.find_existing(todo.into_iter().map(|f| f.path).collect());
        })
    }

    // ---- checksums
    fn show_sums(self: &Rc<Self>) {
        let n = self.tools.borrow().sums.len();
        self.m.sums.refresh(n);
        let st = self.tools.borrow();
        self.s().set_sum_algo(st.algo as i32);
        self.s().set_sum_can_save(st.sums.iter().any(|r| r.hash.is_some()));
    }
    pub fn load_sums(self: &Rc<Self>, paths: Vec<PathBuf>) {
        let ext = |p: &PathBuf| p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        match &paths[..] {
            [p] if ["sfv", "md5", "sha1", "sha256", "sha2"].contains(&ext(p).as_str()) => self.verify(p.clone()),
            _ => self.compute(paths, self.tools.borrow().algo),
        }
    }
    fn compute(self: &Rc<Self>, paths: Vec<PathBuf>, algo: usize) {
        let me = self.clone();
        Win::go(async move {
            let p = paths.clone();
            let r = me.job("checksums", |id| back!(me, |c| commands::checksums(c, id, p, ALGOS[algo]))).await;
            if let Some(r) = r {
                let mut st = me.tools.borrow_mut();
                (st.sums, st.sum_src) = (r, paths);
            }
            me.show_sums()
        })
    }
    fn verify(self: &Rc<Self>, path: PathBuf) {
        let me = self.clone();
        Win::go(async move {
            let r = me.job("verify", |id| back!(me, |c| commands::verify_load(c, id, path))).await;
            if let Some((algo, rows)) = r {
                let mut st = me.tools.borrow_mut();
                st.algo = ALGOS.iter().position(|a| *a == algo).unwrap();
                (st.sums, st.sum_src) = (rows, vec![]);
            }
            me.show_sums()
        })
    }

    // ---- filter
    fn show_filter(self: &Rc<Self>) {
        let lens = {
            let mut guard = self.tools.borrow_mut();
            let st = &mut *guard;
            st.groups.clear();
            let mut at: HashMap<String, usize> = HashMap::new();
            for (i, f) in st.files.iter().enumerate() {
                let mut keys = vec![self.t(if f.is_subtitle { "subtitle" } else { "video" })];
                if !f.is_subtitle {
                    keys.push(self.t(if f.parsed.kind == Kind::Movie { "movie" } else { "episode" }));
                }
                keys.extend(f.parsed.resolution.clone());
                keys.push(format!("*.{}", f.ext.to_lowercase()));
                for k in keys {
                    let g = *at.entry(k.clone()).or_insert_with(|| {
                        st.groups.push((k, vec![]));
                        st.groups.len() - 1
                    });
                    st.groups[g].1.push(i)
                }
            }
            let chosen = st.groups.iter().find(|g| Some(&g.0) == st.group.as_ref());
            st.shown = chosen.map_or_else(|| (0..st.files.len()).collect(), |g| g.1.clone());
            st.videos_only = (0..st.files.len()).filter(|i| !st.files[*i].is_subtitle).collect();
            st.dupe_rows = st
                .dupes
                .iter()
                .flatten()
                .enumerate()
                .flat_map(|(g, d)| std::iter::once((g, None)).chain((0..d.paths.len()).map(move |p| (g, Some(p)))))
                .collect();
            [st.shown.len(), st.groups.len(), st.dupe_rows.len(), st.videos_only.len()]
        };
        self.m.files.refresh(lens[0]);
        self.m.groups.refresh(lens[1]);
        self.m.dupes.refresh(lens[2]);
        self.m.media.refresh(lens[3]);
        let (s, st) = (self.s(), self.tools.borrow());
        s.set_fil_count(st.files.len() as i32);
        s.set_fil_tab(st.tab);
        let (mut note, mut summary) = (String::new(), String::new());
        if let Some(d) = &st.dupes {
            if d.is_empty() {
                note = self.t("noDupes")
            } else {
                let waste = d.iter().map(|g| g.size * (g.paths.len() as u64 - 1)).sum();
                summary = self.tf("dupeSummary", &[("n", d.len().to_string()), ("s", fmt_size(waste))]);
            }
        }
        s.set_fil_note(note.into());
        s.set_fil_summary(summary.into());
        let cols = [
            ("file", 0),
            ("resolution", 74),
            ("videoCodec", 72),
            ("audioCodec", 66),
            ("audioLangs", 104),
            ("subLangs", 94),
            ("duration", 48),
            ("size", 58),
        ];
        s.set_fil_cols(ModelRc::new(VecModel::from_iter(cols.map(|(t, w)| crate::Col {
            w: w as f32,
            title: self.t(t).into(),
            right: false,
        }))));
    }
    pub fn load_filter(self: &Rc<Self>, paths: Vec<PathBuf>) {
        let (me, deep) = (self.clone(), self.settings().recursive);
        Win::go(async move {
            let r = me.job("scanning", |id| back!(me, |c| commands::scan_files(c, id, paths, deep))).await;
            let Some(r) = r else { return };
            {
                let mut st = me.tools.borrow_mut();
                let mut seen: HashSet<String> = st.files.iter().map(|f| f.path.clone()).collect();
                st.files.extend(r.files.into_iter().filter(|f| seen.insert(f.path.clone())));
                st.dupes = None;
            }
            me.show_filter()
        })
    }
    fn find_dupes(self: &Rc<Self>) {
        let files: Vec<_> = self.tools.borrow().files.iter().map(|f| (f.path.clone(), f.size)).collect();
        let me = self.clone();
        Win::go(async move {
            let r = me.job("findDupes", |id| back!(me, |c| commands::find_duplicates(c, id, files))).await;
            let Some((groups, errors)) = r else { return };
            me.tools.borrow_mut().dupes = Some(groups);
            me.show_filter();
            if let Some(e) = errors.into_iter().next() {
                me.toast(e, true)
            }
        })
    }
    fn read_media(self: &Rc<Self>) {
        let paths: Vec<_> = {
            let st = self.tools.borrow();
            st.videos_only.iter().map(|i| st.files[*i].path.clone()).collect()
        };
        let me = self.clone();
        Win::go(async move {
            let r = me.job("probing", |id| back!(me, |c| commands::probe_files_by(c, id, paths))).await;
            me.show_filter();
            if let Some(r) = r.filter(|r| !r.errors.is_empty()) {
                me.toast(r.errors[..r.errors.len().min(2)].join("\n"), true)
            }
        })
    }

    // ---- list
    pub fn render_list(self: &Rc<Self>) {
        let s = self.s();
        let n = |t: slint::SharedString| t.trim().parse().unwrap_or(0);
        match commands::list_render(s.get_lst_format().into(), n(s.get_lst_from()), n(s.get_lst_to())) {
            Ok(v) => {
                let len = v.len();
                self.tools.borrow_mut().list = v;
                self.m.list.refresh(len);
                s.set_lst_err("".into())
            }
            Err(e) => s.set_lst_err(e.message.into()),
        }
    }

    // ---- events
    pub fn act_tools(self: &Rc<Self>, name: &str, arg: i32) -> bool {
        let save = |name: String, text: String| {
            let me = self.clone();
            Win::go(async move { me.save_as(name, text).await })
        };
        let i = arg as usize;
        match name {
            "ep-find" => self.find_show(),
            "ep-tab" => {
                {
                    let mut st = self.tools.borrow_mut();
                    (st.show, st.season) = (i, None);
                }
                self.show_episodes()
            }
            "ep-close" => {
                self.m.episodes.refresh(0);
                {
                    let mut st = self.tools.borrow_mut();
                    st.shows.remove(i);
                    if i <= st.show {
                        st.show = st.show.saturating_sub(1)
                    }
                    st.season = None;
                }
                self.show_episodes()
            }
            "ep-copy" => self.copy(self.episode_text().1),
            "ep-save" => {
                let (n, t) = self.episode_text();
                save(n, t)
            }
            "d-found" => self.found_pick(),
            "sub-free" => self.find_subs_free(),
            "sub-find" => self.find_subs(),
            "sub-batch" => self.batch_subs(),
            "sub-download" => self.download_sub(),
            "sub-clear" => {
                {
                    let mut st = self.tools.borrow_mut();
                    st.videos.clear();
                    st.vsel.clear();
                }
                self.show_subs()
            }
            "sum-verify" => {
                let me = self.clone();
                Win::go(async move {
                    if let Some(p) = me.choose_checksum_file().await {
                        me.verify(p)
                    }
                })
            }
            "sum-save" => {
                let (algo, rows) = {
                    let st = self.tools.borrow();
                    let one = |r: &HashRow| Some((r.name.clone(), r.hash.clone()?));
                    (st.algo, st.sums.iter().filter_map(one).collect())
                };
                save(format!("checksums.{}", ALGO_NAMES[algo]), commands::checksum_text(ALGOS[algo], rows))
            }
            "sum-clear" => {
                {
                    let mut st = self.tools.borrow_mut();
                    st.sums.clear();
                    st.sum_src.clear();
                }
                self.show_sums()
            }
            "sum-algo" => {
                let src = {
                    let mut st = self.tools.borrow_mut();
                    st.algo = i;
                    if st.sum_src.is_empty() {
                        st.sums.clear()
                    }
                    st.sum_src.clone()
                };
                self.show_sums();
                if !src.is_empty() {
                    self.compute(src, i)
                }
            }
            "fil-tab" => {
                self.tools.borrow_mut().tab = arg;
                self.s().set_fil_tab(arg)
            }
            "fil-clear" => {
                {
                    let mut st = self.tools.borrow_mut();
                    st.files.clear();
                    st.dupes = None;
                    st.group = None;
                }
                self.show_filter()
            }
            "fil-find" => self.find_dupes(),
            "fil-read" => self.read_media(),
            "lst-copy" => self.copy(self.tools.borrow().list.join("\r\n")),
            "lst-save" => save("lista.txt".into(), self.tools.borrow().list.join("\r\n")),
            _ => return false,
        }
        true
    }
    pub fn row_tools(self: &Rc<Self>, list: &str, event: &str, i: usize, ctrl: bool, shift: bool) {
        match list {
            "found" => {
                self.tools.borrow_mut().found_sel = i;
                self.m.found.refresh(self.tools.borrow().found.len());
                if event == "open" {
                    self.found_pick()
                }
            }
            "video" => {
                if event == "open" {
                    return self.find_subs();
                }
                self.tools.borrow_mut().vsel.click(i, ctrl, shift);
                self.show_subs()
            }
            "sub" => {
                self.tools.borrow_mut().sub_sel = Some(i);
                self.show_subs();
                if event == "open" {
                    self.download_sub()
                }
            }
            "group" => {
                if event == "open" {
                    return; // the two presses of a double click already switched it on and off
                }
                {
                    let mut st = self.tools.borrow_mut();
                    let k = st.groups[i].0.clone();
                    st.group = if st.group.as_ref() == Some(&k) { None } else { Some(k) };
                }
                self.show_filter()
            }
            "fil" if event == "open" => {
                let p = {
                    let st = self.tools.borrow();
                    st.files[st.shown[i]].path.clone()
                };
                self.reveal(p)
            }
            "dupe" if event == "open" => {
                let p = {
                    let st = self.tools.borrow();
                    let (g, p) = st.dupe_rows[i];
                    p.map(|p| st.dupes.as_ref().unwrap()[g].paths[p].clone())
                };
                if let Some(p) = p {
                    self.reveal(p)
                }
            }
            _ => {}
        }
    }
    pub fn key_tools(self: &Rc<Self>, list: &str, key: &str) -> bool {
        let move_to = |cur: Option<usize>, n: usize| match cur {
            None if n > 0 && (key == "down" || key == "up") => Some(0),
            c => step(c.unwrap_or(0), n, key),
        };
        match list {
            "found" if key == "enter" => self.found_pick(),
            "found" => {
                let (cur, n) = (self.tools.borrow().found_sel, self.tools.borrow().found.len());
                let Some(i) = move_to(Some(cur), n) else { return false };
                self.row_tools(list, "press", i, false, false)
            }
            "sub" if key == "enter" => self.download_sub(),
            "sub" => {
                let (cur, n) = (self.tools.borrow().sub_sel, self.tools.borrow().subs.len());
                let Some(i) = move_to(cur, n) else { return false };
                self.row_tools(list, "press", i, false, false)
            }
            "video" if key == "enter" => self.find_subs(),
            "video" if key == "delete" => {
                {
                    let mut st = self.tools.borrow_mut();
                    let sel = std::mem::take(&mut st.vsel).set;
                    let mut i = 0;
                    st.videos.retain(|_| {
                        i += 1;
                        !sel.contains(&(i - 1))
                    });
                }
                self.show_subs()
            }
            "video" => {
                let (cur, n) = (self.tools.borrow().vsel.first(), self.tools.borrow().videos.len());
                let Some(i) = move_to(cur, n) else { return false };
                self.row_tools(list, "press", i, false, false)
            }
            _ => return false,
        }
        true
    }
    pub fn pick_tools(self: &Rc<Self>, name: &str, i: i32) {
        match name {
            "ep-source" => {
                self.tools.borrow_mut().ep_source = i;
                self.s().set_ep_source(i)
            }
            "ep-lang" => {
                self.tools.borrow_mut().ep_lang = i;
                self.s().set_ep_lang(i)
            }
            "ep-season" => {
                let season = (i > 0).then(|| self.seasons()[i as usize - 1]);
                self.tools.borrow_mut().season = season;
                self.show_episodes()
            }
            _ => {
                self.tools.borrow_mut().sub_lang = i;
                self.s().set_sub_lang(i)
            }
        }
    }
}
impl State {
    /// The video the results belong to, or the selected one after a free search.
    fn sub_target(&self) -> Option<String> {
        let first = || self.vsel.first().and_then(|i| self.videos.get(i)).map(|f| f.path.clone());
        self.sub_video.clone().or_else(first)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn grouping() {
        assert_eq!(super::grouped(7, ','), "7");
        assert_eq!(super::grouped(1200, ','), "1,200");
        assert_eq!(super::grouped(1200, ' '), "1200");
        assert_eq!(super::grouped(12000, ' '), "12 000");
        assert_eq!(super::grouped(123456, ','), "123,456");
    }
}
