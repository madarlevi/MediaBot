import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { useApp } from "./app-context";
import { useT } from "./i18n";
import { baseName, dirName, fmtDuration, fmtSize, LANGS, selectIndex } from "./logic";
import { pickPaths } from "./Rename";
import type {
  Algo,
  Candidate,
  DupeGroup,
  EpisodeInfo,
  HashRow,
  LocalSub,
  MatchInfo,
  MediaFile,
  MediaInfo,
  SubResult,
} from "./types";
import { Btn, Dialog, Icon, menuAt, Pane, Poster, VList } from "./ui";

export interface PanelProps {
  active: boolean;
  dropped: { paths: string[] } | null;
}
const useDrop = ({ active, dropped }: PanelProps, f: (p: string[]) => void) =>
  useEffect(() => {
    if (active && dropped) f(dropped.paths);
  }, [dropped]); // eslint-disable-line
const useSave = () => {
  const t = useT(),
    { fail, toast } = useApp();
  return async (name: string, text: string) => {
    const path = await save({ defaultPath: name });
    if (path) await api.saveText(path, text).then(() => toast(t("saved")), fail);
  };
};
const useCopy = () => {
  const t = useT(),
    { toast, fail } = useApp();
  return (s: string) => navigator.clipboard.writeText(s).then(() => toast(t("copied")), fail);
};
const LoadBtn = ({ load }: { load: (p: string[]) => void }) => {
  const t = useT(),
    app = useApp();
  return (
    <Btn
      icon="folder"
      disabled={app.busy}
      onClick={(e) =>
        app.menu(
          menuAt(e, [
            { head: t("loadFiles"), icon: "folder" },
            { icon: "folder", label: t("selectFolder"), run: () => void pickPaths(true, t("selectFolder")).then(load) },
            { icon: "file", label: t("selectFiles"), run: () => void pickPaths(false, t("selectFiles")).then(load) },
          ]),
        )
      }
    >
      {t("load")}
    </Btn>
  );
};

