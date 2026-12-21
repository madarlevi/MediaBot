import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { useApp } from "./app-context";
import { useT, type Key } from "./i18n";
import { baseName, dirName, epLabel, LANGS, parseEpisodes, type Row } from "./logic";
import type { BatchRow, Candidate, Kind, MatchInfo, MediaFile, OpRow, Preset, Report } from "./types";
import { Btn, Check, Dialog, Icon, Label, Pane, Poster, VList } from "./ui";

/** Choose the right TMDB entry: used for ambiguous results and for manual correction. */
export function MatchDialog({
  files,
  kind: k0,
  query: q0,
  initial,
  manual,
  more,
  onPick,
  onSkip,
  onSkipAll,
}: {
  files: MediaFile[];
  kind: Kind;
  query: string;
  initial: Candidate[];
  manual?: boolean;
  more?: number;
  onPick: (c: { id: number; kind: Kind; season: number | null; episodes: number[]; remember: boolean }) => void;
  onSkip: () => void;
  onSkipAll?: () => void;
}) {
  const t = useT(),
    app = useApp();
  const p = files[0]!.parsed;
  const [kind, setKind] = useState(k0),
    [q, setQ] = useState(q0),
    [list, setList] = useState(initial),
    [sel, setSel] = useState(0),
    [busy, setBusy] = useState(false),
    [searched, setSearched] = useState(initial.length > 0);
  const [remember, setRemember] = useState(app.settings.remember),
    [season, setSeason] = useState(String(p.season ?? 1)),
    [eps, setEps] = useState(p.episodes.join(","));
  const seq = useRef(0);
  const run = useCallback(
    async (query: string, kd: Kind) => {
      if (!query.trim()) return;
      const n = ++seq.current;
      setBusy(true);
      const m = /^(.*?)\s*\((\d{4})\)\s*$/.exec(query);
      try {
        const r = await api.search(kd, m ? m[1]! : query, m ? +m[2]! : null, app.settings.metaLang);
        if (n === seq.current) {
          setList(r);
          setSel(0);
          setSearched(true);
        }
      } catch (e) {
        app.fail(e);
      } finally {
        if (n === seq.current) setBusy(false);
      }
    },
    [app],
  );
  // manual correction opens with a search already done
  useEffect(() => {
    if (manual && !initial.length) void run(q0, k0);
  }, []); // eslint-disable-line
  const single = files.length === 1;
  const okEps = kind === "movie" || !single || !!p.airdate || parseEpisodes(eps).length > 0;
  const pick = (i: number) => {
    const c = list[i];
    if (c && okEps) onPick({ id: c.id, kind, season: +season || 0, episodes: parseEpisodes(eps), remember });
  };
  return (
    <Dialog
      title="TMDB"
      icon="find"
      width={620}
      height={640}
      onClose={onSkip}
      footer={
        <>
          <Check on={remember} set={setRemember}>
            {t("remember")}
          </Check>
          <span className="flex-1" />
          <Btn icon="ok" primary disabled={!list[sel] || !okEps} onClick={() => pick(sel)}>
            {t("select")}
          </Btn>
          <Btn icon="bad" onClick={onSkip}>
            {t(manual ? "cancel" : "skip")}
          </Btn>
          {!!more && onSkipAll && (
            <Btn onClick={onSkipAll}>
              {t("skipAll")} ({more + 1})
            </Btn>
          )}
        </>
      }
    >
      <div className="mb-2">
        {!manual && t("unableIdentify")}
        <ul>
          {files.slice(0, 4).map((f) => (
            <li key={f.path} title={f.path}>
              • {f.stem}
              <span className="hint">.{f.ext}</span>
            </li>
          ))}
          {files.length > 4 && <li>… +{files.length - 4}</li>}
        </ul>
      </div>
      <form
        className="flex gap-2 mb-2"
        onSubmit={(e) => {
          e.preventDefault();
          void run(q, kind);
        }}
      >
        <select
          className="field"
          aria-label={t("mode")}
          value={kind}
          onChange={(e) => {
            const x = e.target.value as Kind;
            setKind(x);
            void run(q, x);
          }}
        >
          <option value="movie">{t("movie")}</option>
          <option value="episode">{t("episode")}</option>
        </select>
        <input className="field flex-1" aria-label={t("title")} value={q} onChange={(e) => setQ(e.target.value)} />
        <button className="btn">
          <Icon n={busy ? "busy" : "find"} spin={busy} />
          {t("search")}
        </button>
      </form>
      {kind === "episode" && single && !p.airdate && (
        <div className="flex gap-3 mb-2 items-center">
          <label>
            {t("season")} <input className="field w-14" value={season} onChange={(e) => setSeason(e.target.value)} />
          </label>
          <label>
            {t("episodeNo")}{" "}
            <input
              className="field w-24"
              value={eps}
              onChange={(e) => setEps(e.target.value)}
              placeholder="1,2 / 1-3"
            />
          </label>
        </div>
      )}
      <div className="mb-1">
        {t("bestMatchFor")} <b>{q}</b>
      </div>
      <VList
        label={t("results")}
        count={list.length}
        height={72}
        empty={!busy && searched ? t("noResults") : ""}
        onKey={(e) => {
          if (e.key === "ArrowDown") setSel((s) => Math.min(s + 1, list.length - 1));
          if (e.key === "ArrowUp") setSel((s) => Math.max(s - 1, 0));
          if (e.key === "Enter") pick(sel);
        }}
        render={(i) => {
          const c = list[i]!;
          return {
            className: i === sel ? "sel" : "",
            title: c.overview,
            onMouseDown: () => setSel(i),
            onDoubleClick: () => pick(i),
            children: (
              <>
                <Poster path={c.poster} w={42} />
                <div className="min-w-0">
                  <div className="truncate">
                    <b>{c.name}</b>
                    {c.year && ` (${c.year})`}
                    {c.country.length > 0 && <span className="opacity-70"> · {c.country.join(", ")}</span>}
                  </div>
                  {c.originalName !== c.name && <div className="truncate opacity-80">{c.originalName}</div>}
                  <div className="truncate opacity-60">{c.overview}</div>
                </div>
              </>
            ),
          };
        }}
      />
    </Dialog>
  );
}

