import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "./api";
import { useApp } from "./app-context";
import {
  epLabel,
  ExecuteDialog,
  FormatDialog,
  HistoryDialog,
  MatchDialog,
  NameDialog,
  PresetDialog,
  ReasonText,
  ReportDialog,
  useInfoLines,
} from "./dialogs";
import { useT } from "./i18n";
import {
  addFiles,
  ambiguousGroups,
  applyResults,
  baseName,
  fmtDuration,
  fmtSize,
  selectIndex,
  summarize,
  usesProbe,
  type Group,
  type Row,
} from "./logic";
import type { Action, Kind, MediaInfo, Preset, Report } from "./types";
import { Btn, Icon, menuAt, Pane, Poster, VList, type MenuItem } from "./ui";

export async function pickPaths(directory: boolean, title: string): Promise<string[]> {
  const r = await open({ directory, multiple: true, title });
  return r == null ? [] : Array.isArray(r) ? r : [r];
}
type Dlg =
  | { d: "format"; kind: Kind }
  | { d: "history" }
  | { d: "presets" }
  | { d: "exec" }
  | { d: "report"; report: Report }
  | { d: "name"; i: number }
  | { d: "manual"; rows: Row[] }
  | null;

export function RenamePanel({ active, dropped }: { active: boolean; dropped: { paths: string[] } | null }) {
  const t = useT(),
    app = useApp(),
    { settings, update, job, fail, toast, busy } = app;
  const [rows, setRows] = useState<Row[]>([]),
    [sel, setSel] = useState<Set<number>>(new Set()),
    [insp, setInsp] = useState(false),
    [dlg, setDlg] = useState<Dlg>(null),
    [queue, setQueue] = useState<Group[]>([]);
  const anchor = useRef(-1),
    left = useRef<HTMLDivElement>(null),
    right = useRef<HTMLDivElement>(null),
    live = useRef(rows);
  live.current = rows;
  const picked = useMemo(() => [...sel].filter((i) => i < rows.length).sort((a, b) => a - b), [sel, rows.length]);
  const cur = rows[picked[0] ?? -1] ?? null;
  const sync = (o: React.RefObject<HTMLDivElement | null>) => (top: number) => {
    if (o.current && Math.abs(o.current.scrollTop - top) > 1) o.current.scrollTop = top;
  };

  const load = useCallback(
    async (paths: string[]) => {
      if (!paths.length) return;
      const r = await job(t("scanning"), (id) => api.scan(id, paths, settings.recursive));
      if (!r) return;
      setRows((x) => addFiles(x, r.files));
      if (r.errors.length) toast(r.errors.slice(0, 3).join("\n"), "error");
    },
    [job, settings.recursive, t, toast],
  );
  useEffect(() => {
    if (dropped && active) void load(dropped.paths);
  }, [dropped]); // eslint-disable-line

  // New names are always computed by the backend from the current matches, format and action.
  // The input list keeps its identity while only previews, checks or selection change.
  const prevInputs = useRef<{ file: Row["file"]; info: Row["info"]; overrideName: string | null }[]>([]);
  const inputs = useMemo(() => {
    const p = prevInputs.current;
    if (
      p.length === rows.length &&
      rows.every((r, i) => p[i]!.file === r.file && p[i]!.info === r.info && p[i]!.overrideName === r.override)
    )
      return p;
    return (prevInputs.current = rows.map((r) => ({ file: r.file, info: r.info, overrideName: r.override })));
  }, [rows]);
  const [previewing, setPreviewing] = useState(false),
    [tick, setTick] = useState(0);
  useEffect(() => {
    if (!inputs.some((i) => i.info || i.overrideName)) {
      setPreviewing(false);
      return;
    }
    setPreviewing(true);
    let on = true;
    const h = setTimeout(async () => {
      try {
        if (usesProbe(settings.movieFormat + settings.tvFormat)) {
          const p = inputs.filter((i) => i.info && !i.file.isSubtitle).map((i) => i.file.path);
          if (p.length) await job(t("probing"), (id) => api.probe(id, p));
        }
        if (!on) return;
        const r = await api.preview({
          action: settings.action,
          movieFormat: settings.movieFormat,
          tvFormat: settings.tvFormat,
          movieDest: settings.movieDest,
          tvDest: settings.tvDest,
          items: inputs,
        });
        if (!on) return;
        const by = new Map(inputs.map((x, i) => [x.file, r[i]!]));
        setRows((x) =>
          x.map((row) => {
            const n = by.get(row.file);
            return n ? { ...row, preview: n } : row;
          }),
        );
      } catch (e) {
        if (on) fail(e);
      } finally {
        if (on) setPreviewing(false);
      }
    }, 60);
    return () => {
      on = false;
      clearTimeout(h);
    };
  }, [inputs, tick, settings.action, settings.movieFormat, settings.tvFormat, settings.movieDest, settings.tvDest]); // eslint-disable-line

  const match = useCallback(
    async (mode: "auto" | Kind, lang = settings.metaLang) => {
      const files = (sel.size > 1 ? picked.map((i) => rows[i]!) : rows).map((r) => r.file);
      if (!files.length) return;
      const r = await job(t("matching"), (id) => api.match(id, files, mode, lang));
      if (!r) return;
      const next = applyResults(live.current, r);
      setRows(next);
      setQueue(
        ambiguousGroups(
          applyResults(
            rows.filter((x) => files.includes(x.file)),
            r,
          ),
        ),
      );
      toast(t("matchedOf", { a: r.filter((x) => x.status === "matched").length, n: r.length }));
    },
    [rows, sel, picked, settings.metaLang, job, t, toast],
  );
  const usePreset = (p: Preset) => {
    update({
      ...(p.mode !== "episode" && { movieFormat: p.format, movieDest: p.dest || settings.movieDest }),
      ...(p.mode !== "movie" && { tvFormat: p.format, tvDest: p.dest || settings.tvDest }),
      action: p.action,
      metaLang: p.lang,
    });
    if (rows.length) void match(p.mode, p.lang);
  };

  const resolve = async (
    files: Row["file"][],
    c: { id: number; kind: Kind; season: number | null; episodes: number[]; remember: boolean },
  ) => {
    const single = files.length === 1;
    const fs =
      c.kind === "episode" && single
        ? files.map((f) => ({ ...f, parsed: { ...f.parsed, season: c.season, episodes: c.episodes } }))
        : files;
    const r = await job(t("matching"), () => api.resolve(fs, c.kind, c.id, settings.metaLang, c.remember));
    if (r) {
      setRows((x) => applyResults(x, r));
      const bad = r.find((x) => x.status === "failed");
      if (bad?.status === "failed") toast(bad.error, "error");
    }
    return !!r;
  };
  const remove = () => {
    if (!picked.length) return;
    setRows(rows.filter((_, i) => !sel.has(i)));
    setSel(new Set());
  };
  const toggle = (idx: number[]) => {
    const to = !rows[idx[0]!]?.checked;
    const s = new Set(idx);
    setRows(rows.map((r, i) => (s.has(i) ? { ...r, checked: to } : r)));
  };
  const run = async (skip: boolean) => {
    const s = summarize(rows);
    setDlg(null);
    const r = await job(t(`act_${settings.action}`), (id) =>
      api.execute(
        id,
        settings.action,
        s.ready.map((x) => ({ source: x.file.path, target: x.preview!.target! })),
        skip,
      ),
    );
    setTick((n) => n + 1); // the disk may have changed: validate the remaining rows again
    if (!r) return;
    const done = new Set(r.ops.filter((o) => o.status === "done").map((o) => o.source));
    setRows((x) => x.filter((row) => !done.has(row.file.path)));
    setSel(new Set());
    if (r.failed || r.skipped) setDlg({ d: "report", report: r });
    else toast(t("doneToast", { n: r.done }));
  };

  const fetchMenu: MenuItem[] = [
    { head: t("fetchTitle"), icon: "fetch" },
    { group: t("smartMode") },
    { icon: "match", label: t("automatic"), run: () => void match("auto") },
    { group: t("movieMode") },
    { icon: "rename", label: "TMDB", run: () => void match("movie") },
    { group: t("episodeMode") },
    { icon: "episodes", label: "TMDB", run: () => void match("episode") },
    { sep: true },
    { group: t("options") },
    { icon: "edit", label: t("editFormat"), run: () => setDlg({ d: "format", kind: cur?.info?.kind ?? "movie" }) },
    { icon: "tools", label: t("preferences"), run: () => app.openSettings("general") },
  ];
  const actionMenu: MenuItem[] = [
    { head: t("action"), icon: "tools" },
    ...(["rename", "move", "copy", "hardlink"] as Action[]).map((a) => ({
      icon: a === "copy" ? "copy" : a === "hardlink" ? "link" : a === "move" ? "folder" : "go",
      label: t(`act_${a}`),
      on: settings.action === a,
      run: () => update({ action: a }),
    })),
    { sep: true },
    { icon: "folder", label: t("destination"), run: () => app.openSettings("naming") },
  ];
  const presetMenu: MenuItem[] = [
    { head: t("presets"), icon: "preset" },
    ...settings.presets.map((p) => ({
      icon: p.mode === "episode" ? "episodes" : "rename",
      label: p.name,
      run: () => usePreset(p),
    })),
    { sep: true },
    { icon: "edit", label: t("editPresets"), run: () => setDlg({ d: "presets" }) },
  ];
  const rowMenu = (idx: number[]): MenuItem[] => {
    const r = rows[idx[0]!]!;
    return [
      { head: r.info ? epLabel(r.info) : r.file.stem },
      { icon: "find", label: t("editMatch"), run: () => setDlg({ d: "manual", rows: idx.map((i) => rows[i]!) }) },
      { icon: "edit", label: t("editName"), run: () => setDlg({ d: "name", i: idx[0]! }) },
      {
        icon: "edit",
        label: t("editFormat"),
        run: () => setDlg({ d: "format", kind: r.info?.kind ?? r.file.parsed.kind }),
      },
      { sep: true },
      { icon: "info", label: t("inspect"), run: () => setInsp(true) },
      { icon: "folder", label: t("reveal"), run: () => void api.reveal(r.file.path).catch(fail) },
      { icon: "warn", label: t("exclude"), run: () => toggle(idx) },
      {
        icon: "remove",
        label: t("remove"),
        run: () => {
          const s = new Set(idx);
          setRows(rows.filter((_, i) => !s.has(i)));
          setSel(new Set());
        },
      },
    ];
  };
  const rowEvents = (i: number) => ({
    onMouseDown: (e: React.MouseEvent) => {
      if (e.button === 0) {
        const r = selectIndex(sel, anchor.current, i, e.ctrlKey, e.shiftKey);
        anchor.current = r.anchor;
        setSel(r.sel);
      }
    },
    onDoubleClick: (e: React.MouseEvent) => app.menu({ x: e.clientX, y: e.clientY, items: rowMenu([i]) }),
    onContextMenu: (e: React.MouseEvent) => {
      e.preventDefault();
      const idx = sel.has(i) ? picked : [i];
      if (!sel.has(i)) {
        setSel(new Set([i]));
        anchor.current = i;
      }
      app.menu({ x: e.clientX, y: e.clientY, items: rowMenu(idx) });
    },
  });
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "Delete") remove();
    else if (e.key === "a" && e.ctrlKey) {
      e.preventDefault();
      setSel(new Set(rows.map((_, i) => i)));
    } else if (e.key === "Enter" || e.key === "F2") {
      if (picked[0] != null)
        setDlg(e.key === "F2" ? { d: "name", i: picked[0] } : { d: "manual", rows: picked.map((i) => rows[i]!) });
    } else if (e.key === " " && picked.length) {
      e.preventDefault();
      toggle(picked);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = Math.max(0, Math.min(rows.length - 1, (picked[0] ?? -1) + (e.key === "ArrowDown" ? 1 : -1)));
      if (!rows.length) return;
      const el = left.current!,
        top = n * 27;
      if (top < el.scrollTop) el.scrollTop = top;
      else if (top + 27 > el.scrollTop + el.clientHeight) el.scrollTop = top + 27 - el.clientHeight;
      const r = selectIndex(sel, anchor.current, n, false, false);
      anchor.current = r.anchor;
      setSel(r.sel);
    }
  };
  const sum = useMemo(() => summarize(rows), [rows]);
  const matched = rows.reduce((n, r) => n + (r.info ? 1 : 0), 0);
  const g = queue[0];

  return (
    <div className="flex flex-col h-full gap-5">
      {app.secrets && !app.secrets.tmdbKey && (
        <div className="flex-none flex items-center gap-3 border border-warn/50 bg-deep px-3 py-2" role="note">
          <Icon n="warn" s={20} />
          <span className="flex-1">
            <b>{t("setupTitle")}</b> {t("setupText")}
          </span>
          <Btn icon="settings" primary onClick={() => app.openSettings("providers")}>
            {t("setupButton")}
          </Btn>
        </div>
      )}
      {insp && <Inspector row={cur} close={() => setInsp(false)} />}
      <div className="flex flex-1 min-h-0 gap-4">
        <Pane
          legend={
            <>
              {t("originalFiles")}
              {rows.length > 0 && <span className="hint"> · {t("filesLoaded", { n: rows.length })}</span>}
            </>
          }
          className="flex-1"
        >
          <VList
            label={t("originalFiles")}
            count={rows.length}
            scrollRef={left}
            onScroll={sync(right)}
            onKey={key}
            empty={t("dropHint")}
            render={(i) => {
              const r = rows[i]!;
              return {
                className: sel.has(i) ? "sel" : "",
                title: r.file.path,
                ...rowEvents(i),
                children: (
                  <>
                    <input
                      type="checkbox"
                      tabIndex={-1}
                      aria-label={r.file.stem}
                      checked={r.checked}
                      onMouseDown={(e) => e.stopPropagation()}
                      onChange={() => toggle([i])}
                    />
                    <span className={`truncate ${r.checked ? "" : "opacity-50"}`}>{r.file.stem}</span>
                    <span className={`ext${r.info ? "" : " off"}`}>{r.file.ext.toLowerCase()}</span>
                  </>
                ),
              };
            }}
          />
          <div className="bar">
            <Btn icon="remove" title={t("remove")} disabled={!picked.length} onClick={remove} />
            <Btn
              icon="folder"
              disabled={busy}
              onClick={(e) =>
                app.menu(
                  menuAt(e, [
                    { head: t("loadFiles"), icon: "folder" },
                    {
                      icon: "folder",
                      label: t("selectFolder"),
                      run: () => void pickPaths(true, t("selectFolder")).then(load),
                    },
                    {
                      icon: "file",
                      label: t("selectFiles"),
                      run: () => void pickPaths(false, t("selectFiles")).then(load),
                    },
                  ]),
                )
              }
            >
              {t("load")}
            </Btn>
            <Btn
              icon="clear"
              title={t("clear")}
              disabled={!rows.length || busy}
              onClick={() => {
                setRows([]);
                setSel(new Set());
              }}
            />
            <span className="w-2" />
            <Btn icon="history" title={t("history")} onClick={() => setDlg({ d: "history" })} />
            <Btn icon="preset" title={t("presets")} onClick={(e) => app.menu(menuAt(e, presetMenu))} />
          </div>
        </Pane>
        <div className="flex flex-col justify-center gap-10 flex-none">
          <Btn big icon="match" disabled={!rows.length || busy} onClick={() => void match("auto")}>
            {t("match")}
          </Btn>
          <Btn
            big
            icon="go"
            disabled={busy || previewing || !(sum.ready.length || sum.bad.length)}
            onClick={() => setDlg({ d: "exec" })}
          >
            {t(`act_${settings.action}`)}
          </Btn>
        </div>
        <Pane
          legend={
            <>
              {t("newNames")}
              {matched > 0 && <span className="hint"> · {t("matchedOf", { a: matched, n: rows.length })}</span>}
            </>
          }
          className="flex-1"
        >
          <VList
            label={t("newNames")}
            count={rows.length}
            scrollRef={right}
            onScroll={sync(left)}
            onKey={key}
            empty={t("matchHint")}
            render={(i) => {
              const r = rows[i]!,
                p = r.preview,
                st = r.result?.status;
              const icon =
                p?.status === "unchanged"
                  ? "ok"
                  : p?.status === "conflict" || p?.status === "invalid"
                    ? "bad"
                    : !r.info && st && !p
                      ? "warn"
                      : null;
              const note =
                !r.info && !r.override
                  ? st === "ambiguous"
                    ? t("ambiguous")
                    : st === "notFound"
                      ? t("notFound")
                      : r.result?.status === "failed"
                        ? r.result.error
                        : ""
                  : "";
              return {
                className: sel.has(i) ? "sel" : "",
                title: p?.target ?? note,
                ...rowEvents(i),
                children: (
                  <>
                    {icon && <Icon n={icon} s={14} />}
                    {note ? (
                      <span className="truncate hint italic">{note}</span>
                    ) : (
                      <span className={`truncate ${r.checked ? "" : "opacity-50"}`}>
                        {p?.name
                          ? settings.action === "rename"
                            ? baseName(p.name)
                            : p.name
                          : r.info
                            ? epLabel(r.info)
                            : ""}
                        {p?.reason && (
                          <span className="text-warn">
                            {" "}
                            — <ReasonText r={p.reason} />
                          </span>
                        )}
                      </span>
                    )}
                    {(r.info || r.override) && (
                      <>
                        <span className="ml-auto pct" title={t("confidence")}>
                          {r.override ? "✎" : r.confirmed ? "✓" : `${Math.round(r.confidence * 100)}%`}
                        </span>
                        <span className="ext !ml-0">{r.file.ext.toLowerCase()}</span>
                      </>
                    )}
                  </>
                ),
              };
            }}
          />
          <div className="bar">
            <Btn
              icon="find"
              title={t("editMatch")}
              disabled={!cur || busy}
              onClick={() => setDlg({ d: "manual", rows: picked.map((i) => rows[i]!) })}
            />
            <Btn icon="info" title={t("inspect")} onClick={() => setInsp(!insp)} />
            <Btn icon="fetch" disabled={!rows.length || busy} onClick={(e) => app.menu(menuAt(e, fetchMenu))}>
              {t("fetchData")}
            </Btn>
            <Btn
              icon="edit"
              title={t("editFormat")}
              onClick={() => setDlg({ d: "format", kind: cur?.info?.kind ?? "movie" })}
            />
            <Btn icon="tools" title={t("action")} onClick={(e) => app.menu(menuAt(e, actionMenu))}>
              {t(`act_${settings.action}`)}
            </Btn>
          </div>
        </Pane>
      </div>
      {g && (
        <MatchDialog
          key={g.kind + g.query + queue.length}
          files={g.files}
          kind={g.kind}
          query={g.query}
          initial={g.candidates}
          more={queue.length - 1}
          onSkip={() => setQueue(queue.slice(1))}
          onSkipAll={() => setQueue([])}
          onPick={(c) => {
            setQueue(queue.slice(1));
            void resolve(g.files, c);
          }}
        />
      )}
      {dlg?.d === "manual" && dlg.rows[0] && (
        <MatchDialog
          manual
          files={dlg.rows.map((r) => r.file)}
          kind={dlg.rows[0].info?.kind ?? dlg.rows[0].file.parsed.kind}
          query={dlg.rows[0].file.parsed.title}
          initial={dlg.rows[0].result?.status === "ambiguous" ? dlg.rows[0].result.candidates : []}
          onSkip={() => setDlg(null)}
          onPick={(c) => {
            const f = dlg.rows.map((r) => r.file);
            setDlg(null);
            void resolve(f, c);
          }}
        />
      )}
      {dlg?.d === "format" && <FormatDialog kind={dlg.kind} row={cur} onClose={() => setDlg(null)} />}
      {dlg?.d === "history" && <HistoryDialog onClose={() => setDlg(null)} />}
      {dlg?.d === "presets" && <PresetDialog onClose={() => setDlg(null)} />}
      {dlg?.d === "exec" && <ExecuteDialog {...sum} onGo={(s) => void run(s)} onClose={() => setDlg(null)} />}
      {dlg?.d === "report" && <ReportDialog report={dlg.report} onClose={() => setDlg(null)} />}
      {dlg?.d === "name" && rows[dlg.i] && (
        <NameDialog
          value={rows[dlg.i]!.override ?? rows[dlg.i]!.preview?.name ?? rows[dlg.i]!.file.stem}
          onClose={() => setDlg(null)}
          onSave={(v) => {
            setRows(rows.map((r, i) => (i === dlg.i ? { ...r, override: v } : r)));
            setDlg(null);
          }}
        />
      )}
    </div>
  );
}

