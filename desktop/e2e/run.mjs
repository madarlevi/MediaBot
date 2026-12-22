// End-to-end tests against the real executable: node desktop/e2e/run.mjs <exe> [scenario…]
// Every scenario has its own app instance, data directory, media folder and mock server, so they run side by side.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { launch, sleep, until } from "./app.mjs";
import * as mock from "./mock.mjs";
const [exe, ...only] = process.argv.slice(2);
// MEDIABOT_E2E_DIR keeps personal folder names out of published screenshots
const root = path.resolve(process.env.MEDIABOT_E2E_DIR ?? "testdata/e2e"),
  shots = path.resolve(process.env.MEDIABOT_SHOTS ?? "testdata/shots"),
  seed = path.resolve("testdata/seed.mkv");
if (!fs.existsSync(seed)) execFileSync("python", ["tools/make-fixtures.py"]);
const ls = (d) =>
  fs
    .readdirSync(d, { recursive: true })
    .map(String)
    .filter((f) => !fs.statSync(path.join(d, f)).isDirectory())
    .map((f) => f.replaceAll("\\", "/"))
    .sort();
const results = [];
async function scenario(name, body) {
  if (only.length && !only.includes(name)) return;
  const dir = path.join(root, name),
    media = path.join(dir, "media"),
    data = path.join(dir, "data");
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  fs.mkdirSync(media, { recursive: true });
  fs.mkdirSync(data);
  const m = await mock.start();
  const env = {
    MEDIABOT_TMDB_URL: `${m.url}/3`,
    MEDIABOT_OS_URL: `${m.url}/os`,
    MEDIABOT_TVDB_URL: `${m.url}/tvdb`,
    MEDIABOT_TMDBKEY: "test-key",
    MEDIABOT_OSKEY: "os-key",
    MEDIABOT_OSUSER: "u",
    MEDIABOT_OSPASS: "pw",
  };
  let app;
  const ctx = {
    dir,
    media,
    data,
    files: () => ls(media),
    add: (n, content) => {
      const p = path.join(media, n);
      fs.mkdirSync(path.dirname(p), { recursive: true });
      if (content == null) fs.copyFileSync(seed, p);
      else fs.writeFileSync(p, content);
      return p;
    },
    start: async (x = {}) => (app = ctx.app = await launch(exe, data, { ...env, ...x })),
    step: async (what, f) => {
      const t = Date.now();
      try {
        await f(ctx.app);
        results.push([name, what, true, Date.now() - t]);
        console.log(`ok   ${name}: ${what} (${Date.now() - t} ms)`);
      } catch (e) {
        results.push([name, what, false]);
        console.log(`FAIL ${name}: ${what}\n     ${e.message.split("\n").slice(0, 14).join("\n     ")}`);
        await app?.shot(path.join(root, `fail-${name}.png`)).catch(() => {});
        throw e;
      }
    },
  };
  try {
    await body(ctx);
    assert.equal(app.errors(), "", "error output");
  } catch (e) {
    if (!results.some((r) => r[0] === name && !r[2])) {
      results.push([name, "scenario", false]);
      console.log(`FAIL ${name}: ${e.message}`);
    }
  }
  await app?.close();
  m.srv.close();
  m.srv.closeAllConnections();
}

