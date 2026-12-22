//! Rename page and its dialogs: matching, format editor, confirmation, history, presets.
use crate::{
    back,
    commands::{self, PreviewItem, PreviewReq},
    logic::*,
    ui::*,
    ListRow, TableRow,
};
use mediabot_core::{
    media::MediaInfo,
    model::*,
    ops::{Action, BatchRow, Item, OpRow, Status},
};
use slint::{ModelRc, Timer, VecModel};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

pub struct Matching {
    manual: bool,
    files: Vec<MediaFile>,
    source: Source,
    kind: Kind,
    list: Vec<Candidate>,
    sel: usize,
    remember: bool,
    searched: bool,
    /// The title or ID that the list answers.
    asked: String,
    busy: bool,
    seq: u64,
}
impl Default for Matching {
    fn default() -> Self {
        Matching {
            manual: false,
            files: vec![],
            source: Source::Tmdb,
            kind: Kind::Movie,
            list: vec![],
            sel: 0,
            remember: true,
            searched: false,
            asked: String::new(),
            busy: false,
            seq: 0,
        }
    }
}
#[derive(Default)]
pub struct Format {
    kind: i32,
    texts: [String; 2],
    single: bool,
    /// Position among the saved formats of this kind.
    saved: Option<usize>,
    sample: Option<(MediaFile, Option<MatchInfo>)>,
}
#[derive(Default)]
pub struct History {
    all: Vec<BatchRow>,
    shown: Vec<usize>,
    sel: Option<i64>,
    pub ops: Vec<OpRow>,
}
#[derive(Default)]
pub struct State {
    pub rows: Vec<Row>,
    pub sel: Selection,
    preview_run: u64,
    previewing: bool,
    insp: bool,
    insp_tab: i32,
    media: Option<(String, Result<MediaInfo, String>)>,
    queue: VecDeque<Group>,
    mat: Matching,
    fmt: Format,
    exec: Summary,
    pub report: Vec<OpRow>,
    pub hist: History,
    presets: Vec<Preset>,
    preset: usize,
    name_row: usize,
}

const EXAMPLES: [&[&str]; 2] = [
    &[
        "{n} ({y})",
        "{n} ({y})/{n} ({y})",
        "{n.space('.')}.{y}<.{source}><.{vf}>",
        "{n.ascii().space('.')}.{y}",
        "{genre}/{n} ({y})< [{certification}, {rating}]>",
        "{n.first()}/{n.sort()} ({y})",
        "Movies/{n} ({y}) {{tmdb-{tmdbid}}}/{n} ({y})",
    ],
    &[
        "{n} - {s00e00}< - {t}>",
        "{n} - {sxe}< - {t}>< [{vf}]>",
        "{n}/Season {s.pad(2)}/{n} - {s00e00}< - {t}>",
        "{n}/{s}. évad/{n} - {s00e00}< - {t}>",
        "{n.ascii().space('.')}.{s00e00}.{y}",
        "{n} [{airdate}] {t}",
    ],
];
const VARS: &[(&str, &str, &str)] = &[
    ("n", "cím", "title"),
    ("original", "eredeti cím", "original title"),
    ("y", "év", "year"),
    ("t", "epizódcím", "episode title"),
    ("s00e00", "S01E02", "S01E02"),
    ("sxe", "1x02", "1x02"),
    ("s", "évad", "season"),
    ("e", "epizód", "episode"),
    ("airdate", "adás napja", "air date"),
    ("genre", "műfaj", "genre"),
    ("director", "rendező", "director"),
    ("rating", "értékelés", "rating"),
    ("certification", "korhatár", "certification"),
    ("runtime", "játékidő", "runtime"),
    ("vf", "1080p", "1080p"),
    ("vc", "x264", "x264"),
    ("ac", "AC3", "AC3"),
    ("source", "BluRay", "BluRay"),
    ("group", "kiadócsoport", "release group"),
    ("channels", "5.1", "5.1"),
    ("audio", "HUN.ENG", "HUN.ENG"),
    ("resolution", "1920x1080", "1920x1080"),
    ("fn", "eredeti fájlnév", "original file name"),
    ("folder", "forrásmappa", "source folder"),
    ("tmdbid", "TMDB ID", "TMDB ID"),
    ("tvdbid", "TheTVDB ID", "TheTVDB ID"),
    ("imdbid", "IMDb ID", "IMDb ID"),
    ("lang", "felirat nyelve", "subtitle language"),
];
const MODES: [&str; 3] = ["auto", "movie", "episode"];
fn kind_index(k: Kind) -> i32 {
    (k == Kind::Episode) as i32
}

