//! The window's shell: state shared by all pages, jobs, messages, menus, questions and event routing.
//! Everything here runs on the UI thread; work goes to the tokio runtime through `Win::call` and `Win::job`.
use crate::{
    commands::{self, CmdError, Ctx, R},
    logic::*,
    ListRow, MainWindow, MenuRow, Pair, TableRow, Toast,
};
use mediabot_core::{
    model::{Progress, Source},
    ops::Action,
};
use slint::{ComponentHandle, Global, Model, ModelNotify, ModelRc, ModelTracker, SharedString, Timer, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future::Future,
    path::PathBuf,
    rc::Rc,
    time::Duration,
};

type Build<T> = dyn Fn(&Rc<Win>, usize) -> T;
/// Builds rows only when they are shown, so 10,000 files cost as little as ten.
pub struct Lazy<T> {
    len: Cell<usize>,
    get: Box<Build<T>>,
    notify: ModelNotify,
}
impl<T: 'static> Lazy<T> {
    pub fn new(get: impl Fn(&Rc<Win>, usize) -> T + 'static) -> Rc<Self> {
        Rc::new(Lazy { len: Cell::new(0), get: Box::new(get), notify: Default::default() })
    }
    /// The rows changed. Must not be called while the state is borrowed mutably.
    pub fn refresh(&self, len: usize) {
        if self.len.replace(len) != len {
            self.notify.reset()
        } else {
            (0..len).for_each(|i| self.notify.row_changed(i))
        }
    }
}
impl<T: 'static> Model for Lazy<T> {
    type Data = T;
    fn row_count(&self) -> usize {
        self.len.get()
    }
    fn row_data(&self, i: usize) -> Option<T> {
        (i < self.len.get()).then(|| win().map(|w| (self.get)(&w, i))).flatten()
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

thread_local! { static WIN: RefCell<Option<Rc<Win>>> = const { RefCell::new(None) } }
pub fn win() -> Option<Rc<Win>> {
    WIN.with(|w| w.borrow().clone())
}

pub struct Job {
    id: String,
    label: String,
    progress: Option<Progress>,
    pub cancelled: bool,
}
type MenuAction = Box<dyn FnOnce(&Rc<Win>)>;
#[derive(Default)]
pub struct Shell {
    pub nav: i32,
    pub settings: Settings,
    pub jobs: Vec<Job>,
    seq: u64,
    toasts: Vec<(u64, Toast)>,
    menu: Vec<(MenuRow, Option<MenuAction>)>,
    menu_cur: Option<usize>,
    pub dlg: &'static str,
    pub fmt_open: bool,
    ask: Option<futures::channel::oneshot::Sender<bool>>,
}
pub struct Models {
    pub left: Rc<Lazy<ListRow>>,
    pub right: Rc<Lazy<ListRow>>,
    pub matches: Rc<Lazy<ListRow>>,
    pub bad: Rc<Lazy<ListRow>>,
    pub ready: Rc<Lazy<ListRow>>,
    pub report: Rc<Lazy<ListRow>>,
    pub batch_ops: Rc<Lazy<ListRow>>,
    pub batches: Rc<Lazy<TableRow>>,
    pub episodes: Rc<Lazy<ListRow>>,
    pub found: Rc<Lazy<ListRow>>,
    pub videos: Rc<Lazy<ListRow>>,
    pub subs: Rc<Lazy<ListRow>>,
    pub sums: Rc<Lazy<ListRow>>,
    pub files: Rc<Lazy<ListRow>>,
    pub groups: Rc<Lazy<ListRow>>,
    pub dupes: Rc<Lazy<ListRow>>,
    pub media: Rc<Lazy<TableRow>>,
    pub list: Rc<Lazy<ListRow>>,
}
pub struct Win {
    pub w: MainWindow,
    pub ctx: Ctx,
    pub rt: tokio::runtime::Handle,
    texts: Texts,
    system_hungarian: bool,
    pub sh: RefCell<Shell>,
    pub ren: RefCell<crate::rename::State>,
    pub tools: RefCell<crate::tools::State>,
    pub m: Models,
    posters: RefCell<HashMap<String, Option<slint::Image>>>,
    /// Shift is held down.
    pub shift: Cell<bool>,
    /// Kept open: on Linux the copied text is gone with it.
    clipboard: RefCell<Option<arboard::Clipboard>>,
    save: Timer,
    dropped: (RefCell<Vec<PathBuf>>, Timer),
}

pub fn strings<S: Into<SharedString>>(v: impl IntoIterator<Item = S>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from_iter(v.into_iter().map(Into::into)))
}
pub fn pairs(v: Vec<(String, String)>) -> ModelRc<Pair> {
    ModelRc::new(VecModel::from_iter(v.into_iter().map(|(a, b)| Pair { a: a.into(), b: b.into() })))
}
pub const ACTIONS: [Action; 4] = [Action::Rename, Action::Move, Action::Copy, Action::Hardlink];
pub fn action_key(a: Action) -> &'static str {
    ["act_rename", "act_move", "act_copy", "act_hardlink"][ACTIONS.iter().position(|x| *x == a).unwrap()]
}
pub const SOURCES: [Source; 2] = [Source::Tmdb, Source::Tvdb];
pub fn source_index(s: Source) -> i32 {
    (s == Source::Tvdb) as i32
}
pub fn lang_index(code: &str) -> i32 {
    LANGS.iter().position(|l| l.0 == code).unwrap_or(0) as i32
}