const rename = () =>
  scenario("rename", async (c) => {
    for (const f of [
      "Inception.2010.1080p.BluRay.x264-GRP.mkv",
      "The.Matrix.1999.720p.BRRip.x264.mkv",
      "Macskafogó (1986).mkv",
      "Dune.mkv",
      "Breaking.Bad.S01E01.720p.HDTV.x264.mkv",
      "Breaking.Bad.S01E02.720p.HDTV.x264.mkv",
      "Game.of.Thrones.S01E01E02.1080p.mkv",
      "The Office US - 2x04 - The Fire.mkv",
      "Zzyzx.Unknown.Thing.2020.mkv",
    ])
      c.add(f);
    c.add("The.Matrix.1999.720p.BRRip.x264.hu.srt", "1\n00:00:01,000 --> 00:00:02,000\nÁrvíztűrő\n");
    const before = c.files();
    await c.start({ MEDIABOT_TVDBKEY: "tvdb-key" });
    await c.step("starts empty", async (a) => {
      assert.deepEqual(await a.rows("Eredeti fájlok"), []);
      await a.shot(`${shots}/rename-empty.png`);
    });
    await c.step("load menu opens", async (a) => {
      await a.click("Betöltés");
      await a.at("Mappa kiválasztása");
      await a.shot(`${shots}/load-menu.png`);
      await a.key("Escape");
    });
    await c.step("drop a folder", async (a) => {
      await a.drop([c.media]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 10, "10 rows");
    });
    await c.step("lists follow the keyboard", async (a) => {
      const state = async (f) => (await a.items("Eredeti fájlok")).map(f);
      await a.row("Eredeti fájlok", 0);
      await a.key("ArrowDown");
      await a.key("ArrowDown");
      await until(async () => (await state((e) => e.sel)).indexOf(true) === 2, "third row selected");
      await a.key("Space");
      const checks = async () => (await a.tree()).filter((e) => e.type === "CheckBox").map((e) => e.check);
      await until(async () => (await checks()).indexOf(false) === 2, "third row unchecked");
      await a.key("Space");
      await until(async () => !(await checks()).includes(false), "checked again");
      await a.key("Delete");
      await until(async () => (await a.rows("Eredeti fájlok")).length === 9, "row removed from the list");
      assert.deepEqual(c.files(), before);
      await a.drop([c.media]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 10, "10 rows again");
    });
    await c.step("match; nothing found: asks for another title or an ID", async (a) => {
      await a.click("Párosítás");
      await a.see("Ezekhez a fájlokhoz nincs találat");
      await a.see("Zzyzx.Unknown.Thing.2020");
      await a.fill("ID vagy link", "nem-azonosító");
      await a.click("Keresés");
      await a.see("Ez nem ismert azonosító");
      await a.fill("ID vagy link", "https://www.imdb.com/title/tt0133093/");
      await a.click("Keresés");
      await until(async () => (await a.rows("Találatok")).some((r) => r.includes("1999")), "by IMDb link");
      await a.shot(`${shots}/not-found-id.png`);
      await a.click("Kihagy");
    });
    await c.step("ambiguous title asks with years", async (a) => {
      await a.see("Ezek a fájlok nem azonosíthatók");
      const r = await a.rows("Találatok");
      assert.match(r.join("|"), /2021/);
      assert.match(r.join("|"), /1984/);
      await a.shot(`${shots}/disambiguation.png`);
      await a.row(
        "Találatok",
        r.findIndex((x) => x.includes("2021")),
      );
      await a.click("Kiválaszt");
      await a.idle();
      await a.see("Dűne (2021)");
    });
    await c.step("names are right, unknown is reported", async (a) => {
      const r = (await a.rows("Új nevek")).join("\n");
      for (const n of [
        "Eredet (2010)",
        "Mátrix (1999)",
        "Macskafogó (1986)",
        "Breaking Bad – Totál szívás - S01E01 - Egyenesen át",
        "S01E02 - Cat's in the Bag",
        "Trónok harca - S01E01-E02 - Közeleg a tél",
        "Az iroda - S02E04 - The Fire",
        "Nincs találat",
      ])
        assert.ok(r.includes(n), `${n} missing in\n${r}`);
      await a.row("Eredeti fájlok", 4);
      await a.shot(`${shots}/rename-matched.png`);
    });
    await c.step("inspector shows metadata and media", async (a) => {
      await a.click("Részletek");
      await a.click("Metaadatok");
      await a.see("Rendező");
      await a.shot(`${shots}/inspector-metadata.png`);
      await a.click("Média");
      await a.see("1280×720");
      await a.shot(`${shots}/inspector-media.png`);
      await a.click("Részletek");
    });
    await c.step("format editor previews live and rejects bad syntax", async (a) => {
      await a.click("Formátum szerkesztése");
      await a.see("Példák");
      await a.fill("Formátum", "{n.space('.')");
      await until(async () => !(await a.at("Formátum használata")).on, "disabled");
      await a.fill("Formátum", "{n.ascii().space('.')}.{y}< {vf}>");
      await until(
        async () => (await a.tree()).some((e) => e.type === "Text" && /^\S+\.\d{4} (720|1080)p$/.test(e.name)),
        "preview",
      );
      await a.shot(`${shots}/format-editor.png`);
      await a.fill("Formátum neve", "Saját kiadás");
      await a.click("Formátum mentése");
      await until(async () => (await a.value("Mentett formátumok")) === "Saját kiadás", "saved format selected");
      await a.fill("Formátum", "{n}");
      await a.pick("Mentett formátumok", "Release");
      await until(async () => (await a.value("Formátum")).startsWith("{n.ascii()"), "built-in format");
      await a.pick("Mentett formátumok", "Saját kiadás");
      await until(async () => (await a.value("Formátum")) === "{n.ascii().space('.')}.{y}< {vf}>", "own format back");
      await a.shot(`${shots}/format-saved.png`);
      await a.click("Sorozatepizód");
      await until(async () => (await a.value("Mentett formátumok")) === "Válassz…", "series have their own list");
      await a.click("Film");
      await a.click("Mégse");
    });
    await c.step("cancelled confirmation changes nothing", async (a) => {
      await a.click("Átnevezés", { where: "big" });
      await a.see("Megerősítés");
      await a.shot(`${shots}/confirm.png`);
      await a.click("Mégse");
      assert.deepEqual(c.files(), before);
    });
    await c.step("rename", async (a) => {
      await a.click("Átnevezés", { where: "big" });
      await a.click("Indítás");
      await a.see("fájl feldolgozva");
      await a.idle();
      const f = c.files();
      for (const n of [
        "Eredet (2010).mkv",
        "Mátrix (1999).mkv",
        "Mátrix (1999).hu.srt",
        "Dűne (2021).mkv",
        "Zzyzx.Unknown.Thing.2020.mkv",
        "Trónok harca - S01E01-E02 - Közeleg a tél & A királyi út.mkv",
      ])
        assert.ok(f.includes(n), `${n} missing in ${f.join(", ")}`);
      assert.equal(f.length, before.length);
    });
    await c.step("history and undo restore everything", async (a) => {
      await a.click("Előzmények");
      await a.see("feldolgozva 1 műveletben");
      await a.shot(`${shots}/history.png`);
      await a.click("Művelet visszavonása");
      await a.see("Visszaállítsam");
      await a.shot(`${shots}/undo-confirm.png`);
      await a.click("Művelet visszavonása");
      await a.see("Visszavonva");
      await a.idle();
      assert.deepEqual(c.files(), before);
      await a.click("Bezárás");
    });
    await c.step("collision with an existing file is refused, file untouched", async (a) => {
      c.add("Eredet (2010).mkv", "existing");
      await a.click("Lista ürítése");
      await a.drop([
        path.join(c.media, "Inception.2010.1080p.BluRay.x264-GRP.mkv"),
        path.join(c.media, "The.Matrix.1999.720p.BRRip.x264.mkv"),
      ]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 2, "2 rows");
      await a.click("Párosítás");
      await a.idle();
      await a.see("Már létezik ilyen nevű fájl");
      await a.click("Átnevezés", { where: "big" });
      await a.see("nem dolgozható fel");
      await a.shot(`${shots}/conflicts.png`);
      await a.click("Ezek kihagyása és folytatás");
      await a.see("fájl feldolgozva");
      await a.idle();
      assert.equal(fs.readFileSync(path.join(c.media, "Eredet (2010).mkv"), "utf8"), "existing");
      assert.ok(c.files().includes("Mátrix (1999).mkv"));
      assert.ok(c.files().includes("Inception.2010.1080p.BluRay.x264-GRP.mkv"));
    });
    await c.step("manual match and manual name", async (a) => {
      await a.click("Lista ürítése");
      await a.drop([path.join(c.media, "Zzyzx.Unknown.Thing.2020.mkv")]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 1, "1 row");
      await a.row("Eredeti fájlok", 0);
      await a.click("Találat módosítása");
      await a.fill("Cím", "tmdb:62");
      await a.click("Keresés");
      await until(async () => (await a.rows("Találatok")).some((r) => r.includes("1968")), "by id");
      await a.click("Kiválaszt");
      await a.idle();
      await a.see("2001 - Űrodüsszeia (1968)").catch(() => a.see("2001"));
      await a.row("Eredeti fájlok", 0);
      await a.key("F2");
      await a.fill("Új név", "Saját: név?");
      await a.click("OK");
      await until(async () => /Saját/.test((await a.rows("Új nevek"))[0]), "override");
      const n = (await a.rows("Új nevek"))[0];
      assert.ok(!/[:?]/.test(n), n);
    });
    await c.step("Shift + match: own title, series mode, TheTVDB, ID", async (a) => {
      await a.click("Lista ürítése");
      await a.drop([path.join(c.media, "Breaking.Bad.S01E01.720p.HDTV.x264.mkv"), path.join(c.media, "Zzyzx.Unknown.Thing.2020.mkv")]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 2, "2 rows");
      await a.shift(() => a.click("Párosítás"));
      await a.see("Melyik címhez tartoznak");
      await until(async () => (await a.rows("Találatok")).length === 1, "own title searched");
      await a.shot(`${shots}/shift-title.png`);
      await a.pick("Szolgáltató", "TheTVDB");
      await until(async () => (await a.rows("Találatok")).some((r) => r.includes("TVDB: Breaking Bad")), "found on TheTVDB");
      await a.shot(`${shots}/match-tvdb.png`);
      await a.click("Kiválaszt");
      await a.see("Zzyzx.Unknown.Thing.2020");
      await a.fill("Cím", "Firefly");
      await a.pick("Mód", "Sorozatepizód");
      await until(async () => (await a.rows("Találatok")).some((r) => r.includes("2002")), "series by title");
      await a.fill("ID vagy link", "tt0303461");
      await a.pick("Szolgáltató", "TheTVDB");
      await until(async () => (await a.rows("Találatok")).some((r) => r.includes("TVDB: Firefly")), "IMDb id on TheTVDB");
      await a.fill("Epizód(ok)", "2");
      await a.click("Kiválaszt");
      await a.idle();
      const r = (await a.rows("Új nevek")).join("\n");
      assert.match(r, /Breaking Bad – Totál szívás - S01E01 - Egyenesen át/);
      assert.match(r, /Firefly - S01E02 - The Train Job/);
      assert.ok(mock.log.some((l) => l.includes("/tvdb/series/71396/extended")));
    });
    await c.step("without Shift nothing is asked; film mode on TheTVDB", async (a) => {
      await a.click("Lista ürítése");
      await a.drop([path.join(c.media, "Inception.2010.1080p.BluRay.x264-GRP.mkv")]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 1, "1 row");
      await a.click("Adatok lekérése");
      await a.shot(`${shots}/fetch-menu.png`);
      await a.click("TheTVDB");
      await a.idle();
      await until(async () => (await a.rows("Új nevek"))[0].includes("Eredet (2010)"), "film from TheTVDB");
      assert.ok(mock.log.some((l) => l.includes("/tvdb/movies/117205/extended")));
    });
    await c.step("copy into folders with a preset, original kept", async (a) => {
      await a.click("Lista ürítése");
      await a.drop([path.join(c.media, "Breaking.Bad.S01E01.720p.HDTV.x264.mkv")]);
      await until(async () => (await a.rows("Eredeti fájlok")).length === 1, "1 row");
      await a.click("Sablonok");
      await a.shot(`${shots}/presets-menu.png`);
      await a.click("Plex – sorozatok");
      await a.idle();
      await a.see("Season 01");
      await a.click("Áthelyezés", { nth: 1 });
      await a.click("Másolás");
      await a.idle();
      await sleep(300);
      await a.shot(`${shots}/organize-copy.png`);
      await a.click("Másolás", { where: "big" });
      await a.click("Indítás");
      await a.see("1 fájl feldolgozva");
      await a.idle();
      assert.ok(
        c
          .files()
          .includes(
            "TV Shows/Breaking Bad – Totál szívás (2008)/Season 01/Breaking Bad – Totál szívás - S01E01 - Egyenesen át.mkv",
          ),
        c.files().join(),
      );
      assert.ok(c.files().includes("Breaking.Bad.S01E01.720p.HDTV.x264.mkv"));
    });
    await c.step("preset editor creates a preset", async (a) => {
      await a.click("Sablonok");
      await a.click("Sablonok szerkesztése");
      await a.click("Új sablon");
      await a.fill("Név", "Saját sablon");
      await a.shot(`${shots}/preset-editor.png`);
      await a.click("Mentés");
      await a.click("Sablonok");
      await a.at("Saját sablon");
      await a.key("Escape");
    });
    await c.step("settings and history survive a restart", async (a) => {
      await sleep(400);
      await a.close();
      const b = await c.start();
      await b.click("Formátum szerkesztése");
      await b.pick("Mentett formátumok", "Saját kiadás");
      await b.click("Formátum törlése");
      await b.see("Töröljem a mentett formátumot");
      await b.click("Formátum törlése");
      await until(async () => (await b.value("Mentett formátumok")) === "Válassz…", "format deleted");
      await b.click("Mégse");
      await b.at("Másolás", { where: "big" });
      await b.click("Előzmények");
      await b.see("3 műveletben");
      await b.key("Escape");
      await b.click("Sablonok");
      await b.at("Saját sablon");
    });
  });