export function EpisodesPanel(_: PanelProps) {
  const t = useT(),
    app = useApp(),
    copy = useCopy(),
    saveAs = useSave();
  const [q, setQ] = useState(""),
    [lang, setLang] = useState(app.settings.metaLang),
    [season, setSeason] = useState(""),
    [found, setFound] = useState<Candidate[] | null>(null),
    [sel, setSel] = useState(0);
  const [tabs, setTabs] = useState<{ info: MatchInfo; episodes: EpisodeInfo[] }[]>([]),
    [tab, setTab] = useState(0);
  const cur = tabs[tab];
  const list = useMemo(() => cur?.episodes.filter((e) => !season || e.season === +season) ?? [], [cur, season]);
  const line = (e: EpisodeInfo) =>
    `${cur!.info.name} - ${e.season === 0 ? `${t("special")} ${e.number}` : `${e.season}x${String(e.number).padStart(2, "0")}`} - ${e.title}`;
  const find = async () => {
    if (!q.trim()) return;
    const r = await app.job(t("search"), () => api.search("episode", q, null, lang));
    if (!r) return;
    if (!r.length) app.toast(t("noResults"));
    else if (r.length === 1) void pick(r[0]!);
    else {
      setSel(0);
      setFound(r);
    }
  };
  const pick = async (c: Candidate) => {
    setFound(null);
    const r = await app.job(t("working"), () => api.episodes(c.id, lang, null));
    if (r) {
      setTabs((x) => [...x, r]);
      setTab(tabs.length);
      setSeason("");
    }
  };
  const text = () => list.map(line).join("\r\n");
  return (
    <div className="flex flex-col h-full gap-5">
      <form
        className="flex justify-center gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          void find();
        }}
      >
        <input
          className="field w-72"
          placeholder={t("searchShow")}
          aria-label={t("searchShow")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
        <select className="field" aria-label={t("season")} value={season} onChange={(e) => setSeason(e.target.value)}>
          <option value="">{t("allSeasons")}</option>
          {[...new Set(cur?.episodes.map((e) => e.season))].map((s) => (
            <option key={s} value={s}>
              {s === 0 ? t("special") : `${t("season")} ${s}`}
            </option>
          ))}
        </select>
        <select className="field" aria-label={t("language")} value={lang} onChange={(e) => setLang(e.target.value)}>
          {LANGS.map(([c, n]) => (
            <option key={c} value={c}>
              {n}
            </option>
          ))}
        </select>
        <button className="btn" disabled={app.busy}>
          <Icon n="find" />
          {t("find")}
        </button>
      </form>
      <Pane legend={t("results")} className="flex-1">
        <div className="flex flex-wrap">
          {tabs.map((x, i) => (
            <span key={i} className={`tab flex gap-2 ${i === tab ? "on" : ""}`}>
              <button
                type="button"
                onClick={() => {
                  setTab(i);
                  setSeason("");
                }}
              >
                {x.info.name}
              </button>
              <button
                type="button"
                aria-label={t("close")}
                onClick={() => {
                  setTabs(tabs.filter((_, k) => k !== i));
                  setTab(Math.max(0, tab - (i <= tab ? 1 : 0)));
                }}
              >
                ✕
              </button>
            </span>
          ))}
        </div>
        <VList
          label={t("episodes")}
          count={list.length}
          empty={t("searchShow")}
          render={(i) => {
            const e = list[i]!;
            return {
              title: e.overview,
              children: (
                <>
                  <span className="truncate">{line(e)}</span>
                  <span className="ml-auto hint">{e.airdate}</span>
                </>
              ),
            };
          }}
        />
        <div className="bar">
          <Btn icon="copy" disabled={!list.length} onClick={() => void copy(text())}>
            {t("copy")}
          </Btn>
          <Btn
            icon="save"
            disabled={!list.length}
            onClick={() => void saveAs(`${cur!.info.name.replace(/[<>:"/\\|?*]/g, "")}.txt`, text())}
          >
            {t("saveAs")}
          </Btn>
        </div>
      </Pane>
      {found && (
        <Dialog
          title="TMDB"
          icon="find"
          width={520}
          height={560}
          onClose={() => setFound(null)}
          footer={
            <>
              <Btn icon="ok" primary onClick={() => void pick(found[sel]!)}>
                {t("select")}
              </Btn>
              <Btn icon="bad" onClick={() => setFound(null)}>
                {t("cancel")}
              </Btn>
            </>
          }
        >
          <VList
            label={t("results")}
            count={found.length}
            height={72}
            onKey={(e) => {
              if (e.key === "ArrowDown") setSel((s) => Math.min(s + 1, found.length - 1));
              if (e.key === "ArrowUp") setSel((s) => Math.max(0, s - 1));
              if (e.key === "Enter") void pick(found[sel]!);
            }}
            render={(i) => {
              const c = found[i]!;
              return {
                className: i === sel ? "sel" : "",
                title: c.overview,
                onMouseDown: () => setSel(i),
                onDoubleClick: () => void pick(c),
                children: (
                  <>
                    <Poster path={c.poster} w={42} />
                    <span className="truncate">
                      <b>{c.name}</b>
                      {c.year && ` (${c.year})`}
                      {c.country.length > 0 && ` · ${c.country.join(", ")}`}
                    </span>
                  </>
                ),
              };
            }}
          />
        </Dialog>
      )}
    </div>
  );
}