// ---- rows, built when shown
pub fn left_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.ren.borrow();
    let r = &st.rows[i];
    ListRow {
        text: (&r.file.stem).into(),
        badge: r.file.ext.to_lowercase().into(),
        badge_off: r.info.is_none(),
        checkable: true,
        checked: r.checked,
        sel: st.sel.set.contains(&i),
        tip: (&r.file.path).into(),
        ..Default::default()
    }
}
pub fn right_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.ren.borrow();
    let r = &st.rows[i];
    let mut o = ListRow { sel: st.sel.set.contains(&i), checked: true, ..Default::default() };
    let p = r.preview.as_ref();
    o.icon = match p.and_then(|p| p.status) {
        Some(Status::Unchanged) => "ok",
        Some(Status::Conflict | Status::Invalid) => "bad",
        None if r.info.is_none() && r.result.is_some() && p.is_none() => "warn",
        _ => "",
    }
    .into();
    if r.info.is_none() && r.override_name.is_none() {
        o.note = match &r.result {
            Some(MatchResult::Ambiguous { .. }) => w.t("ambiguous"),
            Some(MatchResult::NotFound { .. }) => w.t("notFound"),
            Some(MatchResult::Failed { error, .. }) => error.clone(),
            _ => String::new(),
        }
        .into();
        o.tip = o.note.clone();
        return o;
    }
    let rename = w.sh.borrow().settings.action == Action::Rename;
    o.text = match (p.and_then(|p| p.name.as_deref()), &r.info) {
        (Some(n), _) if rename => base_name(n).into(),
        (Some(n), _) => n.into(),
        (None, Some(info)) => ep_label(info).into(),
        _ => "".into(),
    };
    if let Some(p) = p {
        let why = p.reason.as_deref().map(|r| w.reason(r)).unwrap_or_default();
        let target = p.target.as_deref().unwrap_or_default();
        o.tip = if why.is_empty() { target.into() } else { format!("{why} — {target}").into() };
        o.warning = why.into();
    }
    // an unchecked file is dimmed on both sides
    o.badge_off = !r.checked;
    o.pct = match (&r.override_name, r.confirmed) {
        (Some(_), _) => "✎".into(),
        (_, true) => "✓".into(),
        _ => format!("{:.0}%", r.confidence * 100.0).into(),
    };
    o.badge = r.file.ext.to_lowercase().into();
    o
}
pub fn candidate_row(w: &Rc<Win>, c: &Candidate, sel: bool) -> ListRow {
    let mut after = c.year.map(|y| format!(" ({y})")).unwrap_or_default();
    if !c.country.is_empty() {
        after += &format!(" · {}", c.country.join(", "))
    }
    ListRow {
        text: (&c.name).into(),
        bold: true,
        after: after.into(),
        sub: if c.original_name != c.name { (&c.original_name).into() } else { "".into() },
        sub2: (&c.overview).into(),
        tip: (&c.overview).into(),
        poster: true,
        img: w.poster(c.poster.as_deref()),
        sel,
        ..Default::default()
    }
}
pub fn match_row(w: &Rc<Win>, i: usize) -> ListRow {
    let (c, sel) = {
        let st = w.ren.borrow();
        (st.mat.list[i].clone(), st.mat.sel == i)
    };
    candidate_row(w, &c, sel)
}
pub fn bad_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.ren.borrow();
    let r = &st.rows[st.exec.bad[i]];
    let p = r.preview.as_ref();
    let to = p.and_then(|p| p.target.as_deref()).unwrap_or("?");
    ListRow {
        icon: "warn".into(),
        text: format!("{} → {}", base_name(&r.file.path), base_name(to)).into(),
        sub: p.and_then(|p| p.reason.as_deref()).map(|r| w.reason(r)).unwrap_or_default().into(),
        tip: to.into(),
        ..Default::default()
    }
}
pub fn ready_row(w: &Rc<Win>, i: usize) -> ListRow {
    let st = w.ren.borrow();
    let r = &st.rows[st.exec.ready[i]];
    let to = r.preview.as_ref().and_then(|p| p.target.as_deref()).unwrap_or_default();
    let rename = w.sh.borrow().settings.action == Action::Rename;
    ListRow {
        pair: true,
        text: base_name(&r.file.path).into(),
        sub2: format!("→ {}", if rename { base_name(to) } else { to }).into(),
        tip: to.into(),
        ..Default::default()
    }
}
pub fn op_row(w: &Rc<Win>, o: &OpRow) -> ListRow {
    ListRow {
        icon: match o.status.as_str() {
            "done" => "ok",
            "failed" => "bad",
            "undone" => "history",
            _ => "warn",
        }
        .into(),
        text: format!("{} → {}", base_name(&o.source), base_name(&o.target)).into(),
        sub: o.error.as_deref().unwrap_or(dir_name(&o.target)).into(),
        sub_warn: o.error.is_some(),
        right: w.t(&format!("s_{}", o.status)).into(),
        tip: format!("{} → {}", o.source, o.target).into(),
        ..Default::default()
    }
}
pub fn batch_row(w: &Rc<Win>, i: usize) -> TableRow {
    let st = w.ren.borrow();
    let b = &st.hist.all[st.hist.shown[i]];
    let when = chrono::DateTime::parse_from_rfc3339(&b.created).map_or(b.created.clone(), |d| {
        let f = if w.hungarian() { "%Y. %m. %d. %H:%M:%S" } else { "%Y-%m-%d %H:%M:%S" };
        d.with_timezone(&chrono::Local).format(f).to_string()
    });
    TableRow {
        c: strings([
            b.id.to_string(),
            b.folder.clone(),
            w.t(&format!("act_{}", b.action)),
            format!("{}/{}", b.done, b.total),
            w.t(&format!("s_{}", b.status)),
            when,
        ]),
        sel: st.hist.sel == Some(b.id),
        tip: (&b.folder).into(),
    }
}

impl Win {
    pub fn reason(&self, r: &str) -> String {
        let k = format!("r_{r}");
        if self.has_text(&k) {
            self.t(&k)
        } else {
            r.into()
        }
    }
    pub fn show_rename(self: &Rc<Self>) {
        let (n, matched, any_sel, can_go, insp, tab) = {
            let st = self.ren.borrow();
            let go = st.rows.iter().any(|r| {
                r.checked && r.preview.as_ref().is_some_and(|p| p.status.is_some_and(|s| s != Status::Unchanged))
            });
            let matched = st.rows.iter().filter(|r| r.info.is_some()).count();
            (st.rows.len(), matched, st.sel.first().is_some(), go && !st.previewing, st.insp, st.insp_tab)
        };
        self.m.left.refresh(n);
        self.m.right.refresh(n);
        let s = self.s();
        let count = |on: bool, text: String| if on { text.into() } else { "".into() };
        s.set_ren_count(count(n > 0, self.tf("filesLoaded", &[("n", n.to_string())])));
        s.set_ren_matched(count(
            matched > 0,
            self.tf("matchedOf", &[("a", matched.to_string()), ("n", n.to_string())]),
        ));
        s.set_ren_any(n > 0);
        s.set_ren_sel(any_sel);
        s.set_ren_can_go(can_go);
        s.set_insp(insp);
        s.set_insp_tab(tab);
        self.show_inspector();
    }
    fn current(&self) -> Option<Row> {
        let st = self.ren.borrow();
        st.sel.first().and_then(|i| st.rows.get(i)).cloned()
    }
    pub fn show_inspector(self: &Rc<Self>) {
        let (on, tab) = {
            let st = self.ren.borrow();
            (st.insp, st.insp_tab)
        };
        if !on {
            return;
        }
        let s = self.s();
        let Some(r) = self.current() else { return s.set_insp_state(0) };
        s.set_insp_state(if r.info.is_some() { 2 } else { 1 });
        s.set_insp_file((&r.file.path).into());
        s.set_insp_target(r.preview.as_ref().and_then(|p| p.target.as_deref()).unwrap_or_default().into());
        s.set_insp_match(r.info.as_ref().map(ep_label).unwrap_or_default().into());
        if let Some(i) = &r.info {
            let first = i.episodes.first();
            let text = first.map(|e| e.overview.as_str()).filter(|o| !o.is_empty()).unwrap_or(&i.overview);
            s.set_insp_text(text.into());
            let lines = [
                ("originalTitle", Some(i.original_name.clone()).filter(|o| *o != i.name)),
                (if i.kind == Kind::Movie { "director" } else { "creator" }, i.director.clone()),
                ("genres", Some(i.genres.join(", "))),
                ("rating", (i.rating > 0.0).then(|| format!("{:.1}", i.rating))),
                ("certification", i.certification.clone()),
                ("runtime", i.runtime.map(|r| format!("{r} min"))),
                ("firstAired", first.and_then(|e| e.airdate.clone())),
            ];
            let mut v: Vec<_> =
                lines.into_iter().filter_map(|(k, x)| Some((self.t(k), x.filter(|x| !x.is_empty())?))).collect();
            let ids = [
                ("TMDB", i.tmdb_id.map(|x| x.to_string())),
                ("TheTVDB", i.tvdb_id.map(|x| x.to_string())),
                ("IMDb", i.imdb_id.clone()),
            ];
            v.extend(ids.into_iter().filter_map(|(k, x)| Some((k.to_string(), x?))));
            s.set_insp_pairs(pairs(v));
            s.set_insp_poster(self.poster(i.poster.as_deref()));
        }
        if tab != 2 {
            return;
        }
        let path = r.file.path.clone();
        let known = self.ren.borrow().media.as_ref().filter(|m| m.0 == path).map(|m| m.1.clone());
        let mut v = vec![(self.t("size"), fmt_size(r.file.size))];
        s.set_insp_error("".into());
        match known {
            Some(Err(e)) => s.set_insp_error(e.into()),
            Some(Ok(m)) => v.extend(self.media_lines(&m)),
            None if !r.file.is_subtitle => {
                let me = self.clone();
                self.ren.borrow_mut().media = Some((path.clone(), Ok(MediaInfo::default())));
                Win::go(async move {
                    let p = path.clone();
                    let m = me.call(back!(me, |c| commands::media_info(&c.app, p))).await;
                    let current = me.ren.borrow().media.as_ref().is_some_and(|x| x.0 == path);
                    if current {
                        me.ren.borrow_mut().media = Some((path, m.map_err(|e| me.explain(&e))));
                        me.show_inspector();
                    }
                })
            }
            None => {}
        }
        s.set_insp_media(pairs(v));
    }
    fn media_lines(&self, m: &MediaInfo) -> Vec<(String, String)> {
        let size = m.width.zip(m.height).map(|(w, h)| format!("{w}×{h}")).unwrap_or_default();
        let fps = m.fps.map(|f| format!(" @ {f:.2} fps")).unwrap_or_default();
        let ch = m.audio_channels.map(|c| format!(" ({c} ch)")).unwrap_or_default();
        [
            ("resolution", size + &fps),
            ("videoCodec", m.video_codec.clone().unwrap_or_default()),
            ("audioCodec", m.audio_codec.clone().unwrap_or_default() + &ch),
            ("audioLangs", m.audio_languages.join(", ")),
            ("subLangs", m.subtitle_languages.join(", ")),
            ("duration", m.duration.map(fmt_duration).unwrap_or_default()),
            ("bitrate", m.bitrate.map(|b| format!("{:.1} Mbps", b as f64 / 1e6)).unwrap_or_default()),
            ("container", m.container.clone()),
        ]
        .into_iter()
        .map(|(k, v)| (self.t(k), v))
        .collect()
    }