const tools = () =>
  scenario("tools", async (c) => {
    const v = c.add("The.Matrix.1999.720p.BRRip.x264.mkv");
    c.add("Dune.2021.mkv");
    c.add("másolat/Dune copy.mkv");
    fs.appendFileSync(v, "x");
    await c.start();
    const nav = (a, n) => a.click(n, { type: ["TabItem"] });
    await c.step("episodes list in Hungarian with English fallback", async (a) => {
      await nav(a, "Epizódok");
      await a.fill("Sorozat címe", "Breaking Bad");
      await a.key("Enter");
      await a.see("1x01 - Egyenesen át");
      await a.see("1x02 - Cat's in the Bag...");
      await a.shot(`${shots}/episodes.png`);
    });
    await c.step("typing in a field: letters, caret, delete", async (a) => {
      const box = await a.at("Sorozat címe", { type: ["Edit"] });
      await a.fill("Sorozat címe", "");
      await a.mouse([box.x + 40, box.y + 10]);
      for (const k of ["A", "B", "C", "Left", "D", "Backspace", "E"])
        await a.send("key", { Left: 37, Backspace: 8 }[k] ?? k.charCodeAt(0), k === "Left" ? 1 : 0);
      await until(async () => (await a.value("Sorozat címe")).toLowerCase() === "abec", "typed text");
    });
    await c.step("without a key TheTVDB explains itself", async (a) => {
      await a.pick("Szolgáltató", "TheTVDB");
      await a.fill("Sorozat címe", "Firefly");
      await a.key("Enter");
      await a.see("TheTVDB");
      await until(async () => /TheTVDB.*(nincs|kulcs|beállít)/i.test(await a.text()), "message about the key");
      await a.pick("Szolgáltató", "TMDB");
    });
    await c.step("two shows with one name can be told apart", async (a) => {
      await a.fill("Sorozat címe", "The Office");
      await a.key("Enter");
      await until(async () => (await a.rows("Találatok")).length === 2, "2 shows");
      assert.match((await a.rows("Találatok")).join(), /2005.*US.*2001.*GB|2001.*GB.*2005.*US/);
      await a.click("Mégse");
    });
    await c.step("subtitle search, hash match first, download as UTF-8", async (a) => {
      await nav(a, "Feliratok");
      await a.drop([c.media]);
      await until(async () => (await a.rows("Videók")).length === 3, "videos");
      const i = (await a.rows("Videók")).findIndex((r) => r.includes("Matrix"));
      await a.row("Videók", i, { n: 2 });
      await until(async () => (await a.rows("Találatok")).length === 3, "subs");
      const r = await a.rows("Találatok");
      assert.match(r[0], /pontos fájlegyezés/);
      assert.match(r[1], /gépi fordítás/);
      await a.shot(`${shots}/subtitles.png`);
      await a.click("Letöltés");
      await a.see("Mentve:");
      const s = fs.readFileSync(path.join(c.media, "The.Matrix.1999.720p.BRRip.x264.hu.srt"), "utf8");
      assert.match(s, /Árvíztűrő tükörfúrógép/);
      assert.ok(mock.log.some((l) => l.includes("moviehash=")));
    });
    await c.step("second download never overwrites", async (a) => {
      const p = path.join(c.media, "The.Matrix.1999.720p.BRRip.x264.hu.srt");
      fs.writeFileSync(p, "mine");
      await a.click("Letöltés");
      await until(() => c.files().filter((f) => f.endsWith(".srt")).length === 2, "second file");
      assert.equal(fs.readFileSync(p, "utf8"), "mine");
    });
    await c.step("batch subtitles ask first", async (a) => {
      await a.click("Legjobb letöltése");
      await a.see("napi keretbe");
      await a.click("Mégse");
      assert.equal(c.files().filter((f) => f.endsWith(".srt")).length, 2);
    });
    await c.step("checksums and verification detect a change", async (a) => {
      await nav(a, "Ellenőrzés");
      await a.drop([path.join(c.media, "Dune.2021.mkv")]);
      await until(async () => (await a.rows("Ellenőrzés")).length === 1, "row");
      const h = (await a.rows("Ellenőrzés"))[0].split(" ").pop();
      const w = execFileSync("python", [
        "-c",
        "import zlib,sys;print('%08x'%zlib.crc32(open(sys.argv[1],'rb').read()))",
        path.join(c.media, "Dune.2021.mkv"),
      ])
        .toString()
        .trim();
      assert.equal(h.toLowerCase(), w);
      const sfv = c.add(
        "check.sfv",
        `Dune.2021.mkv ${w}\r\nThe.Matrix.1999.720p.BRRip.x264.mkv 00000000\r\nhiányzik.mkv 11111111\r\n`,
      );
      await a.drop([sfv]);
      await until(async () => (await a.rows("Ellenőrzés")).length === 3, "3 rows");
      assert.match((await a.rows("Ellenőrzés"))[1], /≠/);
      await a.shot(`${shots}/checksums.png`);
    });
    await c.step("duplicates", async (a) => {
      await nav(a, "Szűrő");
      await a.drop([c.media]);
      await a.see("*.mkv");
      await a.shot(`${shots}/filter-types.png`);
      await a.click("Duplikátumok");
      await a.click("Duplikátumok keresése");
      await a.see("2 példány");
      await a.see("1 csoport");
      await a.shot(`${shots}/duplicates.png`);
    });
    await c.step("media info table", async (a) => {
      await a.click("Médiaadatok");
      await a.click("Médiaadatok beolvasása");
      await a.see("1280×720");
      await a.shot(`${shots}/media-info.png`);
    });
    await c.step("list generator", async (a) => {
      await nav(a, "Lista");
      await a.see("Lista - 01");
      await a.fill("Formátum", "{i.pad(3)}. rész");
      await a.see("012. rész");
      await a.shot(`${shots}/list.png`);
    });
    await c.step("batch download fills only the missing subtitles", async (a) => {
      const had = c.files().filter((f) => f.endsWith(".srt"));
      await nav(a, "Feliratok");
      await a.click("Legjobb letöltése minden hiányzóhoz");
      await a.see("2 videóhoz");
      await a.click("Indítás");
      await a.see("2 letöltve, 0 nincs találat, 0 hiba");
      await a.idle();
      const now = c.files().filter((f) => f.endsWith(".srt"));
      assert.deepEqual(
        now.filter((f) => !had.includes(f)),
        ["Dune.2021.hu.srt", "másolat/Dune copy.hu.srt"],
      );
    });
    await c.step("settings: connection tests and secrets", async (a) => {
      await nav(a, "Beállítások");
      await a.shot(`${shots}/settings-general.png`);
      await a.click("Szolgáltatók");
      await a.click("Mentés és teszt");
      await a.see("A kapcsolat működik");
      await a.fill("TheTVDB API-kulcs", "wrong");
      await a.click("Mentés és teszt", { nth: 1 });
      await a.see("elutasította a kulcsot");
      await a.fill("TheTVDB API-kulcs", "tvdb-key");
      await a.click("Mentés és teszt", { nth: 1 });
      await until(async () => (await a.text()).split("A kapcsolat működik").length > 2, "both services work");
      await until(async () => !(await a.text()).includes("Nincs beállítva: TheTVDB"), "old message gone", 12000);
      await a.shot(`${shots}/settings-providers.png`);
      await a.scroll(580, 500, -1200);
      await a.click("Mentés és teszt", { nth: 2 });
      await a.see("ma még 20 letöltés");
      await a.scroll(580, 500, 1200);
      await a.fill("TMDB API-kulcs", "bad-key");
      await a.click("Mentés és teszt");
      await a.see("elutasította a kulcsot");
      assert.ok(!/test-key|bad-key|tvdb-key/.test(JSON.stringify(await a.tree())));
    });
    await c.step("series from TheTVDB on the episodes page", async (a) => {
      await nav(a, "Epizódok");
      await a.pick("Szolgáltató", "TheTVDB");
      await a.fill("Sorozat címe", "Firefly");
      await a.key("Enter");
      await a.see("1x02 - The Train Job");
      await nav(a, "Beállítások");
    });
    await c.step("removing the keys brings back the setup notice; about page", async (a) => {
      for (const s of ["TMDB", "TheTVDB"]) {
        await until(async () => (await a.get("Eltávolítás", { nth: s === "TMDB" ? 0 : 1 }))?.on, "remove button");
        await a.click("Eltávolítás", { nth: s === "TMDB" ? 0 : 1 });
        await a.see(`Töröljem a(z) ${s}`);
        await a.click("Eltávolítás");
        await until(async () => !(await a.text()).includes("Töröljem"), "answered");
      }
      await a.see("Kulcs eltávolítva");
      await a.click("Névjegy");
      await a.see("Verzió");
      await a.see("TMDB API-t használja");
      await a.shot(`${shots}/about.png`);
      await nav(a, "Átnevezés");
      await a.see("Még egy lépés");
      await a.shot(`${shots}/first-run.png`);
      await a.click("Kulcsok megadása");
      await a.see("TMDB API-kulcs");
    });
    await c.step("English interface", async (a) => {
      await a.click("Általános");
      await a.pick("Felület nyelve", "English");
      await a.see("Interface language");
      await nav(a, "Rename");
      await a.see("Original Files");
      await a.shot(`${shots}/rename-english.png`);
    });
  });