const EX: Record<Kind, string[]> = {
  movie: [
    "{n} ({y})",
    "{n} ({y})/{n} ({y})",
    "{n.space('.')}.{y}<.{source}><.{vf}>",
    "{n.ascii().space('.')}.{y}",
    "{genre}/{n} ({y})< [{certification}, {rating}]>",
    "{n.first()}/{n.sort()} ({y})",
    "Movies/{n} ({y}) {{tmdb-{tmdbid}}}/{n} ({y})",
  ],
  episode: [
    "{n} - {s00e00}< - {t}>",
    "{n} - {sxe}< - {t}>< [{vf}]>",
    "{n}/Season {s.pad(2)}/{n} - {s00e00}< - {t}>",
    "{n}/{s}. évad/{n} - {s00e00}< - {t}>",
    "{n.ascii().space('.')}.{s00e00}.{y}",
    "{n} [{airdate}] {t}",
  ],
};
const VARS: [string, string, string][] = [
  ["n", "cím", "title"],
  ["original", "eredeti cím", "original title"],
  ["y", "év", "year"],
  ["t", "epizódcím", "episode title"],
  ["s00e00", "S01E02", "S01E02"],
  ["sxe", "1x02", "1x02"],
  ["s", "évad", "season"],
  ["e", "epizód", "episode"],
  ["airdate", "adás napja", "air date"],
  ["genre", "műfaj", "genre"],
  ["director", "rendező", "director"],
  ["rating", "értékelés", "rating"],
  ["certification", "korhatár", "certification"],
  ["runtime", "játékidő", "runtime"],
  ["vf", "1080p", "1080p"],
  ["vc", "x264", "x264"],
  ["ac", "AC3", "AC3"],
  ["source", "BluRay", "BluRay"],
  ["group", "kiadócsoport", "release group"],
  ["resolution", "1920x1080", "1920x1080"],
  ["fn", "eredeti fájlnév", "original file name"],
  ["folder", "forrásmappa", "source folder"],
  ["tmdbid", "TMDB ID", "TMDB ID"],
  ["imdbid", "IMDb ID", "IMDb ID"],
  ["lang", "felirat nyelve", "subtitle language"],
];
const usePreview = (fmt: string, kind: Kind, row: Row | null) => {
  const [r, setR] = useState<{ ok: boolean; text: string }>({ ok: true, text: "" });
  useEffect(() => {
    let live = true;
    const h = setTimeout(
      () =>
        api.formatCheck(fmt, kind, row?.file ?? null, row?.info ?? null).then(
          (text) => live && setR({ ok: true, text }),
          (e: Error) => live && setR({ ok: false, text: e.message }),
        ),
      80,
    );
    return () => {
      live = false;
      clearTimeout(h);
    };
  }, [fmt, kind, row]);
  return r;
};
function Example({ f, kind, row, use }: { f: string; kind: Kind; row: Row | null; use: () => void }) {
  const r = usePreview(f, kind, row);
  return (
    <button
      type="button"
      className="grid grid-cols-[1fr_1fr] gap-3 w-full text-left px-2 py-1 hover:bg-white/5"
      onClick={use}
    >
      <code className="font-mono text-link truncate">{f}</code>
      <span className="truncate">… {r.text}</span>
    </button>
  );
}
export function FormatDialog({
  kind: k0,
  row,
  onClose,
  value,
  onSave,
}: {
  kind: Kind;
  row: Row | null;
  onClose: () => void;
  value?: string;
  onSave?: (f: string) => void;
}) {
  const t = useT(),
    { settings, update } = useApp();
  const [kind, setKind] = useState(k0);
  const [f, setF] = useState({ movie: value ?? settings.movieFormat, episode: value ?? settings.tvFormat });
  const r = usePreview(f[kind], kind, row);
  const inp = useRef<HTMLInputElement>(null);
  const insert = (v: string) => {
    const el = inp.current!;
    const [a, b] = [el.selectionStart ?? 0, el.selectionEnd ?? 0];
    const s = f[kind];
    setF({ ...f, [kind]: `${s.slice(0, a)}{${v}}${s.slice(b)}` });
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(a + v.length + 2, a + v.length + 2);
    });
  };
  return (
    <Dialog
      title={t(kind === "movie" ? "movieFormat" : "tvFormat")}
      icon="edit"
      width={820}
      onClose={onClose}
      footer={
        <>
          {!onSave && (
            <div className="flex gap-1 flex-1">
              {(["movie", "episode"] as const).map((k) => (
                <button
                  type="button"
                  key={k}
                  className={`tab !border-b ${k === kind ? "on" : ""}`}
                  onClick={() => setKind(k)}
                >
                  {t(k)}
                </button>
              ))}
            </div>
          )}
          <Btn icon="bad" onClick={onClose}>
            {t("cancel")}
          </Btn>
          <Btn
            icon="ok"
            primary
            disabled={!r.ok}
            onClick={() => {
              if (onSave) onSave(f[kind]);
              else update({ movieFormat: f.movie, tvFormat: f.episode });
              onClose();
            }}
          >
            {t("useFormat")}
          </Btn>
        </>
      }
    >
      <div
        className={`bg-deep border border-line px-3 py-2 mb-3 min-h-9 break-all ${r.ok ? "" : "text-bad"}`}
        role="status"
      >
        {r.text}
      </div>
      <input
        ref={inp}
        data-autofocus
        className="field font-mono !text-[14px] !py-2 w-full mb-2"
        aria-label={t("format")}
        spellCheck={false}
        value={f[kind]}
        onChange={(e) => setF({ ...f, [kind]: e.target.value })}
      />
      <p className="hint mb-3">
        {t("syntaxHelp")}
        <br />
        <code className="font-mono">
          .space('.') .ascii() .upper() .lower() .pad(2) .replace('a','b') .colon(' - ') .truncate(40) .default('x')
          .sort() .first()
        </code>
      </p>
      <div className="mb-1">{t("examples")}</div>
      <div className="bg-deep border border-line mb-3">
        {EX[kind].map((x) => (
          <Example key={kind + x} f={x} kind={kind} row={row} use={() => setF({ ...f, [kind]: x })} />
        ))}
      </div>
      <div className="mb-1">{t("variables")}</div>
      <div className="flex flex-wrap gap-1">
        {VARS.map(([v, h, e]) => (
          <button
            type="button"
            key={v}
            className="btn !min-h-0 !py-0.5"
            onClick={() => insert(v)}
            title={settings.ui === "hu" ? h : e}
          >
            <code className="font-mono text-link">{`{${v}}`}</code>
            <span className="hint text-[11px]">{settings.ui === "hu" ? h : e}</span>
          </button>
        ))}
      </div>
    </Dialog>
  );
}

