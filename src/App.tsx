import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, ApiError, onProgress, type ProgressEvent } from "./api";
import { AppCtx, type Ctx } from "./app-context";
import { TrCtx, translator } from "./i18n";
import { defaults, loadSettings } from "./logic";
import { ChecksumPanel, EpisodesPanel, FilterPanel, ListPanel, SubtitlesPanel } from "./panels";
import { RenamePanel } from "./Rename";
import { SettingsPanel } from "./Settings";
import type { SecretKey, Settings } from "./types";
import { Btn, Dialog, Icon, Menu, type MenuState } from "./ui";

const NAV = ["rename", "episodes", "subtitles", "checksums", "filter", "list", "settings"] as const;
const PANELS = {
  rename: RenamePanel,
  episodes: EpisodesPanel,
  subtitles: SubtitlesPanel,
  checksums: ChecksumPanel,
  filter: FilterPanel,
  list: ListPanel,
};

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null),
    [nav, setNav] = useState<(typeof NAV)[number]>("rename"),
    [sTab, setSTab] = useState("general"),
    [toasts, setToasts] = useState<{ id: number; text: string; kind: string }[]>([]),
    [menu, setMenu] = useState<MenuState | null>(null),
    [ask, setAsk] = useState<{ title: string; text: string; ok: string; done: (v: boolean) => void } | null>(null);
  const [jobs, setJobs] = useState<{ id: string; label: string; p?: ProgressEvent }[]>([]),
    [dropped, setDropped] = useState<{ paths: string[] } | null>(null),
    [over, setOver] = useState(false);
  const s = settings ?? defaults,
    t = useMemo(() => translator(s.ui), [s.ui]),
    seq = useRef(0),
    tr = useRef(t);
  tr.current = t;
  const toast = useCallback((text: string, kind: "info" | "error" = "info") => {
    const id = ++seq.current;
    setToasts((x) => [...x.filter((y) => y.kind === "error").slice(-2), { id, text, kind }]);
    setTimeout(() => setToasts((x) => x.filter((y) => y.id !== id)), kind === "error" ? 9000 : 4000);
  }, []);
  const fail = useCallback(
    (e: unknown) => {
      const c = e instanceof ApiError ? e.code : "other",
        m = e instanceof Error ? e.message : String(e),
        T = tr.current;
      if (c === "cancelled") toast(T("cancelled"));
      else
        toast(
          c === "auth"
            ? T("e_auth")
            : c === "notConfigured"
              ? T("e_notConfigured", { m: m.replace(" is not configured", "") })
              : c === "network"
                ? T("e_network", { m })
                : c === "nothingToDo"
                  ? T("e_nothingToDo")
                  : c === "nothingToUndo"
                    ? T("e_nothingToUndo")
                    : c === "conflicts"
                      ? T("e_conflicts")
                      : m,
          "error",
        );
    },
    [toast],
  );
  const job = useCallback<Ctx["job"]>(
    async (label, f) => {
      const id = `j${++seq.current}`;
      setJobs((x) => [...x, { id, label }]);
      try {
        return await f(id);
      } catch (e) {
        fail(e);
        return undefined;
      } finally {
        setJobs((x) => x.filter((j) => j.id !== id));
      }
    },
    [fail],
  );
  const update = useCallback((p: Partial<Settings>) => setSettings((x) => ({ ...(x ?? defaults), ...p })), []);
  const confirm = useCallback(
    (title: string, text: string, ok: string) => new Promise<boolean>((done) => setAsk({ title, text, ok, done })),
    [],
  );
  const openSettings = useCallback((tab?: string) => {
    if (tab) setSTab(tab);
    setNav("settings");
  }, []);
  const [secrets, setSecrets] = useState<Partial<Record<SecretKey, boolean>> | null>(null);
  const refreshSecrets = useCallback(() => api.secretsPresent().then(setSecrets, fail), [fail]);
  useEffect(() => {
    void refreshSecrets();
  }, [refreshSecrets]);
  const closeMenu = useCallback(() => setMenu(null), []);

  useEffect(() => {
    api.settingsGet().then(
      (j) => setSettings(loadSettings(j)),
      (e) => {
        setSettings(defaults);
        fail(e);
      },
    );
    api.interrupted().then(
      (x) => {
        if (x.length) toast(tr.current("interrupted"), "error");
      },
      () => {},
    );
  }, [fail, toast]);
  const saved = useRef<Settings | null>(null);
  useEffect(() => {
    if (!settings) return;
    if (!saved.current) {
      saved.current = settings;
      return;
    }
    const h = setTimeout(() => {
      api.settingsSet(settings).catch(fail);
    }, 200);
    return () => clearTimeout(h);
  }, [settings, fail]);
  useEffect(() => {
    document.documentElement.lang = s.ui;
  }, [s.ui]);
  useEffect(() => {
    const u = onProgress((p) => setJobs((x) => x.map((j) => (j.id === p.job ? { ...j, p } : j))));
    return () => void u.then((f) => f());
  }, []);
  const blocked = useRef(false);
  useEffect(() => {
    const u = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      setOver(p.type === "enter" || p.type === "over");
      if (p.type === "drop" && !blocked.current && !document.querySelector("[role=dialog]"))
        setDropped({ paths: p.paths });
    });
    void u.then(() => {
      document.documentElement.dataset.ready = "1";
    });
    return () => void u.then((f) => f());
  }, []);

  const busy = jobs.length > 0;
  blocked.current = busy;
  const ctx = useMemo<Ctx>(
    () => ({
      settings: s,
      update,
      toast,
      fail,
      job,
      busy,
      secrets,
      refreshSecrets,
      menu: setMenu,
      confirm,
      openSettings,
    }),
    [s, update, toast, fail, job, busy, secrets, refreshSecrets, confirm, openSettings],
  );
  const j = jobs.at(-1),
    pct = j?.p && j.p.total > 0 ? Math.min(100, (j.p.done / j.p.total) * 100) : null;
  const answer = (v: boolean) => {
    ask?.done(v);
    setAsk(null);
  };
  return (
    <TrCtx.Provider value={t}>
      <AppCtx.Provider value={ctx}>
        <div
          className="h-full flex flex-col"
          onContextMenu={(e) => {
            if (!(e.target as HTMLElement).closest("input")) e.preventDefault();
          }}
        >
          <header className="flex-none h-12 grid place-items-center bg-head border-b border-[#1d1e1f] pl-[104px]">
            <h1 className="text-[22px] font-light text-dim">{t(nav)}</h1>
          </header>
          <div className="flex flex-1 min-h-0">
            <nav
              className="flex-none -mt-9 ml-2 mb-2 w-[94px] p-1 bg-base border border-line shadow-lg z-10 overflow-y-auto"
              aria-label="MediaBot"
            >
              {NAV.map((n) => (
                <button
                  type="button"
                  key={n}
                  aria-current={n === nav ? "page" : undefined}
                  className={`nav ${n === nav ? "on" : ""}`}
                  onClick={() => setNav(n)}
                >
                  <Icon n={n} s={36} />
                  {t(n)}
                </button>
              ))}
            </nav>
            <main className="flex-1 min-w-0 p-4 pt-5">
              {settings && (
                <>
                  {(Object.keys(PANELS) as (keyof typeof PANELS)[]).map((k) => {
                    const P = PANELS[k];
                    return (
                      <div key={k} className="h-full" hidden={nav !== k}>
                        <P active={nav === k} dropped={dropped} />
                      </div>
                    );
                  })}
                  {nav === "settings" && <SettingsPanel tab={sTab} setTab={setSTab} />}
                </>
              )}
            </main>
          </div>
          <footer className="flex-none h-7 px-3 flex items-center gap-3 border-t border-line bg-head" role="status">
            {j && (
              <>
                <Icon n="busy" spin />
                <span className="w-40 truncate">{j.label}</span>
                <div className="w-64 h-2 bg-deep rounded overflow-hidden">
                  <div
                    className={`h-full bg-link ${pct == null ? "w-1/3 animate-pulse" : ""}`}
                    style={pct == null ? undefined : { width: `${pct}%` }}
                  />
                </div>
                <span className="hint truncate flex-1">
                  {pct != null ? `${Math.round(pct)}% ` : j.p?.done ? `${j.p.done} ` : ""}
                  {j.p?.label}
                </span>
                <Btn
                  onClick={() => {
                    void api.cancel(j.id);
                    dispatchEvent(new CustomEvent("job-cancel", { detail: j.id }));
                  }}
                >
                  {t("cancel")}
                </Btn>
              </>
            )}
          </footer>
          {over && <div className="fixed inset-2 z-40 border-2 border-dashed border-link pointer-events-none" />}
          {menu && <Menu m={menu} close={closeMenu} />}
          {ask && (
            <Dialog
              sheet
              title={ask.title}
              icon="info"
              width={440}
              onClose={() => answer(false)}
              footer={
                <>
                  <Btn icon="bad" onClick={() => answer(false)}>
                    {t("cancel")}
                  </Btn>
                  <Btn icon="ok" primary onClick={() => answer(true)}>
                    {ask.ok}
                  </Btn>
                </>
              }
            >
              {ask.text}
            </Dialog>
          )}
          <div
            className="fixed top-1 left-1/2 -translate-x-1/2 z-[70] flex flex-col gap-1 pointer-events-none"
            aria-live="polite"
          >
            {toasts.map((x) => (
              <div
                key={x.id}
                className="flex gap-3 items-center bg-head border border-[#15161a] shadow-xl px-4 py-3 max-w-[560px] whitespace-pre-line"
              >
                <Icon n={x.kind === "error" ? "warn" : "info"} s={24} />
                <span>{x.text}</span>
              </div>
            ))}
          </div>
        </div>
      </AppCtx.Provider>
    </TrCtx.Provider>
  );
}