/// One line of a menu.
pub enum Entry {
    Head(String, &'static str),
    Group(String),
    Sep,
    Item(&'static str, String, bool, MenuAction),
}
pub fn item(icon: &'static str, label: impl Into<String>, run: impl FnOnce(&Rc<Win>) + 'static) -> Entry {
    Entry::Item(icon, label.into(), false, Box::new(run))
}

/// Async command with the shared context, run on the worker threads.
#[macro_export]
macro_rules! back {
    ($w:expr, |$c:ident| $body:expr) => {{
        let $c = $w.ctx.clone();
        async move { $body.await }
    }};
}

impl Win {
    pub fn start(w: MainWindow, ctx: Ctx, rt: tokio::runtime::Handle) -> Rc<Self> {
        use crate::{rename as r, tools as t};
        let m = Models {
            left: Lazy::new(r::left_row),
            right: Lazy::new(r::right_row),
            matches: Lazy::new(r::match_row),
            bad: Lazy::new(r::bad_row),
            ready: Lazy::new(r::ready_row),
            report: Lazy::new(|w, i| r::op_row(w, &w.ren.borrow().report[i])),
            batch_ops: Lazy::new(|w, i| r::op_row(w, &w.ren.borrow().hist.ops[i])),
            batches: Lazy::new(r::batch_row),
            episodes: Lazy::new(t::episode_row),
            found: Lazy::new(t::found_row),
            videos: Lazy::new(t::video_row),
            subs: Lazy::new(t::sub_row),
            sums: Lazy::new(t::sum_row),
            files: Lazy::new(t::file_row),
            groups: Lazy::new(t::group_row),
            dupes: Lazy::new(t::dupe_row),
            media: Lazy::new(t::media_row),
            list: Lazy::new(|w, i| ListRow { text: (&w.tools.borrow().list[i]).into(), ..Default::default() }),
        };
        let locale = crate::shell::locale();
        let settings = load_settings(commands::settings_get(&ctx.app).ok().flatten().as_deref(), &locale);
        let me = Rc::new(Win {
            w,
            ctx,
            rt,
            texts: Texts::load(),
            system_hungarian: is_hungarian(&locale),
            sh: RefCell::new(Shell { settings, ..Default::default() }),
            ren: Default::default(),
            tools: Default::default(),
            m,
            posters: Default::default(),
            shift: Default::default(),
            clipboard: Default::default(),
            save: Timer::default(),
            dropped: Default::default(),
        });
        WIN.with(|x| *x.borrow_mut() = Some(me.clone()));
        me.connect();
        me.tools.borrow_mut().ep_lang = lang_index(&me.settings().meta_lang);
        me.tools.borrow_mut().ep_source = source_index(me.ctx.app.usable(me.settings().tv_source));
        me.refresh_secrets();
        me.refresh_all();
        if !commands::interrupted(&me.ctx.app).is_empty() {
            me.toast(me.t("interrupted"), true);
        }
        me
    }
    /// Called after the event loop ends: nothing typed in the last moment is lost.
    pub fn finish(self: &Rc<Self>) {
        self.store_settings();
        WIN.with(|x| x.borrow_mut().take());
    }
    pub fn s(&self) -> crate::S<'_> {
        crate::S::get(&self.w)
    }
    fn connect(self: &Rc<Self>) {
        let s = self.s();
        s.set_ren_left(self.m.left.clone().into());
        s.set_ren_right(self.m.right.clone().into());
        s.set_dm_rows(self.m.matches.clone().into());
        s.set_dx_bad(self.m.bad.clone().into());
        s.set_dx_ready(self.m.ready.clone().into());
        s.set_dr_rows(self.m.report.clone().into());
        s.set_dh_ops(self.m.batch_ops.clone().into());
        s.set_dh_batches(self.m.batches.clone().into());
        s.set_ep_rows(self.m.episodes.clone().into());
        s.set_found(self.m.found.clone().into());
        s.set_sub_videos(self.m.videos.clone().into());
        s.set_sub_results(self.m.subs.clone().into());
        s.set_sum_rows(self.m.sums.clone().into());
        s.set_fil_rows(self.m.files.clone().into());
        s.set_fil_groups(self.m.groups.clone().into());
        s.set_fil_dupes(self.m.dupes.clone().into());
        s.set_fil_media(self.m.media.clone().into());
        s.set_lst_rows(self.m.list.clone().into());
        s.set_langs(strings(LANGS.iter().map(|l| l.1)));
        s.set_sources(strings(SOURCES.map(|s| s.name())));
        #[cfg(not(windows))]
        {
            let c = crate::C::get(&self.w);
            c.set_ui("sans-serif".into());
            c.set_mono("monospace".into());
        }
        s.set_version(env!("CARGO_PKG_VERSION").into());
        let texts = Texts::load();
        crate::T::get(&self.w).on_get(move |k, l| {
            debug_assert!(texts.has(&k), "missing text: {k}");
            texts.get(&k, l == 1).into()
        });
        let b = crate::Bus::get(&self.w);
        b.on_act(|name, arg| {
            if let Some(w) = win() {
                w.act(&name, arg)
            }
        });
        b.on_row(|list, event, i, ctrl, shift| {
            if let Some(w) = win() {
                w.row(&list, &event, i as usize, ctrl, shift)
            }
        });
        b.on_key(|list, key, ctrl| win().is_some_and(|w| w.key(&list, &key, ctrl)));
        b.on_edit(|name, text| {
            if let Some(w) = win() {
                w.edit(&name, &text)
            }
        });
        b.on_pick(|name, i| {
            if let Some(w) = win() {
                w.pick(&name, i)
            }
        });
        b.on_insert(|name, a, b| win().map_or(0, |w| w.insert_variable(&name, a, b)));
        b.on_open_select(|name, options, index| {
            let Some(w) = win() else { return };
            let e = options
                .iter()
                .enumerate()
                .map(|(i, o)| {
                    let name = name.clone();
                    let run: MenuAction = Box::new(move |w| w.pick(&name, i as i32));
                    Entry::Item("", o.into(), i as i32 == index, run)
                })
                .collect();
            w.open_menu(e, true);
        });
    }

    // ---- texts and settings
    pub fn hungarian(&self) -> bool {
        match self.sh.borrow().settings.ui.as_str() {
            "hu" => true,
            "en" => false,
            _ => self.system_hungarian,
        }
    }
    pub fn t(&self, key: &str) -> String {
        self.texts.get(key, self.hungarian()).into()
    }
    pub fn tf(&self, key: &str, vars: &[(&str, String)]) -> String {
        let hu = self.hungarian();
        let text = self.texts.get(key, hu);
        if hu {
            fill(text, vars)
        } else {
            fill(&singular(text, vars), vars)
        }
    }
    pub fn has_text(&self, key: &str) -> bool {
        self.texts.has(key)
    }
    pub fn settings(&self) -> Settings {
        self.sh.borrow().settings.clone()
    }
    /// Change settings, store them shortly after, and show the effects.
    pub fn update(self: &Rc<Self>, f: impl FnOnce(&mut Settings)) {
        let old = self.settings();
        f(&mut self.sh.borrow_mut().settings);
        let new = self.settings();
        if old == new {
            return;
        }
        self.save.start(slint::TimerMode::SingleShot, Duration::from_millis(200), || {
            if let Some(w) = win() {
                w.store_settings()
            }
        });
        if old.ui != new.ui {
            self.refresh_all();
        } else {
            self.show_settings();
            self.show_rename();
        }
        let naming = |s: &Settings| {
            (s.action, s.movie_format.clone(), s.tv_format.clone(), s.movie_dest.clone(), s.tv_dest.clone())
        };
        if naming(&old) != naming(&new) {
            self.schedule_preview();
        }
    }
    fn store_settings(self: &Rc<Self>) {
        let json = serde_json::to_string(&self.sh.borrow().settings).expect("settings");
        if let Err(e) = commands::settings_set(&self.ctx.app, json) {
            self.fail(e);
        }
    }
    pub fn refresh_all(self: &Rc<Self>) {
        crate::T::get(&self.w).set_lang(self.hungarian() as i32);
        self.show_settings();
        self.show_rename();
        self.show_tools();
    }

    // ---- background work
    pub fn go(f: impl Future<Output = ()> + 'static) {
        slint::spawn_local(f).expect("event loop");
    }
    pub async fn call<T: Send + 'static>(&self, f: impl Future<Output = R<T>> + Send + 'static) -> R<T> {
        match self.rt.spawn(f).await {
            Ok(r) => r,
            Err(e) => Err(mediabot_core::Error::Other(e.to_string()).into()),
        }
    }
    /// Work shown in the status bar with a Cancel button. Errors are reported; the result is then `None`.
    pub async fn job<T, F>(self: &Rc<Self>, label: &str, f: impl FnOnce(String) -> F) -> Option<T>
    where
        T: Send + 'static,
        F: Future<Output = R<T>> + Send + 'static,
    {
        let id = self.job_start(label);
        let r = self.call(f(id.clone())).await;
        self.job_end(&id);
        r.map_err(|e| self.fail(e)).ok()
    }
    pub fn job_start(self: &Rc<Self>, label: &str) -> String {
        let label = self.t(label);
        let mut sh = self.sh.borrow_mut();
        sh.seq += 1;
        let id = format!("j{}", sh.seq);
        sh.jobs.push(Job { id: id.clone(), label, progress: None, cancelled: false });
        drop(sh);
        self.show_job();
        id
    }
    /// Returns whether the user cancelled it.
    pub fn job_end(self: &Rc<Self>, id: &str) -> bool {
        let mut sh = self.sh.borrow_mut();
        let i = sh.jobs.iter().position(|j| j.id == id);
        let cancelled = i.is_some_and(|i| sh.jobs.remove(i).cancelled);
        drop(sh);
        self.show_job();
        cancelled
    }
    pub fn job_cancelled(&self, id: &str) -> bool {
        self.sh.borrow().jobs.iter().any(|j| j.id == id && j.cancelled)
    }
    pub fn progress(self: &Rc<Self>, id: &str, p: Progress) {
        if let Some(j) = self.sh.borrow_mut().jobs.iter_mut().find(|j| j.id == id) {
            j.progress = Some(p);
        }
        self.show_job();
    }
    fn show_job(&self) {
        let (s, sh) = (self.s(), self.sh.borrow());
        s.set_busy(!sh.jobs.is_empty());
        let Some(j) = sh.jobs.last() else { return };
        s.set_job_label(j.label.as_str().into());
        let (mut pct, mut text) = (-1.0, String::new());
        if let Some(p) = &j.progress {
            if p.total > 0 {
                pct = (p.done as f32 / p.total as f32).min(1.0);
                text = format!("{:.0}% {}", pct * 100.0, p.label);
            } else {
                text = format!("{} {}", p.done, p.label);
            }
        }
        s.set_job_pct(pct);
        s.set_job_text(text.into());
    }
    pub fn busy(&self) -> bool {
        !self.sh.borrow().jobs.is_empty()
    }

