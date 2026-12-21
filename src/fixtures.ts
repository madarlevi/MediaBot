import type { MatchInfo, MediaFile } from "./types";
/** Test data only. */
export const file = (path: string, parsed: Partial<MediaFile["parsed"]> = {}): MediaFile => ({
  path,
  stem: path
    .split(/[\\/]/)
    .pop()!
    .replace(/\.\w+$/, ""),
  ext: "mkv",
  size: 100,
  isSubtitle: false,
  parsed: {
    kind: "movie",
    title: "Dune",
    year: null,
    season: null,
    episodes: [],
    airdate: null,
    episodeTitle: null,
    country: null,
    resolution: null,
    source: null,
    vcodec: null,
    acodec: null,
    group: null,
    subLang: null,
    ...parsed,
  },
});
export const info = (x: Partial<MatchInfo> = {}): MatchInfo => ({
  kind: "movie",
  tmdbId: 438631,
  imdbId: null,
  name: "Dűne",
  originalName: "Dune",
  year: 2021,
  overview: "",
  poster: null,
  genres: [],
  rating: 8,
  director: null,
  certification: null,
  runtime: null,
  episodes: [],
  ...x,
});