const Reason = ({ r }: { r: string | null }) => {
  const t = useT();
  const k = `r_${r}` as Key;
  return <>{k in REASONS ? t(k) : r}</>;
};
export const REASONS: Partial<Record<Key, 1>> = {
  r_duplicateTarget: 1,
  r_targetExists: 1,
  r_cycle: 1,
  r_missingSource: 1,
  r_unreadableSource: 1,
  r_notAFile: 1,
  r_duplicateSource: 1,
  r_badTarget: 1,
  r_nameTooLong: 1,
};
export const ReasonText = Reason;

/** The single gate before any file is touched. */
export function ExecuteDialog({
  ready,
  bad,
  unchanged,
  excluded,
  onGo,
  onClose,
}: {
  ready: Row[];
  bad: Row[];
  unchanged: number;
  excluded: number;
  onGo: (skip: boolean) => void;
  onClose: () => void;
}) {
  const t = useT(),
    { settings } = useApp();
  return (
    <Dialog
      title={t(bad.length ? "conflicts" : "confirmTitle")}
      icon={bad.length ? "warn" : "go"}
      width={760}
      height={Math.min(620, 250 + (ready.length + bad.length) * 24)}
      onClose={onClose}
      footer={
        <>
          <Btn icon="bad" onClick={onClose}>
            {t("cancel")}
          </Btn>
          <Btn icon="ok" primary disabled={!ready.length} onClick={() => onGo(bad.length > 0)}>
            {t(bad.length ? "skipConflicts" : "start")}
            {` (${ready.length})`}
          </Btn>
        </>
      }
    >
      {bad.length > 0 && (
        <>
          <p className="mb-1">{t("conflictsBody", { n: bad.length })}</p>
          <VList
            dark
            label={t("conflicts")}
            count={bad.length}
            height={40}
            render={(i) => {
              const r = bad[i]!;
              return {
                title: r.preview!.target ?? "",
                children: (
                  <>
                    <Icon n="warn" />
                    <div className="min-w-0">
                      <div className="truncate">
                        {baseName(r.file.path)} → {r.preview!.target ? baseName(r.preview!.target) : "?"}
                      </div>
                      <div className="hint truncate">
                        <Reason r={r.preview!.reason} />
                      </div>
                    </div>
                  </>
                ),
              };
            }}
          />
        </>
      )}
      <p className="my-2">
        <b>{t("confirmBody", { action: t(`act_${settings.action}`), n: ready.length })}</b>
        {unchanged > 0 && ` · ${t("confirmUnchanged", { n: unchanged })}`}
        {excluded > 0 && ` · ${t("confirmExcluded", { n: excluded })}`}
      </p>
      <VList
        dark
        label={t("newNames")}
        count={ready.length}
        height={40}
        render={(i) => {
          const r = ready[i]!;
          return {
            title: `${r.file.path}\n→ ${r.preview!.target}`,
            children: (
              <div className="min-w-0">
                <div className="truncate hint">{baseName(r.file.path)}</div>
                <div className="truncate">
                  → {settings.action === "rename" ? baseName(r.preview!.target!) : r.preview!.target}
                </div>
              </div>
            ),
          };
        }}
      />
    </Dialog>
  );
}
const OpTable = ({ ops }: { ops: OpRow[] }) => {
  const t = useT();
  return (
    <VList
      dark
      label={t("elements")}
      count={ops.length}
      height={40}
      render={(i) => {
        const o = ops[i]!;
        return {
          title: `${o.source}\n→ ${o.target}${o.error ? `\n${o.error}` : ""}`,
          children: (
            <>
              <Icon
                n={
                  o.status === "done"
                    ? "ok"
                    : o.status === "failed"
                      ? "bad"
                      : o.status === "undone"
                        ? "history"
                        : "warn"
                }
              />
              <div className="min-w-0 flex-1">
                <div className="truncate">
                  {baseName(o.source)} → {baseName(o.target)}
                </div>
                <div className={`truncate ${o.error ? "text-warn" : "hint"}`}>{o.error ?? dirName(o.target)}</div>
              </div>
              <span className="hint">{t(`s_${o.status}` as Key)}</span>
            </>
          ),
        };
      }}
    />
  );
};
export const ReportDialog = ({ report, onClose }: { report: Report; onClose: () => void }) => {
  const t = useT();
  return (
    <Dialog
      title={t("resultTitle")}
      icon="info"
      width={760}
      height={520}
      onClose={onClose}
      footer={
        <Btn icon="ok" primary onClick={onClose}>
          {t("close")}
        </Btn>
      }
    >
      <p className="mb-2">{t("resultLine", { done: report.done, failed: report.failed, skipped: report.skipped })}</p>
      <OpTable ops={[...report.ops].sort((a, b) => Number(b.status === "failed") - Number(a.status === "failed"))} />
    </Dialog>
  );
};