export function SubtitlesPanel(p: PanelProps) {
  const t = useT(),
    app = useApp(),
    { settings } = app;
  const [files, setFiles] = useState<MediaFile[]>([]),
    [subs, setSubs] = useState<Record<string, LocalSub[]>>({}),
    [sel, setSel] = useState<Set<number>>(new Set()),
    [res, setRes] = useState<{ video: string | null; list: SubResult[] }>({ video: null, list: [] }),
    [rs, setRs] = useState(-1),
    [q, setQ] = useState(""),
    [lang, setLang] = useState("all"),
    [searched, setSearched] = useState(false);
  const anchor = useRef(-1);
  const langs = lang === "all" ? settings.subLangs : [lang];
  const first = files[[...sel].sort((a, b) => a - b)[0] ?? -1];
  const refresh = async (fs: MediaFile[]) => {
    const r = await api.subExisting(fs.map((f) => f.path)).catch((e) => {
      app.fail(e);
      return null;
    });
    if (r) setSubs((s) => ({ ...s, ...Object.fromEntries(fs.map((f, i) => [f.path, r[i]!])) }));
  };
  const load = async (paths: string[]) => {
    if (!paths.length) return;
    const r = await app.job(t("scanning"), (id) => api.scan(id, paths, settings.recursive));
    if (!r) return;
    const v = r.files.filter((f) => !f.isSubtitle && !files.some((x) => x.path === f.path));
    setFiles([...files, ...v]);
    if (!files.length && v.length) setSel(new Set([0]));
    void refresh(v);
    if (r.errors.length) app.toast(r.errors[0]!, "error");
  };
  useDrop(p, (x) => void load(x));
  const show = (video: string | null, list: SubResult[]) => {
    setRes({ video, list });
    setRs(list.length ? 0 : -1);
    setSearched(true);
  };
  const findFor = async (f: MediaFile) => {
    const r = await app.job(t("search"), () => api.subSearch(f, null, { languages: langs }));
    if (r) show(f.path, r);
  };
  const free = async () => {
    if (!q.trim()) return;
    const m = /^(.*?)\s*S?(\d{1,2})[xE](\d{1,3})\s*$/i.exec(q);
    const r = await app.job(t("search"), () =>
      api.subSearch(
        null,
        null,
        m
          ? { query: m[1]!, isEpisode: true, season: +m[2]!, episode: +m[3]!, languages: langs }
          : { query: q, languages: langs },
      ),
    );
    if (r) show(first?.path ?? null, r);
  };
  const target = res.video ?? first?.path ?? null;
  const download = async (s: SubResult | undefined) => {
    if (!s || !target) return;
    const r = await app.job(t("download"), () => api.subDownload(target, s.fileId, s.language));
    if (r) {
      app.toast(
        `${t("subSaved", { f: baseName(r.path) })} (${r.encoding})${r.remaining != null ? ` · ${t("dlLeft", { n: r.remaining })}` : ""}`,
      );
      void refresh(files.filter((f) => f.path === target));
    }
  };
  /** First preferred language only; files that already have it are left alone. */
  const batch = async () => {
    const want = langs[0]!;
    const todo = (sel.size > 1 ? files.filter((_, i) => sel.has(i)) : files).filter(
      (f) => !subs[f.path]?.some((s) => s.lang?.startsWith(want)),
    );
    if (!todo.length) {
      app.toast(t("e_nothingToDo"));
      return;
    }
    if (!(await app.confirm(t("subtitles"), t("quotaConfirm", { n: todo.length }), t("start")))) return;
    let a = 0,
      b = 0,
      c = 0,
      stop: unknown = null;
    await app.job(t("download"), async (id) => {
      for (const f of todo) {
        if (stopped.current === id) break;
        try {
          const r = (await api.subSearch(f, null, { languages: [want] })).find((s) => s.hashMatch || s.score >= 0.5);
          if (!r) {
            b++;
            continue;
          }
          await api.subDownload(f.path, r.fileId, r.language);
          a++;
        } catch (e) {
          c++;
          const code = (e as { code?: string }).code;
          if (code === "auth" || code === "notConfigured" || code === "api") {
            stop = e;
            break;
          }
        }
      }
    });
    app.toast(t("batchSubs", { a, b, c }), c ? "error" : "info");
    if (stop) app.fail(stop);
    void refresh(todo);
  };
  const stopped = useRef<string>("");
  useEffect(() => {
    const h = (e: Event) => {
      stopped.current = (e as CustomEvent<string>).detail;
    };
    addEventListener("job-cancel", h);
    return () => removeEventListener("job-cancel", h);
  }, []);
  return (
    <div className="flex flex-col h-full gap-5">
      <form
        className="flex justify-center gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          void free();
        }}
      >
        <input
          className="field w-72"
          placeholder={t("searchFree")}
          aria-label={t("searchFree")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
        <select className="field" aria-label={t("language")} value={lang} onChange={(e) => setLang(e.target.value)}>
          <option value="all">{settings.subLangs.map((l) => l.toUpperCase()).join(" + ")}</option>
          <option value="hu">{t("hu")}</option>
          <option value="en">{t("en")}</option>
        </select>
        <button className="btn" disabled={app.busy}>
          <Icon n="find" />
          {t("find")}
        </button>
      </form>
      <div className="flex flex-1 min-h-0 gap-4">
        <Pane legend={t("videos")} className="w-[38%]">
          <VList
            label={t("videos")}
            count={files.length}
            empty={t("dropHint")}
            onKey={(e) => {
              if (e.key === "Delete") {
                setFiles(files.filter((_, i) => !sel.has(i)));
                setSel(new Set());
              }
            }}
            render={(i) => {
              const f = files[i]!,
                s = subs[f.path] ?? [];
              return {
                className: sel.has(i) ? "sel" : "",
                title: [f.path, ...s.map((x) => `${t("existing")}: ${baseName(x.path)} (${x.encoding ?? x.ext})`)].join(
                  "\n",
                ),
                onMouseDown: (e) => {
                  const r = selectIndex(sel, anchor.current, i, e.ctrlKey, e.shiftKey);
                  anchor.current = r.anchor;
                  setSel(r.sel);
                },
                onDoubleClick: () => void findFor(f),
                children: (
                  <>
                    <span className="truncate">{f.stem}</span>
                    <span className="ml-auto flex gap-1">
                      {[...new Set(s.map((x) => x.lang?.slice(0, 2) ?? x.ext))].map((l) => (
                        <span key={l} className="ext !ml-0 !bg-ok">
                          {l}
                        </span>
                      ))}
                    </span>
                  </>
                ),
              };
            }}
          />
          <div className="bar">
            <LoadBtn load={(x) => void load(x)} />
            <Btn
              icon="clear"
              title={t("clear")}
              disabled={!files.length}
              onClick={() => {
                setFiles([]);
                setSel(new Set());
              }}
            />
            <Btn icon="find" disabled={!first || app.busy} onClick={() => void findFor(first!)}>
              {t("findFor")}
            </Btn>
            <Btn icon="fetch" disabled={!files.length || app.busy} onClick={() => void batch()}>
              {t("bestForAll")}
            </Btn>
          </div>
        </Pane>
        <Pane
          legend={
            <>
              {t("results")}
              {target && <span className="hint"> · {baseName(target)}</span>}
            </>
          }
          className="flex-1"
        >
          <VList
            dark
            label={t("results")}
            count={res.list.length}
            height={42}
            empty={searched ? t("noResults") : ""}
            onKey={(e) => {
              if (e.key === "ArrowDown") setRs((x) => Math.min(x + 1, res.list.length - 1));
              if (e.key === "ArrowUp") setRs((x) => Math.max(0, x - 1));
              if (e.key === "Enter") void download(res.list[rs]);
            }}
            render={(i) => {
              const s = res.list[i]!;
              return {
                className: i === rs ? "sel" : "",
                title: s.release || s.fileName,
                onMouseDown: () => setRs(i),
                onDoubleClick: () => void download(s),
                children: (
                  <>
                    <span className="ext !ml-0 uppercase">{s.language}</span>
                    <div className="min-w-0 flex-1">
                      <div className="truncate">{s.release || s.fileName}</div>
                      <div className="truncate hint">
                        {s.title}
                        {s.year && ` (${s.year})`}
                        {s.season != null && ` ${s.season}x${String(s.episode ?? 0).padStart(2, "0")}`}
                        {s.hashMatch && <b className="text-ok"> · {t("hashMatch")}</b>}
                        {s.machineTranslated && <span className="text-warn"> · {t("machine")}</span>}
                        {s.hearingImpaired && ` · ${t("hi")}`}
                      </div>
                    </div>
                    <span className="hint" title={t("downloads")}>
                      ↓ {s.downloads.toLocaleString(settings.ui)}
                    </span>
                  </>
                ),
              };
            }}
          />
          <div className="bar">
            <Btn icon="fetch" disabled={rs < 0 || !target || app.busy} onClick={() => void download(res.list[rs])}>
              {t("download")}
            </Btn>
          </div>
        </Pane>
      </div>
    </div>
  );
}