const scale = () =>
  scenario("scale", async (c) => {
    const big = path.join(c.media, "big");
    fs.mkdirSync(big);
    for (let i = 0; i < 10000; i++)
      fs.writeFileSync(
        path.join(big, `${i % 2 ? "Breaking.Bad" : "Firefly"}.S01E0${1 + (i % 2)}.v${String(i).padStart(5, "0")}.mkv`),
        "",
      );
    await c.start();
    let gap;
    const moved = () => fs.readdirSync(big).filter((f) => / - S01E0/.test(f)).length;
    const underway = () => until(() => moved() > 200, "batch under way", 20000);
    await c.step("10,000 files load and match without freezing the UI", async (a) => {
      await a.send("gap");
      await a.drop([big]);
      await a.see("10000 fájl", 30000);
      await a.click("Párosítás");
      await a.see("10000 / 10000 azonosítva", 60000);
      await a.idle(60000);
      gap = await a.send("gap");
      console.log(`     longest UI pause ${gap} ms, rows drawn ${(await a.items("Eredeti fájlok")).length}`);
      assert.ok(gap < 1500, `UI blocked for ${gap} ms`);
    });
    await c.step("duplicate targets are all flagged", async (a) => {
      await a.see("Több fájl kapná ugyanezt a nevet", 30000);
      await a.shot(`${shots}/scale-10000.png`);
    });
    await c.step("the reason stays readable in the smallest window", async (a) => {
      const reason = async () => (await a.tree()).find((e) => e.name.includes("Több fájl kapná"));
      const before = (await a.list("Új nevek")).w;
      await a.send("size", 976, 640);
      await until(async () => (await a.list("Új nevek")).w < before || before < 400, "smaller");
      assert.ok((await reason())?.w >= 100, `reason is ${(await reason())?.w} pixels wide`);
      await a.shot("testdata/shots/small-window.png");
    });
    await c.step("unique names, rename 10,000, cancel midway, report is exact, undo", async (a) => {
      await a.click("Formátum szerkesztése");
      await a.click("Sorozatepizód");
      await a.fill("Formátum", "{n} - {s00e00} {fn}");
      await a.click("Formátum használata");
      await a.idle();
      await until(async () => !(await a.text()).includes("Több fájl kapná"), "no conflicts", 30000);
      await a.click("Átnevezés", { where: "big" });
      await a.click("Indítás");
      await a.at("Mégse", { where: "status" });
      await underway();
      await a.click("Mégse", { where: "status" });
      await a.see("Eredmény", 30000);
      const t = await a.text();
      const [, d, s] = /(\d+) kész, 0 hibás, (\d+) kihagyva/.exec(t).map(Number);
      const real = fs.readdirSync(big).filter((f) => / - S01E0/.test(f)).length;
      console.log(`     cancelled after ${d}, skipped ${s}, on disk ${real}`);
      assert.equal(d, real);
      assert.equal(d + s, 10000);
      assert.ok(d > 0 && d < 10000);
      await a.shot(`${shots}/partial-result.png`);
      await a.click("Bezárás");
      await a.click("Előzmények");
      await a.click("Művelet visszavonása");
      await a.see("Visszaállítsam");
      await a.click("Művelet visszavonása");
      await a.see("Visszavonva", 60000);
      assert.equal(fs.readdirSync(big).filter((f) => / - S01E0/.test(f)).length, 0);
      await a.click("Bezárás");
    });
    await c.step("killed mid-batch: next start reconciles and can undo", async (a) => {
      await a.click("Átnevezés", { where: "big" });
      await a.click("Indítás");
      await a.at("Mégse", { where: "status" });
      await underway();
      a.child.kill();
      await new Promise((r) => a.child.once("exit", r));
      await sleep(500);
      const n = moved();
      const b = await c.start();
      await b.see("félbeszakadt");
      await b.click("Előzmények");
      const row = (
        await until(async () => {
          const r = await b.rows("Műveletek");
          return r.length && r;
        }, "history rows")
      )[0];
      console.log(`     on disk ${n}, journal: ${row}`);
      assert.ok(n > 0 && n < 10000);
      assert.ok(row.includes(` ${n}/`), row);
      await b.click("Művelet visszavonása");
      await b.see("Visszaállítsam");
      await b.click("Művelet visszavonása");
      await b.see("Visszavonva", 60000);
      assert.equal(fs.readdirSync(big).filter((f) => / - S01E0/.test(f)).length, 0);
      await b.click("Bezárás");
    });
    await c.step("network path (admin share)", async () => {
      const a = c.app,
        p = c.add("Inception.2010.mkv"),
        unc = `\\\\localhost\\${p[0]}$${p.slice(2)}`;
      if (!fs.existsSync(unc)) {
        console.log("     SKIPPED: \\\\localhost admin share is not available");
        return;
      }
      await a.drop([unc]);
      await until(async () => (await a.rows("Eredeti fájlok"))[0]?.includes("Inception"), "row");
      await a.click("Párosítás");
      await a.idle();
      await a.see("Eredet (2010)");
      await a.click("Átnevezés", { where: "big" });
      await a.click("Indítás");
      await a.see("1 fájl feldolgozva");
      assert.ok(fs.existsSync(path.join(c.media, "Eredet (2010).mkv")));
      console.log("     renamed over UNC");
    });
  });