    pub fn load_rename(self: &Rc<Self>, paths: Vec<PathBuf>) {
        let (me, deep) = (self.clone(), self.settings().recursive);
        Win::go(async move {
            let r = me.job("scanning", |id| back!(me, |c| commands::scan_files(c, id, paths, deep))).await;
            let Some(r) = r else { return };
            add_files(&mut me.ren.borrow_mut().rows, r.files);
            me.show_rename();
            if !r.errors.is_empty() {
                me.toast(r.errors[..r.errors.len().min(3)].join("\n"), true);
            }
        })
    }

    // ---- new names: always computed by the backend from the current matches, format and action
    pub fn schedule_preview(self: &Rc<Self>) {
        let run = {
            let mut st = self.ren.borrow_mut();
            st.preview_run += 1;
            st.previewing = st.rows.iter().any(|r| r.info.is_some() || r.override_name.is_some());
            st.previewing.then_some(st.preview_run)
        };
        self.show_rename();
        let Some(run) = run else { return };
        Timer::single_shot(Duration::from_millis(60), move || {
            if let Some(w) = win() {
                Win::go(async move { w.preview(run).await })
            }
        });
    }
    async fn preview(self: &Rc<Self>, run: u64) {
        let live = || self.ren.borrow().preview_run == run;
        if !live() {
            return;
        }
        let s = self.settings();
        if uses_probe(&s.movie_format) || uses_probe(&s.tv_format) {
            let paths: Vec<String> = {
                let st = self.ren.borrow();
                let video = |r: &&Row| r.info.is_some() && !r.file.is_subtitle;
                st.rows.iter().filter(video).map(|r| r.file.path.clone()).collect()
            };
            if !paths.is_empty() {
                self.job("probing", |id| back!(self, |c| commands::probe_files_by(c, id, paths))).await;
            }
            if !live() {
                return;
            }
        }
        let req = PreviewReq {
            action: s.action,
            movie_format: s.movie_format,
            tv_format: s.tv_format,
            movie_dest: Some(s.movie_dest),
            tv_dest: Some(s.tv_dest),
            items: self
                .ren
                .borrow()
                .rows
                .iter()
                .map(|r| PreviewItem {
                    file: r.file.clone(),
                    info: r.info.clone(),
                    override_name: r.override_name.clone(),
                })
                .collect(),
        };
        let paths: Vec<String> = req.items.iter().map(|i| i.file.path.clone()).collect();
        let r = self.call(back!(self, |c| commands::preview(c, req))).await;
        if !live() {
            return;
        }
        self.ren.borrow_mut().previewing = false;
        match r {
            Ok(p) => {
                let mut by: HashMap<String, _> = paths.into_iter().zip(p).collect();
                for row in &mut self.ren.borrow_mut().rows {
                    if let Some(p) = by.remove(&row.file.path) {
                        row.preview = Some(p)
                    }
                }
            }
            Err(e) => self.fail(e),
        }
        self.show_rename();
    }

