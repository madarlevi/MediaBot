//! Settings page.
use crate::logic::UI_LANGS;
use crate::{
    back,
    commands::{self, R},
    ui::*,
};
use std::{future::Future, rc::Rc};

const TMDB: &[&str] = &["tmdbKey"];
const TVDB: &[&str] = &["tvdbKey", "tvdbPin"];
const OS: &[&str] = &["osKey", "osUser", "osPass"];

impl Win {
    pub fn refresh_secrets(self: &Rc<Self>) {
        let p = commands::secrets_present(&self.ctx.app);
        let (s, has) = (self.s(), |k: &str| p.get(k).copied().unwrap_or(false));
        s.set_setup(!has("tmdbKey") && !has("tvdbKey"));
        s.set_has_tvdb(has("tvdbKey"));
        s.set_has_pin(has("tvdbPin"));
        s.set_has_tmdb(has("tmdbKey"));
        s.set_has_os(has("osKey"));
        s.set_has_user(has("osUser"));
        s.set_has_pass(has("osPass"));
    }
    pub fn show_settings(self: &Rc<Self>) {
        let (s, x) = (self.s(), self.settings());
        s.set_actions(strings(ACTIONS.map(|a| self.t(action_key(a)))));
        s.set_action_name(self.t(action_key(x.action)).into());
        s.set_set_ui(UI_LANGS.iter().position(|l| *l == x.ui).unwrap_or(0) as i32);
        s.set_set_meta(lang_index(&x.meta_lang));
        s.set_set_movie_source(source_index(x.movie_source));
        s.set_set_tv_source(source_index(x.tv_source));
        s.set_set_recursive(x.recursive);
        s.set_set_remember(x.remember);
        s.set_set_action(ACTIONS.iter().position(|a| *a == x.action).unwrap() as i32);
        s.set_set_movie(x.movie_format.into());
        s.set_set_tv(x.tv_format.into());
        s.set_set_movie_dest(x.movie_dest.into());
        s.set_set_tv_dest(x.tv_dest.into());
        s.set_sub_hu(x.sub_langs.iter().any(|l| l == "hu"));
        s.set_sub_en(x.sub_langs.iter().any(|l| l == "en"));
        s.set_sub_utf8(x.sub_utf8);
        s.set_ffprobe(x.ffprobe_path.into());
        let all = x.sub_langs.iter().map(|l| l.to_uppercase()).collect::<Vec<_>>().join(" + ");
        s.set_sub_langs(strings([all, self.t("hu"), self.t("en")]));
    }
    /// Store what was typed, then try the service.
    fn test<F>(self: &Rc<Self>, keys: &'static [&'static str], show: fn(&Win, bool, String), f: F)
    where
        F: Future<Output = R<String>> + Send + 'static,
    {
        let me = self.clone();
        let s = self.s();
        s.set_testing(true);
        let typed = |k: &str| match k {
            "tmdbKey" => s.get_k_tmdb(),
            "tvdbKey" => s.get_k_tvdb(),
            "tvdbPin" => s.get_k_pin(),
            "osKey" => s.get_k_os(),
            "osUser" => s.get_k_user(),
            _ => s.get_k_pass(),
        };
        let mut stored = Ok(());
        for k in keys {
            let v = typed(k);
            if stored.is_ok() && !v.is_empty() {
                stored = commands::secret_set(&self.ctx.app, k.to_string(), v.into());
            }
        }
        if stored.is_ok() {
            self.clear_typed(keys);
        }
        self.refresh_secrets();
        Win::go(async move {
            let r = match stored {
                Ok(()) => me.call(f).await,
                Err(e) => Err(e),
            };
            me.s().set_testing(false);
            match r {
                Ok(t) => show(&me, true, t),
                Err(e) if e.code == "notConfigured" => show(&me, false, me.t("notSet")),
                Err(e) => show(&me, false, me.explain(&e)),
            }
        });
    }
    fn clear_typed(&self, keys: &[&str]) {
        let s = self.s();
        if keys.contains(&"tmdbKey") {
            s.set_k_tmdb("".into());
        } else if keys.contains(&"tvdbKey") {
            s.set_k_tvdb("".into());
            s.set_k_pin("".into());
        } else if !keys.is_empty() {
            s.set_k_os("".into());
            s.set_k_user("".into());
            s.set_k_pass("".into());
        }
    }
    pub fn act_settings(self: &Rc<Self>, name: &str, arg: i32) -> bool {
        let tmdb: fn(&Win, bool, String) = |w, ok, t| {
            w.s().set_ok_tmdb(ok);
            w.s().set_msg_tmdb(t.into())
        };
        let tvdb: fn(&Win, bool, String) = |w, ok, t| {
            w.s().set_ok_tvdb(ok);
            w.s().set_msg_tvdb(t.into())
        };
        let os: fn(&Win, bool, String) = |w, ok, t| {
            w.s().set_ok_os(ok);
            w.s().set_msg_os(t.into())
        };
        let cleared = |r: R<usize>| match r {
            Ok(n) => self.toast(self.tf("cleared", &[("n", n.to_string())]), false),
            Err(e) => self.fail(e),
        };
        let language = |l: &str| {
            self.update(|s| {
                let on = |x: &str| s.sub_langs.iter().any(|y| y == x) != (x == l);
                let n: Vec<String> = ["hu", "en"].into_iter().filter(|x| on(x)).map(String::from).collect();
                if !n.is_empty() {
                    s.sub_langs = n
                }
            })
        };
        match name {
            "set-recursive" => self.update(|s| s.recursive ^= true),
            "set-remember" => self.update(|s| s.remember ^= true),
            "set-format" => self.open_format(arg, None),
            "browse" => {
                let me = self.clone();
                Win::go(async move {
                    let v = me.choose(true, if arg == 0 { "movieDest" } else { "tvDest" }).await;
                    if let Some(p) = v.first().map(|p| p.to_string_lossy().into_owned()) {
                        me.update(|s| *(if arg == 0 { &mut s.movie_dest } else { &mut s.tv_dest }) = p)
                    }
                })
            }
            "test-tmdb" => {
                let ok = self.t("connOk");
                self.test(TMDB, tmdb, back!(self, |c| async { commands::test_tmdb(&c.app).await.map(|_| ok) }))
            }
            "test-tvdb" => {
                let ok = self.t("connOk");
                self.test(TVDB, tvdb, back!(self, |c| async { commands::test_tvdb(&c.app).await.map(|_| ok) }))
            }
            "test-os" => {
                let (ok, left) = (self.t("connOk"), self.t("dlLeft"));
                self.test(
                    OS,
                    os,
                    back!(self, |c| async {
                        Ok(match commands::test_opensubtitles(&c.app).await? {
                            Some(n) => format!("{ok} · {}", crate::logic::fill(&left, &[("n", n.to_string())])),
                            None => ok,
                        })
                    }),
                )
            }
            "test-ff" => {
                let show: fn(&Win, bool, String) = |w, ok, t| {
                    w.s().set_ok_ff(ok);
                    w.s().set_msg_ff(t.into())
                };
                self.test(&[], show, back!(self, |c| commands::test_ffprobe(&c.app)))
            }
            "link" => {
                let which = ["tmdbKey", "osKey", "tmdb", "source", "tvdbKey", "tvdb"][arg as usize];
                if let Err(e) = commands::open_link(which.into()) {
                    self.fail(e)
                }
            }
            "forget" => {
                let (keys, service, show) = match arg {
                    0 => (TMDB, "TMDB", tmdb),
                    1 => (OS, "OpenSubtitles", os),
                    _ => (TVDB, "TheTVDB", tvdb),
                };
                let me = self.clone();
                Win::go(async move {
                    let q = me.tf("removeKeyConfirm", &[("s", service.into())]);
                    if !me.ask(me.t("removeKey"), q, me.t("removeKey")).await {
                        return;
                    }
                    let mut r = Ok(());
                    for k in keys {
                        r = r.and(commands::secret_set(&me.ctx.app, k.to_string(), String::new()));
                    }
                    match r {
                        Ok(()) => show(&me, true, me.t("keyRemoved")),
                        Err(e) => me.fail(e),
                    }
                    me.clear_typed(keys);
                    me.refresh_secrets();
                })
            }
            "sub-hu" => language("hu"),
            "sub-en" => language("en"),
            "sub-utf8" => self.update(|s| s.sub_utf8 ^= true),
            "cache-clear" => cleared(commands::cache_clear(&self.ctx.app)),
            "confirmed-clear" => cleared(commands::confirmed_clear(&self.ctx.app)),
            _ => return false,
        }
        true
    }
}