    // ---- messages and questions
    pub fn toast(self: &Rc<Self>, text: String, error: bool) {
        let mut sh = self.sh.borrow_mut();
        sh.seq += 1;
        let id = sh.seq;
        sh.toasts.retain(|t| t.1.error);
        let extra = sh.toasts.len().saturating_sub(2);
        sh.toasts.drain(..extra);
        sh.toasts.push((id, Toast { text: text.into(), error }));
        drop(sh);
        self.show_toasts();
        Timer::single_shot(Duration::from_millis(if error { 9000 } else { 4000 }), move || {
            if let Some(w) = win() {
                w.sh.borrow_mut().toasts.retain(|t| t.0 != id);
                w.show_toasts();
            }
        });
    }
    pub fn clear_toasts(&self) {
        self.sh.borrow_mut().toasts.clear();
        self.show_toasts()
    }
    fn show_toasts(&self) {
        let v: Vec<Toast> = self.sh.borrow().toasts.iter().map(|t| t.1.clone()).collect();
        self.s().set_toasts(ModelRc::new(VecModel::from(v)));
    }
    /// Error text the user can act on.
    pub fn explain(&self, e: &CmdError) -> String {
        let m = e.message.clone();
        match e.code {
            "auth" => self.t("e_auth"),
            "notConfigured" => self.tf("e_notConfigured", &[("m", m.replace(" is not configured", ""))]),
            "network" => self.tf("e_network", &[("m", m)]),
            "nothingToDo" => self.t("e_nothingToDo"),
            "nothingToUndo" => self.t("e_nothingToUndo"),
            "badId" => self.t("e_badId"),
            "conflicts" => self.t("e_conflicts"),
            "cancelled" => self.t("cancelled"),
            _ => m,
        }
    }
    pub fn fail(self: &Rc<Self>, e: CmdError) {
        self.toast(self.explain(&e), e.code != "cancelled");
    }
    pub async fn ask(self: &Rc<Self>, title: String, text: String, ok: String) -> bool {
        let (tx, rx) = futures::channel::oneshot::channel();
        self.sh.borrow_mut().ask = Some(tx);
        let s = self.s();
        s.set_ask_title(title.into());
        s.set_ask_text(text.into());
        s.set_ask_ok(ok.into());
        s.set_ask_open(true);
        rx.await.unwrap_or(false)
    }
    fn answer(&self, v: bool) {
        self.s().set_ask_open(false);
        let tx = self.sh.borrow_mut().ask.take();
        if let Some(tx) = tx {
            let _ = tx.send(v);
        }
    }
    pub fn open(&self, dlg: &'static str) {
        crate::Bus::get(&self.w).set_tip("".into());
        self.sh.borrow_mut().dlg = dlg;
        self.s().set_dlg(dlg.into());
    }
    pub fn copy(self: &Rc<Self>, text: String) {
        let mut c = self.clipboard.borrow_mut();
        let put = || {
            if c.is_none() {
                *c = Some(arboard::Clipboard::new()?);
            }
            c.as_mut().unwrap().set_text(text)
        };
        match { put }() {
            Ok(()) => self.toast(self.t("copied"), false),
            Err(e) => self.toast(e.to_string(), true),
        }
    }
    fn dialog(&self) -> rfd::AsyncFileDialog {
        rfd::AsyncFileDialog::new().set_parent(&self.w.window().window_handle())
    }
    pub async fn choose(&self, folder: bool, title: &str) -> Vec<PathBuf> {
        let d = self.dialog().set_title(self.t(title));
        let r = if folder { d.pick_folders().await } else { d.pick_files().await };
        r.into_iter().flatten().map(|f| f.path().into()).collect()
    }
    pub async fn choose_checksum_file(&self) -> Option<PathBuf> {
        let d = self.dialog().add_filter("SFV / MD5 / SHA", &["sfv", "md5", "sha1", "sha256"]);
        Some(d.pick_file().await?.path().into())
    }
    /// The native dialog asks before replacing a file.
    pub async fn save_as(self: &Rc<Self>, name: String, text: String) {
        let Some(f) = self.dialog().set_file_name(name).save_file().await else { return };
        match commands::save_text(f.path().into(), text) {
            Ok(()) => self.toast(self.t("saved"), false),
            Err(e) => self.fail(e),
        }
    }
    pub fn reveal(self: &Rc<Self>, path: String) {
        if let Err(e) = commands::reveal(path) {
            self.fail(e)
        }
    }
    /// Empty until the picture has arrived; then the lists are drawn again.
    pub fn poster(self: &Rc<Self>, path: Option<&str>) -> slint::Image {
        let Some(path) = path else { return Default::default() };
        if let Some(i) = self.posters.borrow().get(path) {
            return i.clone().unwrap_or_default();
        }
        let mut p = self.posters.borrow_mut();
        if p.len() >= 100 {
            p.clear(); // about 10 MB
        }
        p.insert(path.into(), None);
        let (me, path) = (self.clone(), path.to_string());
        Self::go(async move {
            let key = path.clone();
            let get = back!(me, |c| async {
                let jpeg = commands::poster(&c.app, path).await?;
                let i = image::load_from_memory(&jpeg).map_err(|e| mediabot_core::Error::Other(e.to_string()))?;
                Ok(if i.width() > 200 { i.thumbnail(154, 231) } else { i }.into_rgb8())
            });
            if let Ok(i) = me.call(get).await {
                let b = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(&i, i.width(), i.height());
                me.posters.borrow_mut().insert(key, Some(slint::Image::from_rgb8(b)));
                me.m.matches.refresh(me.m.matches.row_count());
                me.m.found.refresh(me.m.found.row_count());
                me.show_inspector();
            }
        });
        Default::default()
    }