export function ChecksumPanel(p: PanelProps) {
  const t = useT(),
    app = useApp(),
    saveAs = useSave();
  const [algo, setAlgo] = useState<Algo>("sfv"),
    [rows, setRows] = useState<HashRow[]>([]),
    src = useRef<string[]>([]);
  const compute = async (paths: string[], a = algo) => {
    if (!paths.length) return;
    const r = await app.job(t("checksums"), (id) => api.checksums(id, paths, a));
    if (r) {
      src.current = paths;
      setRows(r);
    }
  };
  const verify = async (path: string) => {
    const r = await app.job(t("verify"), (id) => api.verifyLoad(id, path));
    if (r) {
      src.current = [];
      setAlgo(r[0]);
      setRows(r[1]);
    }
  };
  const load = (x: string[]) =>
    void (x.length === 1 && /\.(sfv|md5|sha1|sha256|sha2)$/i.test(x[0]!) ? verify(x[0]!) : compute(x));
  useDrop(p, load);
  const state = (r: HashRow) =>
    r.error || !r.hash ? "bad" : r.expected && r.expected.toLowerCase() !== r.hash.toLowerCase() ? "bad" : "ok";
  return (
    <Pane legend={t("checksums")} className="h-full">
      <VList
        dark
        label={t("checksums")}
        count={rows.length}
        empty={t("dropHint")}
        render={(i) => {
          const r = rows[i]!;
          return {
            title: r.path,
            children: (
              <>
                <Icon n={state(r)} />
                <span className="truncate flex-1">{r.name}</span>
                <span className={`font-mono text-[12px] truncate max-w-[45%] ${r.error ? "text-bad" : ""}`}>
                  {r.error ?? r.hash}
                  {state(r) === "bad" && r.expected && r.hash && <span className="text-bad"> ≠ {r.expected}</span>}
                </span>
              </>
            ),
          };
        }}
      />
      <div className="bar">
        <LoadBtn load={load} />
        <Btn
          icon="checksums"
          disabled={app.busy}
          onClick={() =>
            void open({ filters: [{ name: "SFV / MD5 / SHA", extensions: ["sfv", "md5", "sha1", "sha256"] }] }).then(
              (x) => x && void verify(x as string),
            )
          }
        >
          {t("verify")}
        </Btn>
        <Btn
          icon="save"
          disabled={!rows.some((r) => r.hash)}
          onClick={async () => {
            const text = await api
              .checksumText(
                algo,
                rows.filter((r) => r.hash).map((r) => [r.name, r.hash!]),
              )
              .catch(app.fail);
            if (text) await saveAs(`checksums.${algo}`, text);
          }}
        >
          {t("saveAs")}
        </Btn>
        <Btn
          icon="clear"
          disabled={!rows.length}
          onClick={() => {
            setRows([]);
            src.current = [];
          }}
        >
          {t("clear")}
        </Btn>
        <span className="w-4" />
        {(["sfv", "md5", "sha1", "sha256"] as const).map((a) => (
          <button
            type="button"
            key={a}
            aria-pressed={a === algo}
            disabled={app.busy}
            className={`pill ${a === algo ? "on" : ""}`}
            onClick={() => {
              setAlgo(a);
              if (src.current.length) void compute(src.current, a);
              else setRows([]);
            }}
          >
            {a.toUpperCase()}
          </button>
        ))}
      </div>
    </Pane>
  );
}

