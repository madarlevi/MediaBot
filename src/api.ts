import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type * as T from "./types";

export class ApiError extends Error {
  constructor(
    public code: string,
    message: string,
  ) {
    super(message);
  }
}
async function call<R>(cmd: string, args?: Record<string, unknown>): Promise<R> {
  try {
    return await invoke<R>(cmd, args);
  } catch (e) {
    const o = e as { code?: string; message?: string };
    throw new ApiError(o?.code ?? "other", o?.message ?? String(e));
  }
}
export interface ProgressEvent {
  job: string;
  done: number;
  total: number;
  label: string;
}
export const onProgress = (f: (p: ProgressEvent) => void) => listen<ProgressEvent>("progress", (e) => f(e.payload));

export const api = {
  settingsGet: () => call<string | null>("settings_get"),
  settingsSet: (s: T.Settings) => call<void>("settings_set", { value: JSON.stringify(s) }),
  secretSet: (key: T.SecretKey, value: string) => call<void>("secret_set", { key, value }),
  secretsPresent: () => call<Record<T.SecretKey, boolean>>("secrets_present"),
  cancel: (job: string) => call<void>("cancel", { job }),
  testTmdb: () => call<void>("test_tmdb"),
  testOpenSubtitles: () => call<number | null>("test_opensubtitles"),
  testFfprobe: () => call<string>("test_ffprobe"),
  cacheClear: () => call<number>("cache_clear"),
  confirmedClear: () => call<number>("confirmed_clear"),
  scan: (job: string, paths: string[], recursive: boolean) =>
    call<{ files: T.MediaFile[]; errors: string[] }>("scan_files", { job, paths, recursive }),
  match: (job: string, files: T.MediaFile[], mode: "auto" | T.Kind, lang: string) =>
    call<T.MatchResult[]>("match_files", { job, files, mode, lang }),
  search: (kind: T.Kind, query: string, year: number | null, lang: string) =>
    call<T.Candidate[]>("search_titles", { kind, query, year, lang }),
  resolve: (files: T.MediaFile[], kind: T.Kind, id: number, lang: string, remember: boolean) =>
    call<T.MatchResult[]>("resolve_match", { files, kind, id, lang, remember }),
  episodes: (id: number, lang: string, season: number | null) =>
    call<{ info: T.MatchInfo; episodes: T.EpisodeInfo[] }>("episode_list", { id, lang, season }),
  probe: (job: string, paths: string[]) => call<{ ok: number; errors: string[] }>("probe_files", { job, paths }),
  mediaInfo: (path: string) => call<T.MediaInfo>("media_info", { path }),
  preview: (req: {
    action: T.Action;
    movieFormat: string;
    tvFormat: string;
    movieDest: string;
    tvDest: string;
    items: { file: T.MediaFile; info: T.MatchInfo | null; overrideName: string | null }[];
  }) => call<T.PreviewRow[]>("preview", { req }),
  formatCheck: (format: string, kind: T.Kind, file: T.MediaFile | null, info: T.MatchInfo | null) =>
    call<string>("format_check", { format, kind, file, info }),
  listRender: (format: string, from: number, to: number) => call<string[]>("list_render", { format, from, to }),
  execute: (job: string, action: T.Action, items: { source: string; target: string }[], skipConflicts: boolean) =>
    call<T.Report>("execute", { job, action, items, skipConflicts }),
  history: () => call<T.BatchRow[]>("history"),
  historyOps: (batch: number) => call<T.OpRow[]>("history_ops", { batch }),
  interrupted: () => call<number[]>("interrupted"),
  undo: (job: string, batch: number) => call<T.Report>("undo", { job, batch }),
  subExisting: (paths: string[]) => call<T.LocalSub[][]>("sub_existing", { paths }),
  subSearch: (
    file: T.MediaFile | null,
    info: T.MatchInfo | null,
    query: {
      query?: string;
      languages: string[];
      isEpisode?: boolean;
      season?: number | null;
      episode?: number | null;
      year?: number | null;
    },
  ) => call<T.SubResult[]>("sub_search", { file, info, query }),
  subDownload: (video: string, fileId: number, lang: string) =>
    call<{ path: string; encoding: string; remaining: number | null }>("sub_download", { video, fileId, lang }),
  checksums: (job: string, paths: string[], algo: T.Algo) => call<T.HashRow[]>("checksums", { job, paths, algo }),
  verifyLoad: (job: string, path: string) => call<[T.Algo, T.HashRow[]]>("verify_load", { job, path }),
  checksumText: (algo: T.Algo, rows: [string, string][]) => call<string>("checksum_text", { algo, rows }),
  saveText: (path: string, text: string) => call<void>("save_text", { path, text }),
  duplicates: (job: string, files: [string, number][]) =>
    call<[T.DupeGroup[], string[]]>("find_duplicates", { job, files }),
  openLink: (which: "tmdbKey" | "osKey" | "tmdb" | "source") => call<void>("open_link", { which }),
  reveal: (path: string) => call<void>("reveal", { path }),
};