    // ---- matching
    /// `source`: ask only this service. With Shift the title or ID is typed first.
    fn matching(self: &Rc<Self>, mode: &str, lang: String, source: Option<Source>) {
        if self.shift.get() {
            return self.ask_titles(mode, source);
        }
        let files: Vec<MediaFile> = {
            let st = self.ren.borrow();
            let some = st.sel.set.len() > 1;
            let on = |i: &usize| !some || st.sel.set.contains(i);
            st.rows.iter().enumerate().filter(|(i, _)| on(i)).map(|(_, r)| r.file.clone()).collect()
        };
        if files.is_empty() {
            return;
        }
        let (me, mode) = (self.clone(), mode_of(mode));
        let prefer = self.preferred();
        Win::go(async move {
            let asked: HashSet<String> = files.iter().map(|f| f.path.clone()).collect();
            let work = |id| back!(me, |c| commands::match_files(c, id, files, mode, lang, source, prefer));
            let Some(r) = me.job("matching", work).await else { return };
            let done = r.iter().filter(|r| matches!(r, MatchResult::Matched { .. })).count();
            let text = me.tf("matchedOf", &[("a", done.to_string()), ("n", r.len().to_string())]);
            {
                let mut st = me.ren.borrow_mut();
                apply_results(&mut st.rows, r);
                let used = |k| source.unwrap_or_else(|| me.usable(k));
                st.queue = questions(st.rows.iter().filter(|r| asked.contains(&r.file.path)), mode, false, used).into();
            }
            me.schedule_preview();
            me.toast(text, false);
            me.next_question();
        })
    }
    fn preferred(&self) -> [Source; 2] {
        let s = &self.sh.borrow().settings;
        [s.movie_source, s.tv_source]
    }
    /// Where titles of this kind are looked up now.
    fn usable(&self, kind: Kind) -> Source {
        self.ctx.app.usable(self.preferred()[kind_index(kind) as usize])
    }
    /// One question per title of the selected files, or of all when none is selected.
    fn ask_titles(self: &Rc<Self>, mode: &str, source: Option<Source>) {
        if self.busy() {
            return;
        }
        {
            let mut st = self.ren.borrow_mut();
            let on = |i: &usize| st.sel.set.is_empty() || st.sel.set.contains(i);
            let rows = st.rows.iter().enumerate().filter(|(i, _)| on(i)).map(|(_, r)| r);
            st.queue = questions(rows, mode_of(mode), true, |k| source.unwrap_or_else(|| self.usable(k))).into();
        }
        self.next_question();
    }
    fn next_question(self: &Rc<Self>) {
        let g = self.ren.borrow().queue.front().cloned();
        match g {
            Some(g) => self.open_match(false, g),
            None => self.open(""),
        }
    }
    fn open_match(self: &Rc<Self>, manual: bool, g: Group) {
        let Group { why, source, kind, query: q, files, candidates: list } = g;
        let s = self.s();
        let p = files[0].parsed.clone();
        s.set_dm_manual(manual);
        s.set_dm_files(pairs(files.iter().take(4).map(|f| (f.stem.clone(), format!(".{}", f.ext))).collect()));
        s.set_dm_rest(if files.len() > 4 { format!("… +{}", files.len() - 4).into() } else { "".into() });
        s.set_dm_q(q.into());
        s.set_dm_id("".into());
        s.set_dm_note(match why {
            _ if manual => "".into(),
            Why::Ambiguous => self.t("unableIdentify").into(),
            Why::NotFound => self.t("notFoundAsk").into(),
            Why::Asked => self.t("askTitle").into(),
        });
        s.set_dm_season(p.season.unwrap_or(1).to_string().into());
        s.set_dm_eps(p.episodes.iter().map(u32::to_string).collect::<Vec<_>>().join(",").into());
        s.set_dm_more(if manual { 0 } else { self.ren.borrow().queue.len() as i32 - 1 });
        let search = why == Why::Asked && list.is_empty();
        {
            let mut st = self.ren.borrow_mut();
            let (seq, remember) = (st.mat.seq + 1, self.settings().remember);
            let (searched, asked) = (!search, s.get_dm_q().into());
            st.mat =
                Matching { manual, files, source, kind, list, sel: 0, remember, searched, asked, busy: false, seq };
        }
        self.show_match();
        self.open(""); // a new question starts with a fresh dialog
        self.open("match");
        if search {
            self.search_match(false);
        }
    }
    fn episodes_ok(&self) -> bool {
        let st = self.ren.borrow();
        let m = &st.mat;
        m.kind == Kind::Movie
            || m.files.len() != 1
            || m.files[0].parsed.airdate.is_some()
            || !parse_episodes(&self.s().get_dm_eps()).is_empty()
    }
    fn show_match(self: &Rc<Self>) {
        let n = self.ren.borrow().mat.list.len();
        self.m.matches.refresh(n);
        let (s, ok) = (self.s(), self.episodes_ok());
        let st = self.ren.borrow();
        let m = &st.mat;
        s.set_dm_kind(kind_index(m.kind));
        s.set_dm_source(source_index(m.source));
        s.set_dm_show_eps(m.kind == Kind::Episode && m.files.len() == 1 && m.files[0].parsed.airdate.is_none());
        s.set_dm_remember(m.remember);
        s.set_dm_busy(m.busy);
        s.set_dm_empty(if m.searched && !m.busy { self.t("noResults").into() } else { "".into() });
        s.set_dm_ok(ok && m.sel < n);
        s.set_dm_reveal(m.sel as i32);
    }
    fn search_match(self: &Rc<Self>, by_id: bool) {
        let q = if by_id { self.s().get_dm_id() } else { self.s().get_dm_q() }.to_string();
        if q.trim().is_empty() {
            return;
        }
        let (seq, kind, source) = {
            let mut st = self.ren.borrow_mut();
            st.mat.seq += 1;
            st.mat.busy = true;
            st.mat.asked = q.clone();
            (st.mat.seq, st.mat.kind, st.mat.source)
        };
        self.show_match();
        let (me, lang) = (self.clone(), self.settings().meta_lang);
        Win::go(async move {
            let r = if by_id {
                me.call(back!(me, |c| commands::search_id(&c.app, source, kind, q, lang))).await
            } else {
                let (t, y) = split_year(&q);
                let t = t.to_string();
                me.call(back!(me, |c| commands::search_titles(&c.app, source, kind, t, y, lang))).await
            };
            if me.ren.borrow().mat.seq != seq {
                return;
            }
            me.ren.borrow_mut().mat.busy = false;
            match r {
                Ok(l) => {
                    me.clear_toasts(); // an earlier "not an ID" is settled
                    let mut st = me.ren.borrow_mut();
                    // a pasted link knows better whether it is a film or a series
                    if let Some(c) = l.first() {
                        st.mat.kind = c.kind
                    }
                    (st.mat.list, st.mat.sel, st.mat.searched) = (l, 0, true);
                }
                Err(e) => me.fail(e),
            }
            me.show_match();
        })
    }
    /// Enter in a search field: the first time it searches, then it takes the selected result.
    fn enter_match(self: &Rc<Self>, by_id: bool) {
        let q = if by_id { self.s().get_dm_id() } else { self.s().get_dm_q() };
        let known = {
            let m = &self.ren.borrow().mat;
            (!m.busy && !m.list.is_empty() && m.asked == q.as_str()).then_some(m.sel)
        };
        match known {
            Some(i) => self.pick_match(i),
            None => self.search_match(by_id),
        }
    }
    fn pick_match(self: &Rc<Self>, i: usize) {
        if !self.episodes_ok() {
            return;
        }
        let (season, eps) = (self.s().get_dm_season(), parse_episodes(&self.s().get_dm_eps()));
        let (picked, mut files, remember, manual) = {
            let mut st = self.ren.borrow_mut();
            let Some(c) = st.mat.list.get(i) else { return };
            let picked = commands::Picked { source: c.source, kind: c.kind, id: c.id };
            st.mat.seq += 1; // a late search result must not reopen this question
            (picked, st.mat.files.clone(), st.mat.remember, st.mat.manual)
        };
        if let ([f], Kind::Episode) = (&mut files[..], picked.kind) {
            if f.parsed.airdate.is_none() {
                f.parsed.season = Some(season.trim().parse().unwrap_or(0));
                f.parsed.episodes = eps;
            }
        }
        self.close_match(manual);
        let (me, lang) = (self.clone(), self.settings().meta_lang);
        Win::go(async move {
            let work = |_| back!(me, |c| commands::resolve_match(&c.app, files, picked, lang, remember));
            let Some(r) = me.job("matching", work).await else { return };
            let bad = r.iter().find_map(|r| match r {
                MatchResult::Failed { error, .. } => Some(error.clone()),
                _ => None,
            });
            apply_results(&mut me.ren.borrow_mut().rows, r);
            me.schedule_preview();
            if let Some(e) = bad {
                me.toast(e, true)
            }
        })
    }
    fn close_match(self: &Rc<Self>, manual: bool) {
        self.ren.borrow_mut().mat.seq += 1;
        if manual {
            return self.open("");
        }
        self.ren.borrow_mut().queue.pop_front();
        self.next_question();
    }
    fn manual_match(self: &Rc<Self>) {
        let rows: Vec<Row> = {
            let st = self.ren.borrow();
            st.sel.set.iter().filter_map(|i| st.rows.get(*i)).cloned().collect()
        };
        let Some(r) = rows.first() else { return };
        let kind = r.info.as_ref().map_or(r.file.parsed.kind, |i| i.kind);
        let candidates = match &r.result {
            Some(MatchResult::Ambiguous { candidates, .. }) => candidates.clone(),
            _ => vec![],
        };
        let known = r.info.as_ref().map(|i| i.source).or(candidates.first().map(|c| c.source));
        let source = known.unwrap_or_else(|| self.usable(kind));
        let query = r.file.parsed.title.clone();
        let files = rows.into_iter().map(|r| r.file).collect();
        self.open_match(true, Group { why: Why::Asked, source, kind, query, files, candidates });
    }