    // ---- menus
    pub fn open_menu(&self, entries: Vec<Entry>, plain: bool) {
        let row = |kind: &str, icon: &str, text: String, on| MenuRow {
            kind: kind.into(),
            icon: icon.into(),
            text: text.into(),
            on,
        };
        let menu: Vec<_> = entries
            .into_iter()
            .map(|e| match e {
                Entry::Head(t, i) => (row("head", i, t, false), None),
                Entry::Group(t) => (row("group", "", t, false), None),
                Entry::Sep => (row("sep", "", String::new(), false), None),
                Entry::Item(i, t, on, f) => (row("item", i, t, on), Some(f)),
            })
            .collect();
        let h: i32 = menu
            .iter()
            .map(|m| match m.0.kind.as_str() {
                "sep" => 7,
                "head" => 30,
                "group" => 22,
                _ => 26,
            })
            .sum();
        let s = self.s();
        s.set_menu(ModelRc::new(VecModel::from_iter(menu.iter().map(|m| m.0.clone()))));
        s.set_menu_h((h + 8) as f32);
        s.set_menu_plain(plain);
        s.set_menu_cur(-1);
        let mut sh = self.sh.borrow_mut();
        sh.menu_cur = menu.iter().position(|m| m.0.on);
        sh.menu = menu;
        drop(sh);
        s.set_menu_open(true);
    }
    fn close_menu(&self) {
        self.sh.borrow_mut().menu.clear();
        self.s().set_menu_open(false);
    }
    fn pick_menu(self: &Rc<Self>, i: usize) {
        let f = self.sh.borrow_mut().menu.get_mut(i).and_then(|m| m.1.take());
        if let Some(f) = f {
            self.close_menu();
            f(self);
        }
    }
    fn menu_key(self: &Rc<Self>, k: &str) {
        let is = |x: slint::platform::Key| k == SharedString::from(x).as_str();
        use slint::platform::Key as K;
        if is(K::Escape) {
            return self.close_menu();
        }
        let (n, cur) = (self.sh.borrow().menu.len(), self.sh.borrow().menu_cur);
        if is(K::Return) || k == " " {
            if let Some(i) = cur {
                self.pick_menu(i)
            }
            return;
        }
        let usable = |i: &usize| self.sh.borrow().menu[*i].1.is_some();
        let next = if is(K::DownArrow) {
            (cur.map_or(0, |c| c + 1)..n).find(usable).or(cur)
        } else if is(K::UpArrow) {
            (0..cur.unwrap_or(n)).rev().find(usable).or(cur)
        } else {
            cur
        };
        self.sh.borrow_mut().menu_cur = next;
        self.s().set_menu_cur(next.map_or(-1, |i| i as i32));
    }