export function FilterPanel(p: PanelProps) {
  const t = useT(),
    app = useApp();
  const [files, setFiles] = useState<MediaFile[]>([]),
    [tab, setTab] = useState<"types" | "dupes" | "media">("types"),
    [grp, setGrp] = useState<string | null>(null),
    [dupes, setDupes] = useState<DupeGroup[] | null>(null),
    [media, setMedia] = useState<Record<string, MediaInfo>>({});
  const load = async (paths: string[]) => {
    if (!paths.length) return;
    const r = await app.job(t("scanning"), (id) => api.scan(id, paths, app.settings.recursive));
    if (r) {
      setFiles((x) => [...x, ...r.files.filter((f) => !x.some((y) => y.path === f.path))]);
      setDupes(null);
    }
  };
  useDrop(p, (x) => void load(x));
  const groups = useMemo(() => {
    const m = new Map<string, MediaFile[]>();
    const add = (k: string, f: MediaFile) => void (m.get(k)?.push(f) ?? m.set(k, [f]));
    for (const f of files) {
      add(f.isSubtitle ? t("subtitle") : t("video"), f);
      if (!f.isSubtitle) add(t(f.parsed.kind), f);
      if (f.parsed.resolution) add(f.parsed.resolution, f);
      add(`*.${f.ext.toLowerCase()}`, f);
    }
    return [...m];
  }, [files, t]);
  const shown = grp ? (groups.find((g) => g[0] === grp)?.[1] ?? files) : files;
  const videos = files.filter((f) => !f.isSubtitle);
  const flat = useMemo(
    () =>
      dupes?.flatMap((g, i) => [
        { g, i, path: null as string | null },
        ...g.paths.map((path) => ({ g, i, path: path as string | null })),
      ]) ?? [],
    [dupes],
  );
  const read = async () => {
    const r = await app.job(t("probing"), (id) =>
      api.probe(
        id,
        videos.map((f) => f.path),
      ),
    );
    if (!r) return;
    const out: Record<string, MediaInfo> = {};
    await Promise.all(
      videos.map(async (f) => {
        const m = await api.mediaInfo(f.path).catch(() => null);
        if (m) out[f.path] = m;
      }),
    );
    setMedia(out);
    if (r.errors.length) app.toast(r.errors.slice(0, 2).join("\n"), "error");
  };
  const reveal = (x: string) => void api.reveal(x).catch(app.fail);
  return (
    <div className="flex h-full gap-4">
      <Pane legend={`${t("originalFiles")} · ${files.length}`} className="w-[34%]">
        <VList
          label={t("originalFiles")}
          count={shown.length}
          empty={t("dropHint")}
          render={(i) => {
            const f = shown[i]!;
            return {
              title: f.path,
              onDoubleClick: () => reveal(f.path),
              children: (
                <>
                  <span className="truncate">{f.stem}</span>
                  <span className="ext">{f.ext.toLowerCase()}</span>
                </>
              ),
            };
          }}
        />
        <div className="bar">
          <LoadBtn load={(x) => void load(x)} />
          <Btn
            icon="clear"
            disabled={!files.length}
            onClick={() => {
              setFiles([]);
              setDupes(null);
              setMedia({});
              setGrp(null);
            }}
          >
            {t("clear")}
          </Btn>
        </div>
      </Pane>
      <div className="flex-1 min-w-0 flex flex-col">
        <div className="flex">
          {(["types", "dupes", "media"] as const).map((x) => (
            <button type="button" key={x} className={`tab ${tab === x ? "on" : ""}`} onClick={() => setTab(x)}>
              {t(x === "types" ? "types" : x === "dupes" ? "duplicates" : "mediaInfo")}
            </button>
          ))}
        </div>
        {tab === "types" && (
          <div className="well dark">
            {groups.map(([k, f]) => (
              <button
                type="button"
                key={k}
                className={`flex gap-2 w-full px-3 py-1 text-left ${grp === k ? "bg-sel text-white" : ""}`}
                onClick={() => setGrp(grp === k ? null : k)}
              >
                <Icon n="folder" />
                {k}{" "}
                <span className="opacity-70">
                  ({f.length} {t("filesWord")}, {fmtSize(f.reduce((a, b) => a + b.size, 0))})
                </span>
              </button>
            ))}
          </div>
        )}
        {tab === "dupes" && (
          <>
            <VList
              dark
              label={t("duplicates")}
              count={flat.length}
              empty={dupes ? t("noDupes") : ""}
              render={(i) => {
                const r = flat[i]!;
                return r.path
                  ? {
                      title: r.path,
                      onDoubleClick: () => reveal(r.path!),
                      children: (
                        <>
                          <Icon n="file" />
                          <span className="truncate">{baseName(r.path)}</span>
                          <span className="hint truncate">{dirName(r.path)}</span>
                        </>
                      ),
                    }
                  : {
                      className: "font-semibold",
                      children: (
                        <>
                          <Icon n="copy" />
                          {t("copies", { n: r.g.paths.length })} · {fmtSize(r.g.size)}
                        </>
                      ),
                    };
              }}
            />
            <div className="bar">
              <Btn
                icon="find"
                disabled={files.length < 2 || app.busy}
                onClick={async () => {
                  const r = await app.job(t("findDupes"), (id) =>
                    api.duplicates(
                      id,
                      files.map((f) => [f.path, f.size]),
                    ),
                  );
                  if (r) {
                    setDupes(r[0]);
                    if (r[1].length) app.toast(r[1][0]!, "error");
                  }
                }}
              >
                {t("findDupes")}
              </Btn>
              {!!dupes?.length && (
                <span className="hint">
                  {t("dupeSummary", {
                    n: dupes.length,
                    s: fmtSize(dupes.reduce((a, g) => a + g.size * (g.paths.length - 1), 0)),
                  })}
                </span>
              )}
            </div>
          </>
        )}
        {tab === "media" && (
          <>
            <div className="well dark">
              <table className="grid-t">
                <thead>
                  <tr>
                    {[
                      t("file"),
                      t("resolution"),
                      t("videoCodec"),
                      t("audioCodec"),
                      t("audioLangs"),
                      t("subLangs"),
                      t("duration"),
                      t("size"),
                    ].map((h) => (
                      <th key={h}>{h}</th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {videos.slice(0, 1000).map((f) => {
                    const m = media[f.path];
                    return (
                      <tr key={f.path} title={f.path}>
                        <td>{f.stem}</td>
                        <td>{m?.width ? `${m.width}×${m.height}` : ""}</td>
                        <td>{m?.videoCodec}</td>
                        <td>{m?.audioCodec}</td>
                        <td>{m?.audioLanguages.join(", ")}</td>
                        <td>{m?.subtitleLanguages.join(", ")}</td>
                        <td>{m?.duration != null && fmtDuration(m.duration)}</td>
                        <td>{fmtSize(f.size)}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <div className="bar">
              <Btn icon="info" disabled={!videos.length || app.busy} onClick={() => void read()}>
                {t("readInfo")}
              </Btn>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

export function ListPanel(_: PanelProps) {
  const t = useT(),
    copy = useCopy(),
    saveAs = useSave();
  const [f, setF] = useState("Lista - {i.pad(2)}"),
    [a, setA] = useState(1),
    [b, setB] = useState(24),
    [out, setOut] = useState<string[]>([]),
    [err, setErr] = useState("");
  useEffect(() => {
    let on = true;
    const h = setTimeout(
      () =>
        api.listRender(f, a, b).then(
          (r) => {
            if (on) {
              setOut(r);
              setErr("");
            }
          },
          (e: Error) => on && setErr(e.message),
        ),
      80,
    );
    return () => {
      on = false;
      clearTimeout(h);
    };
  }, [f, a, b]);
  return (
    <div className="flex flex-col h-full gap-5">
      <div className="flex gap-3 items-center">
        <input
          className="field font-mono flex-1"
          aria-label={t("format")}
          spellCheck={false}
          value={f}
          onChange={(e) => setF(e.target.value)}
        />
        <label>
          {t("from")}{" "}
          <input
            type="number"
            min={0}
            className="field w-20"
            value={a}
            onChange={(e) => setA(Math.max(0, +e.target.value))}
          />
        </label>
        <label>
          {t("to")}{" "}
          <input
            type="number"
            min={0}
            className="field w-20"
            value={b}
            onChange={(e) => setB(Math.max(0, +e.target.value))}
          />
        </label>
      </div>
      {err && <p className="text-bad -my-3">{err}</p>}
      <Pane legend={t("sequence")} className="flex-1">
        <VList label={t("sequence")} count={out.length} render={(i) => ({ children: out[i] })} />
        <div className="bar">
          <Btn icon="copy" disabled={!out.length} onClick={() => void copy(out.join("\r\n"))}>
            {t("copy")}
          </Btn>
          <Btn icon="save" disabled={!out.length} onClick={() => void saveAs("lista.txt", out.join("\r\n"))}>
            {t("saveAs")}
          </Btn>
        </div>
      </Pane>
    </div>
  );
}
