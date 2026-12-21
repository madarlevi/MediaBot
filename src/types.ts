export type Kind = "movie" | "episode";
export type Action = "rename" | "move" | "copy" | "hardlink";
export type Algo = "sfv" | "md5" | "sha1" | "sha256";
export interface Parsed {
  kind: Kind;
  title: string;
  year: number | null;
  season: number | null;
  episodes: number[];
  airdate: string | null;
  episodeTitle: string | null;
  country: string | null;
  resolution: string | null;
  source: string | null;
  vcodec: string | null;
  acodec: string | null;
  group: string | null;
  subLang: string | null;
}
export interface MediaFile {
  path: string;
  stem: string;
  ext: string;
  size: number;
  isSubtitle: boolean;
  parsed: Parsed;
}
export interface EpisodeInfo {
  season: number;
  number: number;
  title: string;
  airdate: string | null;
  overview: string;
}
export interface MatchInfo {
  kind: Kind;
  tmdbId: number;
  imdbId: string | null;
  name: string;
  originalName: string;
  year: number | null;
  overview: string;
  poster: string | null;
  genres: string[];
  rating: number;
  director: string | null;
  certification: string | null;
  runtime: number | null;
  episodes: EpisodeInfo[];
}
export interface Candidate {
  id: number;
  kind: Kind;
  name: string;
  originalName: string;
  year: number | null;
  overview: string;
  poster: string | null;
  country: string[];
  votes: number;
  score: number;
  aliases: string[];
}
export type MatchResult =
  | { status: "matched"; path: string; info: MatchInfo; confidence: number; confirmed: boolean }
  | { status: "ambiguous"; path: string; query: string; candidates: Candidate[] }
  | { status: "notFound"; path: string; query: string }
  | { status: "failed"; path: string; error: string };
export type PlanStatus = "ready" | "unchanged" | "conflict" | "invalid";
export interface PreviewRow {
  name: string | null;
  target: string | null;
  status: PlanStatus | null;
  reason: string | null;
}
export interface OpRow {
  seq: number;
  source: string;
  target: string;
  status: string;
  error: string | null;
  size: number;
}
export interface BatchRow {
  id: number;
  created: string;
  action: Action;
  status: string;
  total: number;
  done: number;
  failed: number;
  folder: string;
}
export interface Report {
  batchId: number;
  status: string;
  done: number;
  failed: number;
  skipped: number;
  ops: OpRow[];
}
export interface MediaInfo {
  container: string;
  duration: number | null;
  bitrate: number | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  videoCodec: string | null;
  audioCodec: string | null;
  audioChannels: number | null;
  audioLanguages: string[];
  subtitleLanguages: string[];
}
export interface LocalSub {
  path: string;
  lang: string | null;
  ext: string;
  encoding: string | null;
}
export interface SubResult {
  fileId: number;
  fileName: string;
  language: string;
  release: string;
  title: string;
  year: number | null;
  season: number | null;
  episode: number | null;
  downloads: number;
  rating: number;
  hashMatch: boolean;
  hearingImpaired: boolean;
  machineTranslated: boolean;
  uploader: string;
  score: number;
}
export interface HashRow {
  name: string;
  path: string;
  hash: string | null;
  expected: string | null;
  error: string | null;
}
export interface DupeGroup {
  size: number;
  hash: string;
  paths: string[];
}
export interface Preset {
  name: string;
  mode: "auto" | Kind;
  format: string;
  action: Action;
  dest: string;
  lang: string;
}
export interface Settings {
  ui: "hu" | "en";
  metaLang: string;
  movieFormat: string;
  tvFormat: string;
  action: Action;
  movieDest: string;
  tvDest: string;
  recursive: boolean;
  subLangs: string[];
  subUtf8: boolean;
  ffprobePath: string;
  presets: Preset[];
  remember: boolean;
}
export type SecretKey = "tmdbKey" | "osKey" | "osUser" | "osPass";
