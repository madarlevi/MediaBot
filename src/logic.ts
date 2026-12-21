import type { Candidate, Kind, MatchInfo, MatchResult, MediaFile, PreviewRow, Settings } from "./types";

export interface Row {
  file: MediaFile;
  result: MatchResult | null;
  info: MatchInfo | null;
  confidence: number;
  confirmed: boolean;
  override: string | null;
  checked: boolean;
  preview: PreviewRow | null;
}
export const newRow = (file: MediaFile): Row => ({
  file,
  result: null,
  info: null,
  confidence: 0,
  confirmed: false,
  override: null,
  checked: true,
  preview: null,
});

export const defaults: Settings = {
  ui: "hu",
  metaLang: "hu-HU",
  movieFormat: "{n} ({y})/{n} ({y})",
  tvFormat: "{n}/Season {s.pad(2)}/{n} - {s00e00}< - {t}>",
  action: "rename",
  movieDest: "",
  tvDest: "",
  recursive: true,
  subLangs: ["hu", "en"],
  subUtf8: true,
  ffprobePath: "",
  remember: true,
  presets: [
    {
      name: "Plex – filmek",
      mode: "movie",
      format: "Movies/{n} ({y}) {{tmdb-{tmdbid}}}/{n} ({y})",
      action: "move",
      dest: "",
      lang: "hu-HU",
    },
    {
      name: "Plex – sorozatok",
      mode: "episode",
      format: "TV Shows/{n} ({y})/Season {s.pad(2)}/{n} - {s00e00}< - {t}>",
      action: "move",
      dest: "",
      lang: "hu-HU",
    },
    {
      name: "Pontozott, ékezet nélkül",
      mode: "auto",
      format: "{n.ascii().space('.')}<.{s00e00}>.{y}",
      action: "rename",
      dest: "",
      lang: "hu-HU",
    },
  ],
};
/** Merge stored settings over the defaults, ignoring values of the wrong type. */
export function loadSettings(json: string | null): Settings {
  const out: Settings = { ...defaults };
  try {
    const o = JSON.parse(json ?? "{}") as Record<string, unknown>;
    for (const k of Object.keys(defaults) as (keyof Settings)[])
      if (typeof o[k] === typeof defaults[k] && Array.isArray(o[k]) === Array.isArray(defaults[k]))
        (out as unknown as Record<string, unknown>)[k] = o[k];
  } catch {
    /* corrupt settings: start from the defaults */
  }
  return out;
}

export function addFiles(rows: Row[], files: MediaFile[]): Row[] {
  const seen = new Set(rows.map((r) => r.file.path.toLowerCase()));
  return rows.concat(
    files.filter((f) => !seen.has(f.path.toLowerCase()) && seen.add(f.path.toLowerCase())).map(newRow),
  );
}
export function applyResults(rows: Row[], results: MatchResult[]): Row[] {
  const by = new Map(results.map((r) => [r.path, r]));
  return rows.map((row) => {
    const r = by.get(row.file.path);
    if (!r) return row;
    return r.status === "matched"
      ? { ...row, result: r, info: r.info, confidence: r.confidence, confirmed: r.confirmed, override: null }
      : { ...row, result: r, info: null, confidence: 0, confirmed: false, override: null, preview: null };
  });
}
export interface Group {
  kind: Kind;
  query: string;
  files: MediaFile[];
  candidates: Candidate[];
}
/** One question per title, however many files share it. */
export function ambiguousGroups(rows: Row[]): Group[] {
  const m = new Map<string, Group>();
  for (const { file, result } of rows) {
    if (result?.status !== "ambiguous") continue;
    const kind = result.candidates[0]?.kind ?? file.parsed.kind;
    const k = `${kind}|${result.query}|${file.parsed.country ?? ""}`;
    const g = m.get(k);
    if (g) g.files.push(file);
    else m.set(k, { kind, query: result.query, files: [file], candidates: result.candidates });
  }
  return [...m.values()];
}
/** What pressing "Rename" would do. */
export function summarize(rows: Row[]) {
  const s = { ready: [] as Row[], bad: [] as Row[], unchanged: 0, excluded: 0 };
  for (const r of rows) {
    if (!r.checked || !r.preview?.status) s.excluded++;
    else if (r.preview.status === "ready") s.ready.push(r);
    else if (r.preview.status === "unchanged") s.unchanged++;
    else s.bad.push(r);
  }
  return s;
}
/** Explorer-style selection. */
export function selectIndex(
  cur: ReadonlySet<number>,
  anchor: number,
  i: number,
  ctrl: boolean,
  shift: boolean,
): { sel: Set<number>; anchor: number } {
  if (shift && anchor >= 0) {
    const sel = new Set(ctrl ? cur : []);
    for (let k = Math.min(anchor, i); k <= Math.max(anchor, i); k++) sel.add(k);
    return { sel, anchor };
  }
  if (ctrl) {
    const sel = new Set(cur);
    if (!sel.delete(i)) sel.add(i);
    return { sel, anchor: i };
  }
  return { sel: new Set([i]), anchor: i };
}
export function parseEpisodes(s: string): number[] {
  const out: number[] = [];
  for (const part of s.split(/[\s,&+]+/)) {
    const m = /^(\d{1,4})(?:-(\d{1,4}))?$/.exec(part);
    if (!m) continue;
    const a = +m[1]!,
      b = m[2] ? +m[2] : a;
    for (let i = a; i <= Math.min(b, a + 50); i++) out.push(i);
  }
  return [...new Set(out)];
}
export const usesProbe = (f: string) => /\{(vf|vc|ac|resolution)\b/.test(f);
export const fmtSize = (n: number) => {
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (n >= 1024 && i < 4) {
    n /= 1024;
    i++;
  }
  return `${i && n < 100 ? n.toFixed(1) : Math.round(n)} ${u[i]}`;
};
export const fmtDuration = (s: number) => {
  const t = Math.round(s),
    p = (n: number) => String(n).padStart(2, "0");
  return `${Math.floor(t / 3600)}:${p(Math.floor(t / 60) % 60)}:${p(t % 60)}`;
};
export const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
export const dirName = (p: string) => p.replace(/[\\/][^\\/]*$/, "");
export const epLabel = (i: MatchInfo) =>
  i.kind === "movie"
    ? `${i.name}${i.year ? ` (${i.year})` : ""}`
    : `${i.name} - ${i.episodes.map((e) => `${e.season}x${String(e.number).padStart(2, "0")} - ${e.title}`).join(" & ")}`;
export const LANGS: [string, string][] = [
  ["hu-HU", "Magyar"],
  ["en-US", "English"],
  ["de-DE", "Deutsch"],
  ["fr-FR", "Français"],
  ["es-ES", "Español"],
  ["it-IT", "Italiano"],
  ["ro-RO", "Română"],
  ["sk-SK", "Slovenčina"],
  ["ja-JP", "日本語"],
];
