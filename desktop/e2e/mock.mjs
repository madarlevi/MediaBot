// Synthetic TMDB, TheTVDB and OpenSubtitles server for end-to-end tests. Shapes follow the public API docs; nothing here is real service data.
import http from "node:http";
const M = [
  [27205, "Eredet", "Inception", 2010, "Christopher Nolan"],
  [603, "Mátrix", "The Matrix", 1999, "Lana Wachowski"],
  [13411, "Macskafogó", "Macskafogó", 1986, "Ternovszky Béla", "Cat City"],
  [42009, "A tanú", "A tanú", 1979, "Bacsó Péter", "The Witness"],
  [335984, "Szárnyas fejvadász 2049", "Blade Runner 2049", 2017, "Denis Villeneuve"],
  [62, "2001: Űrodüsszeia", "2001: A Space Odyssey", 1968, "Stanley Kubrick"],
  [438631, "Dűne", "Dune", 2021, "Denis Villeneuve"],
  [841, "Dűne", "Dune", 1984, "David Lynch"],
];
const T = [
  [
    1396,
    "Breaking Bad – Totál szívás",
    "Breaking Bad",
    2008,
    "US",
    ["Pilot", "Cat's in the Bag...", "...And the Bag's in the River"],
    ["Egyenesen át", "2. epizód", "A pincében"],
  ],
  [
    1399,
    "Trónok harca",
    "Game of Thrones",
    2011,
    "US",
    ["Winter Is Coming", "The Kingsroad"],
    ["Közeleg a tél", "A királyi út"],
  ],
  [2316, "Az iroda", "The Office", 2005, "US", ["Dundies", "Sexual Harassment", "Office Olympics", "The Fire"]],
  [2996, "Az iroda", "The Office", 2001, "GB", ["Merger", "Appraisals", "Party", "Motivation"]],
  [1437, "Firefly", "Firefly", 2002, "US", ["Serenity", "The Train Job"]],
];
const norm = (s) =>
  s
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
export const log = [];
export const state = { delay: 0, failKey: false };
export function start(port = 0) {
  const srv = http.createServer(async (q, r) => {
    const u = new URL(q.url, "http://x"),
      g = (k) => u.searchParams.get(k),
      p = u.pathname,
      hu = !(g("language") ?? "").startsWith("en");
    log.push(`${q.method} ${p}${u.search}`);
    let body = "";
    for await (const c of q) body += c;
    const send = (c, o) => {
      r.writeHead(c, { "content-type": "application/json" });
      r.end(typeof o === "string" ? o : JSON.stringify(o));
    };
    if (state.delay) await new Promise((x) => setTimeout(x, state.delay));
    if (p.startsWith("/3/")) {
      if (state.failKey || g("api_key") !== "test-key")
        return send(401, { status_code: 7, status_message: "Invalid API key" });
      const mv = (m) => ({
        id: m[0],
        title: hu ? m[1] : (m[5] ?? m[2]),
        original_title: m[2],
        release_date: `${m[3]}-05-01`,
        overview: hu ? `Tesztleírás: ${m[1]}.` : `Test description: ${m[5] ?? m[2]}.`,
        poster_path: null,
        vote_count: 5000,
      });
      const tv = (t) => ({
        id: t[0],
        name: hu ? t[1] : t[2],
        original_name: t[2],
        first_air_date: `${t[3]}-01-20`,
        overview: hu ? `Tesztleírás: ${t[1]}.` : `Test description: ${t[2]}.`,
        poster_path: null,
        vote_count: 5000,
        origin_country: [t[4]],
      });
      const hit = (a) => {
        const n = norm(g("query"));
        return a.filter(Boolean).some((x) => norm(x).includes(n) || n.includes(norm(x)));
      };
      if (p === "/3/find/tt0133093") return send(200, { movie_results: [mv(M[1])], tv_results: [] });
      if (p === "/3/configuration") return send(200, { images: {} });
      if (p === "/3/search/movie")
        return send(200, {
          results: M.filter((m) => hit([m[1], m[2], m[5]]) && (!g("year") || Math.abs(+g("year") - m[3]) <= 1)).map(mv),
        });
      if (p === "/3/search/tv") return send(200, { results: T.filter((t) => hit([t[1], t[2]])).map(tv) });
      let m;
      if ((m = /^\/3\/movie\/(\d+)$/.exec(p))) {
        const x = M.find((y) => y[0] === +m[1]);
        return x
          ? send(200, {
              ...mv(x),
              imdb_id: "tt0000001",
              runtime: 120,
              vote_average: 8.1,
              genres: [{ name: hu ? "Dráma" : "Drama" }],
              credits: { crew: [{ job: "Director", name: x[4] }] },
              release_dates: { results: [] },
            })
          : send(404, {});
      }
      if ((m = /^\/3\/tv\/(\d+)$/.exec(p))) {
        const x = T.find((y) => y[0] === +m[1]);
        return x
          ? send(200, {
              ...tv(x),
              genres: [],
              vote_average: 8.5,
              seasons: [
                { season_number: 1, air_date: "2008-01-01" },
                { season_number: 2, air_date: "2009-01-01" },
              ],
            })
          : send(404, {});
      }
      if ((m = /^\/3\/tv\/(\d+)\/season\/(\d+)$/.exec(p))) {
        const x = T.find((y) => y[0] === +m[1]);
        return x
          ? send(200, {
              episodes: ((hu && x[6]) || x[5]).map((name, i) => ({
                episode_number: i + 1,
                name,
                air_date: `2008-01-2${i}`,
                overview: "",
              })),
            })
          : send(404, {});
      }
      return send(404, {});
    }
    if (p.startsWith("/tvdb/")) {
      const path = p.slice(5),
        ok = (data) => send(200, { status: "success", data });
      if (path === "/login")
        return JSON.parse(body).apikey === "tvdb-key" ? ok({ token: "tv-tok" }) : send(401, { message: "InvalidAPIKey" });
      if (q.headers.authorization !== "Bearer tv-tok") return send(401, { message: "Unauthorized" });
      // ids are 70,000 (series) and 90,000 (films) above the TMDB ones, so a mix-up shows
      const rec = (x, movie) => ({
        id: x[0] + (movie ? 90000 : 70000),
        name: x[2],
        year: String(x[3]),
        overview: `TVDB: ${x[2]}`,
        remoteIds: [{ id: String(x[0]), sourceName: "TheMovieDB.com" }],
        translations: { nameTranslations: [{ language: "hun", name: x[1] }] },
      });
      if (path === "/search") {
        const n = norm(g("query")),
          movie = g("type") === "movie";
        return ok(
          (movie ? M : T)
            .filter((x) => [x[1], x[2]].some((y) => norm(y).includes(n) || n.includes(norm(y))))
            .filter((x) => !g("year") || +g("year") === x[3])
            .map((x) => ({
              ...rec(x, movie),
              id: undefined,
              tvdb_id: String(rec(x, movie).id),
              country: movie ? undefined : { US: "usa", GB: "gbr" }[x[4]],
              translations: { hun: x[1], eng: x[2] },
            })),
        );
      }
      let m;
      if ((m = /^\/search\/remoteid\/(tt\d+)$/.exec(path)))
        return ok(m[1] === "tt0303461" ? [{ series: rec(T.find((x) => x[0] === 1437)) }] : []);
      if ((m = /^\/(series|movies)\/(\d+)\/(extended|episodes)(.*)$/.exec(path))) {
        const movie = m[1] === "movies",
          x = (movie ? M : T).find((y) => rec(y, movie).id === +m[2]);
        if (!x) return send(404, { message: "Not found" });
        if (m[3] === "extended") return ok(rec(x, movie));
        const titles = m[4].endsWith("/hun") ? (x[6] ?? []) : x[5];
        return ok({
          episodes: [1, 2].flatMap((s) =>
            titles.map((name, i) => ({ seasonNumber: s, number: i + 1, name, aired: `200${7 + s}-01-2${i}` })),
          ),
        });
      }
      return send(404, {});
    }
    if (p.startsWith("/os/")) {
      if (q.headers["api-key"] !== "os-key") return send(403, { message: "You cannot consume this service" });
      const sub = (id, language, release, x = {}) => ({
        attributes: {
          language,
          release,
          download_count: 1200,
          ratings: 8,
          uploader: { name: "teszt" },
          feature_details: { title: g("query") ?? "", year: 1999 },
          files: [{ file_id: id, file_name: `${release}.srt` }],
          ...x,
        },
      });
      if (p === "/os/infos/formats") return send(200, { data: {} });
      if (p === "/os/login")
        return JSON.parse(body).password === "pw"
          ? send(200, { token: "tok" })
          : send(401, { message: "Error, invalid username/password" });
      if (p === "/os/infos/user") return send(200, { data: { remaining_downloads: 20 } });
      if (p === "/os/subtitles")
        return send(200, {
          data: g("query")?.includes("semmi")
            ? []
            : [
                sub(11, "hu", "The.Matrix.1999.720p.BRRip.x264", { moviehash_match: true }),
                sub(12, "hu", "The.Matrix.1999.DVDRip", { machine_translated: true }),
                sub(13, "en", "The.Matrix.1999.720p", { hearing_impaired: true }),
              ].filter((s) => (g("languages") ?? "").includes(s.attributes.language)),
        });
      if (p === "/os/download")
        return q.headers.authorization === "Bearer tok"
          ? send(200, {
              link: `http://127.0.0.1:${srv.address().port}/file/${JSON.parse(body).file_id}`,
              file_name: "x.srt",
              remaining: 19,
            })
          : send(401, { message: "login" });
    }
    if (p.startsWith("/file/")) {
      r.writeHead(200);
      return r.end(
        Buffer.from(
          "1\r\n00:00:01,000 --> 00:00:03,000\r\n\xc1rv\xedzt\xfbr\xf5 t\xfck\xf6rf\xfar\xf3g\xe9p\r\n",
          "latin1",
        ),
      );
    }
    send(404, {});
  });
  return new Promise((ok) =>
    srv.listen(port, "127.0.0.1", () => ok({ srv, url: `http://127.0.0.1:${srv.address().port}` })),
  );
}
