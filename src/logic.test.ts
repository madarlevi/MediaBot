import { describe, expect, it } from "vitest";
import { dict, translator, type Key } from "./i18n";
import {
  addFiles,
  ambiguousGroups,
  applyResults,
  defaults,
  epLabel,
  fmtDuration,
  fmtSize,
  loadSettings,
  newRow,
  parseEpisodes,
  selectIndex,
  summarize,
  usesProbe,
} from "./logic";
import { file, info } from "./fixtures";

describe("i18n", () => {
  it("has every text in both languages with the same placeholders", () => {
    const ph = (s: string) => (s.match(/\{\w*\}/g) ?? []).sort();
    for (const k of Object.keys(dict.en) as Key[]) {
      expect(dict.hu[k], k).toBeTruthy();
      expect(ph(dict.hu[k]), k).toEqual(ph(dict.en[k]));
    }
    expect(Object.keys(dict.hu)).toHaveLength(Object.keys(dict.en).length);
  });
  it("fills placeholders and keeps literal braces", () => {
    expect(translator("hu")("filesLoaded", { n: 3 })).toBe("3 fájl");
    expect(translator("en")("syntaxHelp")).toContain("{ }");
  });
});
describe("rows", () => {
  it("ignores files that are already loaded, regardless of case", () =>
    expect(
      addFiles([newRow(file("D:\\a.mkv"))], [file("d:\\A.MKV"), file("D:\\b.mkv"), file("D:\\b.mkv")]),
    ).toHaveLength(2));
  it("a new match replaces a manual name; a miss clears the old match", () => {
    const r = { ...newRow(file("a.mkv")), override: "x", info: info() };
    expect(
      applyResults([r], [{ status: "matched", path: "a.mkv", info: info(), confidence: 0.9, confirmed: false }])[0],
    ).toMatchObject({ override: null, confidence: 0.9 });
    expect(applyResults([r], [{ status: "notFound", path: "a.mkv", query: "a" }])[0]).toMatchObject({
      info: null,
      preview: null,
    });
  });
  it("asks once per title", () => {
    const amb = (path: string, query: string) => ({
      ...newRow(file(path)),
      result: { status: "ambiguous" as const, path, query, candidates: [] },
    });
    expect(
      ambiguousGroups([amb("a", "The Office"), amb("b", "The Office"), amb("c", "Dune")]).map((g) => g.files.length),
    ).toEqual([2, 1]);
  });
  it("only counts checked rows with a ready preview as work", () => {
    const row = (status: "ready" | "conflict" | "unchanged" | "invalid", checked = true) => ({
      ...newRow(file(status)),
      checked,
      preview: { name: "n", target: "t", status, reason: null },
    });
    const s = summarize([
      row("ready"),
      row("ready", false),
      row("conflict"),
      row("invalid"),
      row("unchanged"),
      newRow(file("x")),
    ]);
    expect([s.ready.length, s.bad.length, s.unchanged, s.excluded]).toEqual([1, 2, 1, 2]);
  });
});
describe("selection", () => {
  it("supports click, ctrl and shift", () => {
    expect([...selectIndex(new Set([1]), 1, 4, false, true).sel]).toEqual([1, 2, 3, 4]);
    expect([...selectIndex(new Set([1, 2]), 1, 2, true, false).sel]).toEqual([1]);
    expect([...selectIndex(new Set([1, 2]), 1, 3, false, false).sel]).toEqual([3]);
  });
});
describe("settings", () => {
  it("survives corrupt or mistyped data", () => {
    expect(loadSettings("{")).toEqual(defaults);
    expect(loadSettings(null)).toEqual(defaults);
    expect(loadSettings('{"ui":"en","presets":"x","recursive":1}')).toEqual({ ...defaults, ui: "en" });
  });
});
describe("formatting", () => {
  it("parses episode input", () => {
    expect(parseEpisodes("1, 3-5")).toEqual([1, 3, 4, 5]);
    expect(parseEpisodes("x")).toEqual([]);
  });
  it("formats values", () => {
    expect(fmtSize(0)).toBe("0 B");
    expect(fmtSize(1536)).toBe("1.5 KB");
    expect(fmtDuration(3661)).toBe("1:01:01");
    expect(fmtDuration(59.7)).toBe("0:01:00");
  });
  it("labels multi-episode matches", () =>
    expect(
      epLabel(
        info({
          kind: "episode",
          name: "GoT",
          episodes: [1, 2].map((number) => ({ season: 1, number, title: `T${number}`, airdate: null, overview: "" })),
        }),
      ),
    ).toBe("GoT - 1x01 - T1 & 1x02 - T2"));
  it("knows which formats need ffprobe", () => {
    expect(usesProbe("{n} {vf}")).toBe(true);
    expect(usesProbe("{n} {y}")).toBe(false);
  });
});
