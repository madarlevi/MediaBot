import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { file, info } from "./fixtures";
import type { MediaFile } from "./types";

type Args = Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any
const calls: [string, Args][] = [];
let handlers: Record<string, (a: Args) => unknown>, drop: (e: unknown) => void;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (c: string, a: Args = {}) => {
    calls.push([c, a]);
    if (!handlers[c]) throw { code: "other", message: `unmocked ${c}` };
    return handlers[c]!(a);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: async (f: typeof drop) => {
      drop = f;
      return () => {};
    },
  }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: async () => null, save: async () => null }));
const { default: App } = await import("./App");

const A = file("D:\\m\\Dune.2021.mkv"),
  B = file("D:\\m\\Dune.mkv");
const count = (c: string) => calls.filter((x) => x[0] === c).length;
beforeEach(() => {
  calls.length = 0;
  handlers = {
    settings_get: () => null,
    settings_set: () => null,
    interrupted: () => [],
    secrets_present: () => ({ tmdbKey: true }),
    "plugin:app|version": () => "1.0.0",
    scan_files: () => ({ files: [A, B], errors: [] }),
    match_files: () => [
      { status: "matched", path: A.path, info: info(), confidence: 0.98, confirmed: false },
      {
        status: "ambiguous",
        path: B.path,
        query: "Dune",
        candidates: [2021, 1984].map((year, i) => ({
          id: i + 1,
          kind: "movie",
          name: "Dűne",
          originalName: "Dune",
          year,
          overview: "",
          poster: null,
          country: [],
          votes: 1,
          score: 1,
          aliases: [],
        })),
      },
    ],
    resolve_match: (a) =>
      a.files.map((f: MediaFile) => ({
        status: "matched",
        path: f.path,
        info: info({ year: 1984 }),
        confidence: 1,
        confirmed: true,
      })),
    preview: (a) =>
      a.req.items.map((i: { file: MediaFile; info: ReturnType<typeof info> | null; overrideName: string | null }) => {
        const n = i.overrideName ?? (i.info ? `${i.info.name} (${i.info.year})` : null);
        return n
          ? { name: n, target: `D:\\m\\${n}.mkv`, status: "ready", reason: null }
          : { name: null, target: null, status: null, reason: null };
      }),
    execute: (a) => ({
      batchId: 1,
      status: "done",
      done: a.items.length,
      failed: 0,
      skipped: 0,
      ops: a.items.map((x: object, seq: number) => ({ ...x, seq, status: "done", error: null, size: 1 })),
    }),
  };
});
const start = async () => {
  render(<App />);
  await screen.findByRole("listbox", { name: "Eredeti fájlok" });
  act(() => drop({ payload: { type: "drop", paths: ["D:\\m"] } }));
  await screen.findByText("Dune.2021");
};

it("load → match → disambiguate → confirm → rename, touching nothing before confirmation", async () => {
  await start();
  fireEvent.click(screen.getByRole("button", { name: "Párosítás" }));
  const d = await screen.findByRole("dialog", { name: "TMDB" });
  const opts = within(within(d).getByRole("listbox")).getAllByRole("option");
  expect(opts.map((o) => /\((\d+)\)/.exec(o.textContent!)![1])).toEqual(["2021", "1984"]);
  fireEvent.doubleClick(opts[1]!);
  await waitFor(() =>
    expect(within(screen.getByRole("listbox", { name: "Új nevek" })).getByText("Dűne (1984)")).toBeTruthy(),
  );
  expect(calls.find((c) => c[0] === "resolve_match")![1]).toMatchObject({ id: 2, kind: "movie", remember: true });
  await waitFor(() => expect(document.querySelectorAll<HTMLButtonElement>(".btn.big")[1]!.disabled).toBe(false));
  fireEvent.click(document.querySelectorAll(".btn.big")[1]!);
  expect(count("execute")).toBe(0);
  fireEvent.click(await screen.findByRole("button", { name: "Indítás (2)" }));
  await screen.findByText("2 fájl feldolgozva");
  expect(calls.find((c) => c[0] === "execute")![1]).toMatchObject({
    action: "rename",
    skipConflicts: false,
    items: [
      { source: A.path, target: "D:\\m\\Dűne (2021).mkv" },
      { source: B.path, target: "D:\\m\\Dűne (1984).mkv" },
    ],
  });
  await waitFor(() => expect(screen.queryByText("Dune.2021")).toBeNull());
});
it("previews once per change, not in a loop", async () => {
  await start();
  handlers.match_files = () => [{ status: "matched", path: A.path, info: info(), confidence: 1, confirmed: false }];
  fireEvent.click(screen.getByRole("button", { name: "Párosítás" }));
  await waitFor(() => expect(count("preview")).toBe(1));
  await act(() => new Promise((r) => setTimeout(r, 300)));
  expect(count("preview")).toBe(1);
});
it("shows conflicts and lets the user back out", async () => {
  handlers.preview = (a) =>
    a.req.items.map(() => ({ name: "Dűne", target: "D:\\m\\Dűne.mkv", status: "conflict", reason: "duplicateTarget" }));
  handlers.match_files = () =>
    [A, B].map((f) => ({ status: "matched", path: f.path, info: info(), confidence: 1, confirmed: false }));
  await start();
  fireEvent.click(screen.getByRole("button", { name: "Párosítás" }));
  await waitFor(() => expect(document.querySelectorAll<HTMLButtonElement>(".btn.big")[1]!.disabled).toBe(false));
  fireEvent.click(document.querySelectorAll(".btn.big")[1]!);
  const d = await screen.findByRole("dialog");
  expect(within(d).getAllByText("Több fájl kapná ugyanezt a nevet")).toHaveLength(2);
  expect((within(d).getByRole("button", { name: /Ezek kihagyása/ }) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(within(d).getByRole("button", { name: "Mégse" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(count("execute")).toBe(0);
});
it("explains a missing API key", async () => {
  handlers.match_files = () => {
    throw { code: "notConfigured", message: "TMDB is not configured" };
  };
  await start();
  fireEvent.click(screen.getByRole("button", { name: "Párosítás" }));
  await screen.findByText("Nincs beállítva: TMDB. Nyisd meg a Beállításokat.");
});
it("leads a new user to the key settings, and not once a key is set", async () => {
  handlers.secrets_present = () => ({ tmdbKey: false });
  handlers.secret_set = () => null;
  handlers.test_tmdb = () => null;
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Kulcsok megadása" }));
  handlers.secrets_present = () => ({ tmdbKey: true });
  fireEvent.change(await screen.findByLabelText(/TMDB API-kulcs/), { target: { value: "abc" } });
  fireEvent.click(screen.getAllByRole("button", { name: "Mentés és teszt" })[0]!);
  await screen.findByText("A kapcsolat működik");
  expect(calls.find((c) => c[0] === "secret_set")![1]).toEqual({ key: "tmdbKey", value: "abc" });
  expect((screen.getByLabelText(/TMDB API-kulcs/) as HTMLInputElement).value).toBe("");
  fireEvent.click(screen.getByRole("button", { name: "Átnevezés", current: undefined, hidden: false }));
  expect(screen.queryByRole("button", { name: "Kulcsok megadása" })).toBeNull();
});
it("switches language and saves it", async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Beállítások" }));
  fireEvent.change(await screen.findByLabelText("Felület nyelve"), { target: { value: "en" } });
  await screen.findAllByRole("button", { name: "Subtitles" });
  await waitFor(() => expect(JSON.parse(calls.find((c) => c[0] === "settings_set")![1].value).ui).toBe("en"));
});