    // ---- events from the window
    /// Files dropped on the window arrive one by one.
    pub fn drop_file(self: &Rc<Self>, p: PathBuf) {
        self.dropped.0.borrow_mut().push(p);
        self.dropped.1.start(slint::TimerMode::SingleShot, Duration::from_millis(40), || {
            if let Some(w) = win() {
                let v = std::mem::take(&mut *w.dropped.0.borrow_mut());
                w.drop_files(v);
            }
        });
    }
    pub fn drop_files(self: &Rc<Self>, v: Vec<PathBuf>) {
        let free = {
            let sh = self.sh.borrow();
            sh.jobs.is_empty() && sh.dlg.is_empty() && !sh.fmt_open && sh.ask.is_none()
        };
        if free {
            self.close_menu();
            self.load(v);
        }
    }
    /// Give files to the page that is showing.
    pub fn load(self: &Rc<Self>, v: Vec<PathBuf>) {
        if v.is_empty() {
            return;
        }
        let nav = self.sh.borrow().nav;
        match nav {
            0 => self.load_rename(v),
            2 => self.load_videos(v),
            3 => self.load_sums(v),
            4 => self.load_filter(v),
            _ => {}
        }
    }
    pub fn act(self: &Rc<Self>, name: &str, arg: i32) {
        // the page behind a dialog can still be reached with the keyboard or a screen reader
        let (dlg, fmt, ask) = {
            let sh = self.sh.borrow();
            (!sh.dlg.is_empty(), sh.fmt_open, sh.ask.is_some())
        };
        let starts = |p: &[&str]| p.iter().any(|p| name.starts_with(p));
        let allowed = name == "cancel"
            || starts(&["menu-"])
            || if ask {
                starts(&["ask-"])
            } else if fmt {
                starts(&["f-"])
            } else if dlg {
                starts(&["d-", "dlg-"])
            } else {
                true
            };
        if !allowed {
            return;
        }
        match name {
            "menu-close" => self.close_menu(),
            "menu-pick" => self.pick_menu(arg as usize),
            "ask-yes" => self.answer(true),
            "ask-no" => self.answer(false),
            "cancel" => {
                let id = self.sh.borrow_mut().jobs.last_mut().map(|j| {
                    j.cancelled = true;
                    j.id.clone()
                });
                if let Some(id) = id {
                    commands::cancel(&self.ctx.app, id)
                }
            }
            "nav" => {
                self.sh.borrow_mut().nav = arg;
                self.s().set_nav(arg);
                crate::Bus::get(&self.w).set_tip("".into());
            }
            "settings-tab" => {
                self.sh.borrow_mut().nav = 6;
                self.s().set_nav(6);
                self.s().set_set_tab(arg);
            }
            "load-menu" => {
                let pick = |folder: bool, title: &'static str| {
                    move |w: &Rc<Win>| {
                        let w = w.clone();
                        Win::go(async move {
                            let v = w.choose(folder, title).await;
                            w.load(v)
                        })
                    }
                };
                self.open_menu(
                    vec![
                        Entry::Head(self.t("loadFiles"), "folder"),
                        item("folder", self.t("selectFolder"), pick(true, "selectFolder")),
                        item("file", self.t("selectFiles"), pick(false, "selectFiles")),
                    ],
                    false,
                )
            }
            _ => {
                let known = self.act_rename(name, arg) || self.act_tools(name, arg) || self.act_settings(name, arg);
                debug_assert!(known, "unknown action {name}");
            }
        }
    }
    fn row(self: &Rc<Self>, list: &str, event: &str, i: usize, ctrl: bool, shift: bool) {
        if !self.row_rename(list, event, i, ctrl, shift) {
            self.row_tools(list, event, i, ctrl, shift)
        }
    }
    fn key(self: &Rc<Self>, list: &str, k: &str, ctrl: bool) -> bool {
        if list == "menu" {
            self.menu_key(k);
            return true;
        }
        use slint::platform::Key as K;
        let named = [
            (K::Delete, "delete"),
            (K::Return, "enter"),
            (K::F2, "f2"),
            (K::UpArrow, "up"),
            (K::DownArrow, "down"),
            (K::Home, "home"),
            (K::End, "end"),
        ];
        let name = match named.iter().find(|n| k == SharedString::from(n.0).as_str()) {
            Some(n) => n.1,
            None if k == " " => "space",
            None if k == "a" && ctrl => "all",
            None => return false,
        };
        self.key_rename(list, name) || self.key_tools(list, name)
    }
    fn edit(self: &Rc<Self>, name: &str, text: &str) {
        match name {
            "movie-dest" => self.update(|s| s.movie_dest = text.into()),
            "tv-dest" => self.update(|s| s.tv_dest = text.into()),
            "ffprobe" => self.update(|s| s.ffprobe_path = text.into()),
            "lst" => self.render_list(),
            _ => self.edit_rename(name, text),
        }
    }
    fn pick(self: &Rc<Self>, name: &str, i: i32) {
        let lang = LANGS.get(i as usize).map_or("en-US", |l| l.0).to_string();
        match name {
            "ui" => self.update(|s| s.ui = UI_LANGS[i as usize].into()),
            "meta" => self.update(|s| s.meta_lang = lang),
            "action" => self.update(|s| s.action = ACTIONS[i as usize]),
            "movie-source" => self.update(|s| s.movie_source = SOURCES[i as usize]),
            "tv-source" => self.update(|s| s.tv_source = SOURCES[i as usize]),
            "ep-season" | "ep-lang" | "ep-source" | "sub-lang" => self.pick_tools(name, i),
            _ => self.pick_rename(name, i, lang),
        }
    }
}
/// Moves a single selection with the arrow keys.
pub fn step(cur: usize, len: usize, key: &str) -> Option<usize> {
    let last = len.checked_sub(1)?;
    match key {
        "up" => Some(cur.saturating_sub(1).min(last)),
        "down" => Some((cur + 1).min(last)),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}