export function HistoryDialog({ onClose }: { onClose: () => void }) {
  const t = useT(),
    app = useApp();
  const [all, setAll] = useState<BatchRow[]>([]),
    [sel, setSel] = useState<number | null>(null),
    [ops, setOps] = useState<OpRow[]>([]),
    [q, setQ] = useState("");
  const load = useCallback(
    () =>
      api
        .history()
        .then((b) => {
          setAll(b);
          setSel((s) => s ?? b[0]?.id ?? null);
        })
        .catch(app.fail),
    [app],
  );
  useEffect(() => {
    void load();
  }, []); // eslint-disable-line
  useEffect(() => {
    if (sel != null) api.historyOps(sel).then(setOps).catch(app.fail);
  }, [sel, all]); // eslint-disable-line
  const list = all.filter((b) => `${b.id} ${b.folder} ${b.created}`.toLowerCase().includes(q.toLowerCase()));
  const cur = all.find((b) => b.id === sel);
  const undo = async () => {
    if (!cur || !(await app.confirm(t("undo"), t("undoConfirm", { n: cur.done }), t("undo")))) return;
    const r = await app.job(t("working"), (id) => api.undo(id, cur.id));
    if (r) {
      const n = r.ops.filter((o) => o.status === "undone").length;
      app.toast(
        t("undoneToast", { n }) + (r.status === "partiallyUndone" ? ` · ${t("s_partiallyUndone")}` : ""),
        r.status === "undone" ? "info" : "error",
      );
    }
    void load();
  };
  return (
    <Dialog
      title={t("history")}
      icon="history"
      width={780}
      height={660}
      onClose={onClose}
      footer={
        <>
          <Btn icon="clear" disabled={!cur?.done || app.busy} onClick={undo}>
            {t("undo")}
          </Btn>
          <Btn icon="ok" primary onClick={onClose}>
            {t("close")}
          </Btn>
        </>
      }
    >
      <div className="flex items-center mb-4">
        <span className="flex-1">{t("histSummary", { n: all.reduce((a, b) => a + b.done, 0), b: all.length })}</span>
        <input
          className="field"
          placeholder={t("search")}
          aria-label={t("search")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
      </div>
      <Pane legend={t("sequences")} className="h-52 flex-none mb-5">
        <VList
          dark
          label={t("sequences")}
          count={list.length}
          render={(i) => {
            const b = list[i]!;
            return {
              className: b.id === sel ? "sel" : "",
              onMouseDown: () => setSel(b.id),
              children: (
                <>
                  <span className="w-10 text-right">{b.id}</span>
                  <span className="flex-1 truncate">{b.folder}</span>
                  <span className="w-20">{t(`act_${b.action}`)}</span>
                  <span className="w-16 text-right">
                    {b.done}/{b.total}
                  </span>
                  <span className="w-32 truncate">{t(`s_${b.status}` as Key)}</span>
                  <span className="w-36">{new Date(b.created).toLocaleString(app.settings.ui)}</span>
                </>
              ),
            };
          }}
        />
      </Pane>
      <Pane legend={t("elements")} className="flex-1">
        <OpTable ops={ops} />
      </Pane>
    </Dialog>
  );
}

export function PresetDialog({ onClose }: { onClose: () => void }) {
  const t = useT(),
    { settings, update } = useApp();
  const [list, setList] = useState<Preset[]>(settings.presets),
    [i, setI] = useState(0),
    [fmt, setFmt] = useState(false);
  const p = list[i];
  const set = (x: Partial<Preset>) => setList(list.map((o, k) => (k === i ? { ...o, ...x } : o)));
  return (
    <>
      <Dialog
        title={t("editPresets")}
        icon="preset"
        width={760}
        height={460}
        onClose={onClose}
        footer={
          <>
            <Btn icon="bad" onClick={onClose}>
              {t("cancel")}
            </Btn>
            <Btn
              icon="ok"
              primary
              onClick={() => {
                update({ presets: list.filter((x) => x.name.trim() && x.format.trim()) });
                onClose();
              }}
            >
              {t("save")}
            </Btn>
          </>
        }
      >
        <div className="flex gap-4 flex-1 min-h-0">
          <div className="w-56 flex flex-col gap-2">
            <div className="well dark">
              {list.map((x, k) => (
                <button
                  type="button"
                  key={k}
                  className={`block w-full text-left px-2 py-1 truncate ${k === i ? "bg-sel text-white" : ""}`}
                  onClick={() => setI(k)}
                >
                  {x.name || "…"}
                </button>
              ))}
            </div>
            <Btn
              onClick={() => {
                setList([
                  ...list,
                  {
                    name: t("newPreset"),
                    mode: "auto",
                    format: "{n}",
                    action: "rename",
                    dest: "",
                    lang: settings.metaLang,
                  },
                ]);
                setI(list.length);
              }}
            >
              {t("newPreset")}
            </Btn>
            <Btn
              icon="remove"
              disabled={!p}
              onClick={() => {
                setList(list.filter((_, k) => k !== i));
                setI(Math.max(0, i - 1));
              }}
            >
              {t("deletePreset")}
            </Btn>
          </div>
          {p && (
            <div className="flex-1 min-w-0">
              <Label text={t("name")}>
                <input className="field" value={p.name} onChange={(e) => set({ name: e.target.value })} />
              </Label>
              <Label text={t("format")}>
                <span className="flex gap-2">
                  <input
                    className="field font-mono flex-1"
                    value={p.format}
                    onChange={(e) => set({ format: e.target.value })}
                  />
                  <Btn icon="edit" title={t("editFormat")} onClick={() => setFmt(true)} />
                </span>
              </Label>
              <div className="grid grid-cols-3 gap-3">
                <Label text={t("mode")}>
                  <select
                    className="field"
                    value={p.mode}
                    onChange={(e) => set({ mode: e.target.value as Preset["mode"] })}
                  >
                    <option value="auto">{t("automatic")}</option>
                    <option value="movie">{t("movie")}</option>
                    <option value="episode">{t("episode")}</option>
                  </select>
                </Label>
                <Label text={t("defaultAction")}>
                  <select
                    className="field"
                    value={p.action}
                    onChange={(e) => set({ action: e.target.value as Preset["action"] })}
                  >
                    {(["rename", "move", "copy", "hardlink"] as const).map((a) => (
                      <option key={a} value={a}>
                        {t(`act_${a}`)}
                      </option>
                    ))}
                  </select>
                </Label>
                <Label text={t("language")}>
                  <select className="field" value={p.lang} onChange={(e) => set({ lang: e.target.value })}>
                    {LANGS.map(([c, n]) => (
                      <option key={c} value={c}>
                        {n}
                      </option>
                    ))}
                  </select>
                </Label>
              </div>
              <Label text={t("destination")} hint={t("destHint")}>
                <input className="field" value={p.dest} onChange={(e) => set({ dest: e.target.value })} />
              </Label>
            </div>
          )}
        </div>
      </Dialog>
      {fmt && p && (
        <FormatDialog
          kind={p.mode === "episode" ? "episode" : "movie"}
          row={null}
          value={p.format}
          onSave={(format) => set({ format })}
          onClose={() => setFmt(false)}
        />
      )}
    </>
  );
}
export function NameDialog({
  value,
  onSave,
  onClose,
}: {
  value: string;
  onSave: (v: string) => void;
  onClose: () => void;
}) {
  const t = useT();
  const [v, setV] = useState(value);
  return (
    <Dialog
      title={t("editName")}
      icon="edit"
      width={620}
      onClose={onClose}
      footer={
        <>
          <Btn icon="bad" onClick={onClose}>
            {t("cancel")}
          </Btn>
          <Btn icon="ok" primary disabled={!v.trim()} onClick={() => onSave(v)}>
            {t("ok")}
          </Btn>
        </>
      }
    >
      <input
        className="field w-full"
        aria-label={t("newName")}
        value={v}
        onChange={(e) => setV(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && v.trim()) onSave(v);
        }}
      />
    </Dialog>
  );
}
export function useInfoLines(i: MatchInfo | null): [string, string][] {
  const t = useT();
  return useMemo(() => {
    if (!i) return [];
    const l: [string, string | null | undefined][] = [
      [t("originalTitle"), i.originalName !== i.name ? i.originalName : null],
      [t(i.kind === "movie" ? "director" : "creator"), i.director],
      [t("genres"), i.genres.join(", ")],
      [t("rating"), i.rating ? i.rating.toFixed(1) : null],
      [t("certification"), i.certification],
      [t("runtime"), i.runtime ? `${i.runtime} min` : null],
      [t("firstAired"), i.episodes[0]?.airdate],
      ["TMDB / IMDb", `${i.tmdbId}${i.imdbId ? ` / ${i.imdbId}` : ""}`],
    ];
    return l.filter((x): x is [string, string] => !!x[1]);
  }, [i, t]);
}
export { epLabel };