    // ---- format editor
    pub fn open_format(self: &Rc<Self>, kind: i32, value: Option<String>) {
        let x = self.settings();
        let sample = (value.is_none() && self.sh.borrow().nav == 0).then(|| self.current()).flatten();
        {
            let mut st = self.ren.borrow_mut();
            let single = value.is_some();
            let texts = value.map_or([x.movie_format, x.tv_format], |v| [v.clone(), v]);
            st.fmt = Format { kind, texts, single, saved: None, sample: sample.map(|r| (r.file, r.info)) };
        }
        self.s().set_df_single(self.ren.borrow().fmt.single);
        // lines of variable buttons, filled like words in a paragraph
        let (mut lines, mut width) = (vec![vec![]], 0.0);
        for (v, hu, en) in VARS {
            let note = if self.hungarian() { hu } else { en };
            let w = 30.0 + (v.len() + 2) as f32 * 7.2 + note.chars().count() as f32 * 5.9;
            if width + w > 790.0 {
                lines.push(vec![]);
                width = 0.0;
            }
            width += w;
            lines.last_mut().unwrap().push((v.to_string(), note.to_string()));
        }
        self.s().set_df_vars(ModelRc::new(VecModel::from_iter(lines.into_iter().map(pairs))));
        self.show_format(true);
        self.sh.borrow_mut().fmt_open = true;
        self.s().set_fmt_open(true);
    }
    fn render_format(&self, f: &str) -> Result<String, String> {
        let st = self.ren.borrow();
        let (file, info) = st.fmt.sample.clone().map_or((None, None), |(f, i)| (Some(f), i));
        let kind = if st.fmt.kind == 0 { Kind::Movie } else { Kind::Episode };
        commands::format_check(&self.ctx.app, f.into(), kind, file, info).map_err(|e| e.message)
    }
    fn show_format(self: &Rc<Self>, all: bool) {
        let (kind, text) = {
            let st = self.ren.borrow();
            (st.fmt.kind, st.fmt.texts[st.fmt.kind as usize].clone())
        };
        let s = self.s();
        let r = self.render_format(&text);
        s.set_df_ok(r.is_ok());
        s.set_df_out(r.unwrap_or_else(|e| e).into());
        if all {
            s.set_df_kind(kind);
            self.show_saved();
            s.set_df_text(text.into());
            let ex = self.examples(kind as usize).into_iter();
            s.set_df_examples(pairs(ex.map(|f| (f.to_string(), self.render_format(f).unwrap_or_default())).collect()));
        }
    }
    /// The one with a Hungarian folder name is for Hungarian users only.
    fn examples(&self, kind: usize) -> Vec<&'static str> {
        let hu = self.hungarian();
        EXAMPLES[kind].iter().copied().filter(|f| hu || f.is_ascii()).collect()
    }
    /// Positions in the settings of the saved formats of the kind being edited.
    fn saved_formats(&self) -> Vec<(usize, NameFormat)> {
        let kind = self.ren.borrow().fmt.kind;
        let all = self.settings().formats.into_iter().enumerate();
        all.filter(|(_, f)| kind_index(f.kind) == kind).collect()
    }
    fn show_saved(&self) {
        let (s, all, at) = (self.s(), self.saved_formats(), self.ren.borrow().fmt.saved);
        s.set_df_saved(strings(std::iter::once(self.t("pickFormat")).chain(all.iter().map(|f| f.1.name.clone()))));
        s.set_df_saved_at(at.map_or(0, |i| i as i32 + 1));
        s.set_df_name(at.map(|i| all[i].1.name.clone()).unwrap_or_default().into());
    }
    fn pick_saved(self: &Rc<Self>, i: Option<usize>) {
        self.ren.borrow_mut().fmt.saved = i;
        match i.and_then(|i| self.saved_formats().into_iter().nth(i)) {
            Some((_, f)) => self.set_format(f.format, true),
            None => self.show_saved(),
        }
    }
    /// Under a new name it is added; under an existing one it takes the place of the old text.
    fn save_format(self: &Rc<Self>) {
        let name = self.s().get_df_name().trim().to_string();
        let (kind, format) = {
            let f = &self.ren.borrow().fmt;
            (if f.kind == 0 { Kind::Movie } else { Kind::Episode }, f.texts[f.kind as usize].clone())
        };
        if name.is_empty() || self.render_format(&format).is_err() {
            return;
        }
        self.update(|s| match s.formats.iter_mut().find(|f| f.kind == kind && f.name == name) {
            Some(f) => f.format = format,
            None => s.formats.push(NameFormat { name: name.clone(), kind, format }),
        });
        self.ren.borrow_mut().fmt.saved = self.saved_formats().iter().position(|f| f.1.name == name);
        self.show_saved();
        self.toast(self.t("saved"), false);
    }
    fn delete_format(self: &Rc<Self>) {
        let Some(i) = self.ren.borrow().fmt.saved else { return };
        let Some((at, f)) = self.saved_formats().into_iter().nth(i) else { return };
        let me = self.clone();
        Win::go(async move {
            let q = me.tf("deleteFormatConfirm", &[("n", f.name)]);
            if me.ask(me.t("deleteFormat"), q, me.t("deleteFormat")).await {
                me.update(|s| drop(s.formats.remove(at)));
                me.pick_saved(None);
            }
        })
    }
    fn set_format(self: &Rc<Self>, text: String, all: bool) {
        {
            let mut st = self.ren.borrow_mut();
            let k = st.fmt.kind as usize;
            st.fmt.texts[k] = text;
        }
        self.show_format(all);
    }
    pub fn insert_variable(self: &Rc<Self>, name: &str, a: i32, b: i32) -> i32 {
        let text = self.s().get_df_text().to_string();
        let at = |i: i32| (i.max(0) as usize).min(text.len());
        let (a, b) = (at(a.min(b)), at(a.max(b)));
        let new = format!("{}{{{name}}}{}", &text[..a], &text[b..]);
        self.set_format(new, true);
        (a + name.len() + 2) as i32
    }
    fn close_format(&self) {
        self.sh.borrow_mut().fmt_open = false;
        self.s().set_fmt_open(false);
    }
    fn use_format(self: &Rc<Self>) {
        self.close_format();
        let (single, [movie, tv], k) = {
            let f = &self.ren.borrow().fmt;
            (f.single, f.texts.clone(), f.kind)
        };
        if single {
            self.s().set_dp_format((if k == 0 { movie } else { tv }).into());
            self.read_preset();
        } else {
            self.update(|s| (s.movie_format, s.tv_format) = (movie, tv));
        }
    }

    // ---- confirmation and execution
    fn open_exec(self: &Rc<Self>) {
        let (ready, bad, unchanged, excluded) = {
            let mut st = self.ren.borrow_mut();
            st.exec = summarize(&st.rows);
            (st.exec.ready.len(), st.exec.bad.len(), st.exec.unchanged, st.exec.excluded)
        };
        let n = |x: usize| x.to_string();
        let action = self.t(action_key(self.settings().action));
        let line = self.tf("confirmBody", &[("action", action), ("n", n(ready))]);
        let mut rest = String::new();
        if unchanged > 0 {
            rest += &format!(" · {}", self.tf("confirmUnchanged", &[("n", n(unchanged))]));
        }
        if excluded > 0 {
            rest += &format!(" · {}", self.tf("confirmExcluded", &[("n", n(excluded))]));
        }
        self.m.ready.refresh(ready);
        self.m.bad.refresh(bad);
        let s = self.s();
        s.set_dx_ready_count(ready as i32);
        s.set_dx_bad_count(bad as i32);
        s.set_dx_bad_line(self.tf("conflictsBody", &[("n", n(bad))]).into());
        s.set_dx_line(line.into());
        s.set_dx_rest(rest.into());
        self.open("exec");
    }
    fn execute(self: &Rc<Self>) {
        self.open("");
        let action = self.settings().action;
        let (items, skip) = {
            let st = self.ren.borrow();
            let one = |i: &usize| {
                let r = &st.rows[*i];
                Some(Item { source: r.file.path.clone(), target: r.preview.as_ref()?.target.clone()? })
            };
            (st.exec.ready.iter().filter_map(one).collect::<Vec<_>>(), !st.exec.bad.is_empty())
        };
        if items.is_empty() {
            return;
        }
        let me = self.clone();
        Win::go(async move {
            let work = |id| back!(me, |c| commands::execute(c, id, action, items, skip));
            let r = me.job(action_key(action), work).await;
            if let Some(r) = r {
                let done: HashSet<&str> =
                    r.ops.iter().filter(|o| o.status == "done").map(|o| o.source.as_str()).collect();
                {
                    let mut st = me.ren.borrow_mut();
                    st.rows.retain(|row| !done.contains(row.file.path.as_str()));
                    st.sel.clear();
                }
                if r.failed + r.skipped > 0 {
                    let n = |x: usize| x.to_string();
                    let v = [("done", n(r.done)), ("failed", n(r.failed)), ("skipped", n(r.skipped))];
                    me.s().set_dr_line(me.tf("resultLine", &v).into());
                    let mut ops = r.ops;
                    ops.sort_by_key(|o| o.status != "failed");
                    let len = ops.len();
                    me.ren.borrow_mut().report = ops;
                    me.m.report.refresh(len);
                    me.open("report");
                } else {
                    me.toast(me.tf("doneToast", &[("n", r.done.to_string())]), false);
                }
            }
            me.schedule_preview(); // the disk may have changed: validate the remaining rows again
        })
    }

    // ---- history
    fn load_history(self: &Rc<Self>) {
        let me = self.clone();
        Win::go(async move {
            match me.call(back!(me, |c| async { commands::history(&c.app) })).await {
                Ok(all) => {
                    {
                        let h = &mut me.ren.borrow_mut().hist;
                        h.sel = h.sel.or(all.first().map(|b| b.id));
                        h.all = all;
                    }
                    me.show_history();
                    me.load_ops();
                }
                Err(e) => me.fail(e),
            }
        })
    }
    fn load_ops(self: &Rc<Self>) {
        let Some(id) = self.ren.borrow().hist.sel else { return };
        let me = self.clone();
        Win::go(async move {
            match me.call(back!(me, |c| async { commands::history_ops(&c.app, id) })).await {
                Ok(ops) if me.ren.borrow().hist.sel == Some(id) => {
                    let n = ops.len();
                    me.ren.borrow_mut().hist.ops = ops;
                    me.m.batch_ops.refresh(n);
                }
                Ok(_) => {}
                Err(e) => me.fail(e),
            }
        })
    }
    fn show_history(self: &Rc<Self>) {
        let q = self.s().get_dh_q().to_lowercase();
        let (shown, files, batches, undo) = {
            let mut st = self.ren.borrow_mut();
            let h = &mut st.hist;
            let hit = |b: &BatchRow| format!("{} {} {}", b.id, b.folder, b.created).to_lowercase().contains(&q);
            h.shown = (0..h.all.len()).filter(|i| hit(&h.all[*i])).collect();
            let cur = h.all.iter().find(|b| Some(b.id) == h.sel);
            (h.shown.len(), h.all.iter().map(|b| b.done).sum::<i64>(), h.all.len(), cur.is_some_and(|b| b.done > 0))
        };
        self.m.batches.refresh(shown);
        let s = self.s();
        s.set_dh_summary(self.tf("histSummary", &[("n", files.to_string()), ("b", batches.to_string())]).into());
        s.set_dh_can_undo(undo);
    }
    fn select_batch(self: &Rc<Self>, i: usize) {
        {
            let h = &mut self.ren.borrow_mut().hist;
            let Some(b) = h.shown.get(i) else { return };
            h.sel = Some(h.all[*b].id);
        }
        self.show_history();
        self.load_ops();
    }
    fn undo(self: &Rc<Self>) {
        let cur = {
            let st = self.ren.borrow();
            st.hist.all.iter().find(|b| Some(b.id) == st.hist.sel).map(|b| (b.id, b.done))
        };
        let Some((id, n)) = cur else { return };
        let me = self.clone();
        Win::go(async move {
            let q = me.tf("undoConfirm", &[("n", n.to_string())]);
            if !me.ask(me.t("undo"), q, me.t("undo")).await {
                return;
            }
            if let Some(r) = me.job("working", |job| back!(me, |c| commands::undo(c, job, id))).await {
                let n = r.ops.iter().filter(|o| o.status == "undone").count();
                let mut text = me.tf("undoneToast", &[("n", n.to_string())]);
                if r.status == "partiallyUndone" {
                    text += &format!(" · {}", me.t("s_partiallyUndone"))
                }
                me.toast(text, r.status != "undone");
            }
            me.load_history();
            me.schedule_preview();
        })
    }

    // ---- presets
    fn show_presets(self: &Rc<Self>) {
        let s = self.s();
        let st = self.ren.borrow();
        s.set_dp_names(ModelRc::new(VecModel::from_iter(st.presets.iter().enumerate().map(|(i, p)| ListRow {
            text: if p.name.is_empty() { "…".into() } else { (&p.name).into() },
            sel: i == st.preset,
            ..Default::default()
        }))));
        let p = st.presets.get(st.preset);
        s.set_dp_has(p.is_some());
        let Some(p) = p else { return };
        s.set_dp_name((&p.name).into());
        s.set_dp_format((&p.format).into());
        s.set_dp_dest((&p.dest).into());
        s.set_dp_mode(MODES.iter().position(|m| *m == p.mode).unwrap_or(0) as i32);
        s.set_dp_action(ACTIONS.iter().position(|a| *a == p.action).unwrap() as i32);
        s.set_dp_lang(lang_index(&p.lang));
        s.set_dp_source(p.source.map_or(0, |x| source_index(x) + 1));
    }
    fn change_preset(self: &Rc<Self>, f: impl FnOnce(&mut Preset)) {
        {
            let mut st = self.ren.borrow_mut();
            let i = st.preset;
            if let Some(p) = st.presets.get_mut(i) {
                f(p)
            }
        }
        self.show_presets();
    }
    fn read_preset(self: &Rc<Self>) {
        let s = self.s();
        let (name, format, dest) = (s.get_dp_name(), s.get_dp_format(), s.get_dp_dest());
        self.change_preset(|p| (p.name, p.format, p.dest) = (name.into(), format.into(), dest.into()));
    }
    fn use_preset(self: &Rc<Self>, p: Preset) {
        self.update(|s| {
            let dest = |old: &mut String| {
                if !p.dest.is_empty() {
                    *old = p.dest.clone()
                }
            };
            if p.mode != "episode" {
                s.movie_format = p.format.clone();
                dest(&mut s.movie_dest);
            }
            if p.mode != "movie" {
                s.tv_format = p.format.clone();
                dest(&mut s.tv_dest);
            }
            s.action = p.action;
            s.meta_lang = p.lang.clone();
        });
        self.matching(&p.mode, p.lang, p.source);
    }

    fn set_checked(self: &Rc<Self>, rows: &[usize]) {
        {
            let mut st = self.ren.borrow_mut();
            let Some(to) = rows.first().and_then(|i| st.rows.get(*i)).map(|r| !r.checked) else { return };
            for i in rows {
                st.rows[*i].checked = to
            }
        }
        self.show_rename();
    }
    fn selected(&self) -> Vec<usize> {
        self.ren.borrow().sel.set.iter().copied().collect()
    }
    fn remove_selected(self: &Rc<Self>) {
        if self.selected().is_empty() || self.busy() {
            return;
        }
        {
            let mut st = self.ren.borrow_mut();
            let sel = std::mem::take(&mut st.sel).set;
            let mut i = 0;
            st.rows.retain(|_| {
                i += 1;
                !sel.contains(&(i - 1))
            });
        }
        self.schedule_preview();
    }
    fn open_name(self: &Rc<Self>) {
        let Some(r) = self.current() else { return };
        self.ren.borrow_mut().name_row = self.selected()[0];
        let name = r.override_name.or(r.preview.and_then(|p| p.name)).unwrap_or(r.file.stem);
        self.s().set_dn_text(name.into());
        self.open("name");
    }
    fn row_menu(self: &Rc<Self>) {
        let Some(r) = self.current() else { return };
        let kind = kind_index(r.info.as_ref().map_or(r.file.parsed.kind, |i| i.kind));
        let head = r.info.as_ref().map_or(r.file.stem.clone(), ep_label);
        let path = r.file.path.clone();
        self.open_menu(
            vec![
                Entry::Head(head, ""),
                item("find", self.t("editMatch"), |w| w.act("manual", 0)),
                item("edit", self.t("editName"), |w| w.open_name()),
                item("edit", self.t("editFormat"), move |w| w.open_format(kind, None)),
                Entry::Sep,
                item("info", self.t("inspect"), |w| {
                    w.ren.borrow_mut().insp = true;
                    w.show_rename()
                }),
                item("folder", self.t("reveal"), move |w| w.reveal(path)),
                item("warn", self.t("exclude"), |w| w.set_checked(&w.selected())),
                item("remove", self.t("remove"), |w| w.remove_selected()),
            ],
            false,
        );
    }

    // ---- events
    pub fn act_rename(self: &Rc<Self>, name: &str, arg: i32) -> bool {
        let lang = self.settings().meta_lang;
        match name {
            "remove" => self.remove_selected(),
            "ren-clear" => {
                {
                    let mut st = self.ren.borrow_mut();
                    st.rows.clear();
                    st.sel.clear();
                }
                self.schedule_preview()
            }
            "match" => self.matching("auto", lang, None),
            "manual" if !self.busy() => self.manual_match(),
            "manual" => {}
            "exec" => self.open_exec(),
            "inspect" => {
                self.ren.borrow_mut().insp ^= true;
                self.show_rename()
            }
            "insp-tab" => {
                self.ren.borrow_mut().insp_tab = arg;
                self.show_rename()
            }
            "format" => {
                let k = self.current().and_then(|r| r.info).map_or(0, |i| kind_index(i.kind));
                self.open_format(k, None)
            }
            "history" => {
                let widths = [(40, true), (0, false), (90, false), (90, true), (130, false), (150, false)];
                let col = |(w, right)| crate::Col { w: w as f32, title: "".into(), right };
                self.s().set_dh_cols(ModelRc::new(VecModel::from_iter(widths.map(col))));
                self.s().set_dh_q("".into());
                self.ren.borrow_mut().hist = Default::default();
                self.m.batch_ops.refresh(0);
                self.show_history();
                self.open("history");
                self.load_history()
            }
            "fetch-menu" => {
                let go = |mode: &'static str, s: Option<Source>| {
                    move |w: &Rc<Win>| w.matching(mode, w.settings().meta_lang, s)
                };
                self.open_menu(
                    vec![
                        Entry::Head(self.t("fetchTitle"), "fetch"),
                        Entry::Group(self.t("smartMode")),
                        item("match", self.t("automatic"), go("auto", None)),
                        item("find", self.t("titleOrId"), |w| w.ask_titles("auto", None)),
                        Entry::Group(self.t("movieMode")),
                        item("rename", "TMDB", go("movie", Some(Source::Tmdb))),
                        item("rename", "TheTVDB", go("movie", Some(Source::Tvdb))),
                        Entry::Group(self.t("episodeMode")),
                        item("episodes", "TMDB", go("episode", Some(Source::Tmdb))),
                        item("episodes", "TheTVDB", go("episode", Some(Source::Tvdb))),
                        Entry::Sep,
                        Entry::Group(self.t("options")),
                        item("edit", self.t("editFormat"), |w| w.act("format", 0)),
                        item("tools", self.t("preferences"), |w| w.act("settings-tab", 0)),
                    ],
                    false,
                )
            }
            "action-menu" => {
                let now = self.settings().action;
                let mut v = vec![Entry::Head(self.t("action"), "tools")];
                v.extend(ACTIONS.iter().zip(["go", "folder", "copy", "link"]).map(|(a, icon)| {
                    let label = self.t(action_key(*a));
                    Entry::Item(icon, label, *a == now, Box::new(move |w| w.update(|s| s.action = *a)))
                }));
                v.push(Entry::Sep);
                v.push(item("folder", self.t("destination"), |w| w.act("settings-tab", 1)));
                self.open_menu(v, false)
            }
            "preset-menu" => {
                let mut v = vec![Entry::Head(self.t("presets"), "preset")];
                v.extend(self.settings().presets.into_iter().map(|p| {
                    let icon = if p.mode == "episode" { "episodes" } else { "rename" };
                    item(icon, p.name.clone(), move |w| w.use_preset(p))
                }));
                v.push(Entry::Sep);
                v.push(item("edit", self.t("editPresets"), |w| {
                    {
                        let presets = w.settings().presets;
                        let mut st = w.ren.borrow_mut();
                        (st.presets, st.preset) = (presets, 0);
                    }
                    w.show_presets();
                    w.open("presets")
                }));
                self.open_menu(v, false)
            }
            "dlg-close" => {
                let (dlg, manual) = (self.sh.borrow().dlg, self.ren.borrow().mat.manual);
                if dlg == "match" {
                    self.close_match(manual)
                } else {
                    self.open("")
                }
            }
            "d-search" => self.search_match(!self.s().get_dm_id().trim().is_empty()),
            "d-search-title" => self.enter_match(false),
            "d-search-id" => self.enter_match(true),
            "d-remember" => {
                self.ren.borrow_mut().mat.remember ^= true;
                self.show_match()
            }
            "d-pick" => {
                let i = self.ren.borrow().mat.sel;
                self.pick_match(i)
            }
            "d-skip-all" => {
                self.ren.borrow_mut().queue.clear();
                self.open("")
            }
            "f-close" => self.close_format(),
            "f-use" => self.use_format(),
            "f-kind" => {
                {
                    let f = &mut self.ren.borrow_mut().fmt;
                    (f.kind, f.saved) = (arg, None);
                }
                self.show_format(true)
            }
            "f-example" => {
                let k = self.ren.borrow().fmt.kind as usize;
                self.set_format(self.examples(k)[arg as usize].into(), true)
            }
            "f-save" => self.save_format(),
            "f-delete" => self.delete_format(),
            "d-go" => self.execute(),
            "d-undo" => self.undo(),
            "d-name" => {
                let v = self.s().get_dn_text().to_string();
                if !v.trim().is_empty() {
                    {
                        let mut st = self.ren.borrow_mut();
                        let i = st.name_row;
                        if let Some(r) = st.rows.get_mut(i) {
                            r.override_name = Some(v)
                        }
                    }
                    self.open("");
                    self.schedule_preview()
                }
            }
            "d-preset-new" => {
                {
                    let mut st = self.ren.borrow_mut();
                    st.presets.push(Preset {
                        name: self.t("newPreset"),
                        mode: "auto".into(),
                        format: "{n}".into(),
                        action: Action::Rename,
                        dest: String::new(),
                        lang,
                        source: None,
                    });
                    st.preset = st.presets.len() - 1;
                }
                self.show_presets()
            }
            "d-preset-del" => {
                {
                    let mut st = self.ren.borrow_mut();
                    let i = st.preset;
                    if i < st.presets.len() {
                        st.presets.remove(i);
                        st.preset = i.saturating_sub(1);
                    }
                }
                self.show_presets()
            }
            "d-preset-format" => {
                let p = {
                    let st = self.ren.borrow();
                    st.presets.get(st.preset).cloned()
                };
                if let Some(p) = p {
                    self.open_format((p.mode == "episode") as i32, Some(p.format))
                }
            }
            "d-preset-save" => {
                let mut v = self.ren.borrow().presets.clone();
                v.retain(|p| !p.name.trim().is_empty() && !p.format.trim().is_empty());
                self.update(|s| s.presets = v);
                self.open("")
            }
            _ => return false,
        }
        true
    }
    pub fn row_rename(self: &Rc<Self>, list: &str, event: &str, i: usize, ctrl: bool, shift: bool) -> bool {
        match list {
            "left" | "right" => {
                if i >= self.ren.borrow().rows.len() {
                    return true;
                }
                match event {
                    "press" => {
                        self.ren.borrow_mut().sel.click(i, ctrl, shift);
                        self.show_rename()
                    }
                    "check" => self.set_checked(&[i]),
                    _ => {
                        let inside = self.ren.borrow().sel.set.contains(&i);
                        if !inside {
                            self.ren.borrow_mut().sel.click(i, false, false);
                            self.show_rename()
                        }
                        self.row_menu()
                    }
                }
            }
            "dm" => {
                self.ren.borrow_mut().mat.sel = i;
                self.show_match();
                if event == "open" {
                    self.pick_match(i)
                }
            }
            "batch" => self.select_batch(i),
            "preset" => {
                self.ren.borrow_mut().preset = i;
                self.show_presets()
            }
            "bad" | "ready" | "ops" => {}
            _ => return false,
        }
        true
    }
    pub fn key_rename(self: &Rc<Self>, list: &str, key: &str) -> bool {
        match list {
            "left" | "right" => {
                let n = self.ren.borrow().rows.len();
                let cur = self.ren.borrow().sel.first();
                match key {
                    "delete" => self.remove_selected(),
                    "all" => {
                        self.ren.borrow_mut().sel.set = (0..n).collect();
                        self.show_rename()
                    }
                    "enter" => self.act("manual", 0),
                    "f2" => self.open_name(),
                    "space" => self.set_checked(&self.selected()),
                    _ => {
                        let next = if cur.is_none() && n > 0 { Some(0) } else { step(cur.unwrap_or(0), n, key) };
                        let Some(i) = next else { return true };
                        self.ren.borrow_mut().sel.click(i, false, false);
                        self.show_rename();
                        self.s().set_ren_reveal(i as i32)
                    }
                }
            }
            "dm" => {
                let (cur, n) = (self.ren.borrow().mat.sel, self.ren.borrow().mat.list.len());
                if key == "enter" {
                    self.pick_match(cur)
                } else if let Some(i) = step(cur, n, key) {
                    self.ren.borrow_mut().mat.sel = i;
                    self.show_match()
                } else {
                    return false;
                }
            }
            "batch" => {
                let (cur, n) = {
                    let h = &self.ren.borrow().hist;
                    (h.shown.iter().position(|i| Some(h.all[*i].id) == h.sel).unwrap_or(0), h.shown.len())
                };
                match step(cur, n, key) {
                    Some(i) => self.select_batch(i),
                    None => return false,
                }
            }
            "preset" => {
                let (cur, n) = (self.ren.borrow().preset, self.ren.borrow().presets.len());
                match step(cur, n, key) {
                    Some(i) => {
                        self.ren.borrow_mut().preset = i;
                        self.show_presets()
                    }
                    None => return false,
                }
            }
            _ => return false,
        }
        true
    }
    pub fn edit_rename(self: &Rc<Self>, name: &str, text: &str) {
        match name {
            "df" => self.set_format(text.into(), false),
            "dm-eps" => self.show_match(),
            "dm-q" => self.s().set_dm_id("".into()), // the button searches for what was typed last
            "dh" => self.show_history(),
            "dp" => self.read_preset(),
            _ => {}
        }
    }
    pub fn pick_rename(self: &Rc<Self>, name: &str, i: i32, lang: String) {
        match name {
            "dm-kind" => {
                self.ren.borrow_mut().mat.kind = if i == 0 { Kind::Movie } else { Kind::Episode };
                self.show_match();
                self.search_match(!self.s().get_dm_id().trim().is_empty())
            }
            "dm-source" => {
                self.ren.borrow_mut().mat.source = SOURCES[i as usize];
                self.show_match();
                self.search_match(!self.s().get_dm_id().trim().is_empty())
            }
            "df-saved" => self.pick_saved((i > 0).then(|| i as usize - 1)),
            "dp-mode" => self.change_preset(|p| p.mode = MODES[i as usize].into()),
            "dp-action" => self.change_preset(|p| p.action = ACTIONS[i as usize]),
            "dp-source" => self.change_preset(|p| p.source = (i > 0).then(|| SOURCES[i as usize - 1])),
            "dp-lang" => self.change_preset(|p| p.lang = lang),
            _ => {}
        }
    }
}