function Inspector({ row, close }: { row: Row | null; close: () => void }) {
  const t = useT();
  const [tab, setTab] = useState<"match" | "metadata" | "media">("match"),
    [media, setMedia] = useState<MediaInfo | null>(null),
    [err, setErr] = useState("");
  const path = row?.file.path,
    sub = row?.file.isSubtitle;
  useEffect(() => {
    setMedia(null);
    setErr("");
    if (tab !== "media" || !path || sub) return;
    let on = true;
    api.mediaInfo(path).then(
      (m) => on && setMedia(m),
      (e: Error) => on && setErr(e.message),
    );
    return () => {
      on = false;
    };
  }, [tab, path, sub]);
  const lines = useInfoLines(row?.info ?? null);
  const F = ({ l, v }: { l: string; v: string }) => (
    <div className="mb-2">
      <div className="mb-0.5">{l}:</div>
      <input readOnly className="field w-full !bg-transparent" aria-label={l} value={v} />
    </div>
  );
  const T = ({ d }: { d: [string, string][] }) => (
    <table className="grid-t">
      <tbody>
        {d.map(([a, b]) => (
          <tr key={a}>
            <td className="w-44">{a}</td>
            <td>{b}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
  return (
    <div className="h-[238px] flex-none flex flex-col">
      <div className="flex">
        {(["match", "metadata", "media"] as const).map((x) => (
          <button type="button" key={x} className={`tab ${tab === x ? "on" : ""}`} onClick={() => setTab(x)}>
            {x === "match" ? t("matchObject") : t(x)}
          </button>
        ))}
        <span className="flex-1" />
        <button type="button" className="px-2" aria-label={t("close")} onClick={close}>
          ✕
        </button>
      </div>
      <div className="flex-1 min-h-0 overflow-auto border border-line p-3">
        {!row ? (
          <span className="hint">{t("noSelection")}</span>
        ) : tab === "match" ? (
          <>
            <F l={t("mediaFile")} v={row.file.path} />
            <F l={t("matchObject")} v={row.info ? epLabel(row.info) : ""} />
            <F l={t("targetPath")} v={row.preview?.target ?? ""} />
          </>
        ) : tab === "metadata" ? (
          row.info ? (
            <div className="flex gap-4">
              <Poster path={row.info.poster} w={124} />
              <div className="min-w-0 flex-1">
                <h3 className="font-semibold text-[15px]">{epLabel(row.info)}</h3>
                <p className="my-1 select-text">{row.info.episodes[0]?.overview || row.info.overview}</p>
                <T d={lines} />
              </div>
            </div>
          ) : (
            <span className="hint">{t("notFound")}</span>
          )
        ) : err ? (
          <span className="text-bad">{err}</span>
        ) : (
          <T
            d={[
              [t("size"), fmtSize(row.file.size)],
              ...(media
                ? ([
                    [
                      t("resolution"),
                      media.width
                        ? `${media.width}×${media.height}${media.fps ? ` @ ${media.fps.toFixed(2)} fps` : ""}`
                        : "",
                    ],
                    [t("videoCodec"), media.videoCodec ?? ""],
                    [
                      t("audioCodec"),
                      `${media.audioCodec ?? ""}${media.audioChannels ? ` (${media.audioChannels} ch)` : ""}`,
                    ],
                    [t("audioLangs"), media.audioLanguages.join(", ")],
                    [t("subLangs"), media.subtitleLanguages.join(", ")],
                    [t("duration"), media.duration != null ? fmtDuration(media.duration) : ""],
                    [t("bitrate"), media.bitrate ? `${(media.bitrate / 1e6).toFixed(1)} Mbps` : ""],
                    [t("container"), media.container],
                  ] as [string, string][])
                : []),
            ]}
          />
        )}
      </div>
    </div>
  );
}