// Only on request (`run.mjs <exe> trash`): it leaves one tiny file in the real Recycle Bin.
const trash = () =>
  !only.includes("trash")
    ? null
    : scenario("trash", async (c) => {
        c.add("Inception.2010.mkv", "tiny");
        await c.start();
        await c.step("undoing a copy sends it to the Recycle Bin and keeps the original", async (a) => {
          await a.drop([c.media]);
          await until(async () => (await a.rows("Eredeti fájlok")).length === 1, "row");
          await a.click("Átnevezés", { nth: 2 });
          await a.click("Másolás");
          await a.click("Párosítás");
          await a.idle();
          await a.click("Másolás", { where: "big" });
          await a.click("Indítás");
          await a.see("1 fájl feldolgozva");
          assert.equal(c.files().length, 2);
          await a.click("Előzmények");
          await a.click("Művelet visszavonása");
          await a.see("Visszaállítsam");
          await a.click("Művelet visszavonása");
          await a.see("Visszavonva");
          assert.deepEqual(c.files(), ["Inception.2010.mkv"]);
        });
      });

const t0 = Date.now();
await Promise.all([rename(), tools(), scale(), trash()]);
const bad = results.filter((r) => !r[2]).length;
console.log(`\n${results.length - bad} passed, ${bad} failed in ${((Date.now() - t0) / 1000).toFixed(1)} s`);
process.exit(bad ? 1 : 0);
