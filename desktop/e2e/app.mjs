// Launches MediaBot and drives its window through UI Automation (see uia.cs). Needs only Node and Windows.
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import readline from "node:readline";
import { fileURLToPath } from "node:url";
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// shared CI machines are several times slower than a desktop
const SLOW = process.env.CI ? 5 : 1;
export async function until(f, what, ms = 8000) {
  const end = Date.now() + ms * SLOW;
  let last;
  for (;;) {
    try {
      const v = await f();
      if (v) return v;
    } catch (e) {
      last = e;
    }
    if (Date.now() > end) throw new Error(`timeout: ${what}${last ? ` (${last.message})` : ""}`);
    await sleep(60);
  }
}
const KEYS = { Enter: 13, Escape: 27, Delete: 46, F2: 113, ArrowDown: 40, ArrowUp: 38, Tab: 9, Space: 32 };
/** Without `data` the app runs in normal mode: real settings folder and Windows Credential Manager. */
export async function launch(exe, data, env) {
  const child = spawn(exe, [], {
    env: { ...process.env, ...(data && { MEDIABOT_DATA: data }), ...env },
    stdio: ["pipe", "ignore", "pipe"],
  });
  const cancel = env.MEDIABOT_LOCALE?.startsWith("hu") ? "Mégse" : "Cancel";
  let errors = "";
  child.stderr.on("data", (d) => (errors += d));
  child.stdin.on("error", () => {});
  const ps1 = fileURLToPath(new URL("uia.ps1", import.meta.url));
  const helper = spawn(
    "powershell.exe",
    ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", ps1, "-ProcessId", String(child.pid)],
    { stdio: ["pipe", "pipe", "inherit"] },
  );
  child.once("exit", () => helper.kill());
  helper.stdin.on("error", () => {});
  const waiting = [];
  let ready;
  const started = new Promise((r) => (ready = r));
  readline.createInterface({ input: helper.stdout }).on("line", (l) => {
    const d = JSON.parse(l);
    if (d === "ready") ready();
    else waiting.shift()(d);
  });
  const send = (...a) =>
    new Promise((r, j) => {
      const t = setTimeout(() => j(new Error(`no answer to ${a[0]}`)), 15000 * SLOW);
      waiting.push((d) => {
        clearTimeout(t);
        if (d.error) j(new Error(d.error));
        else r(d.ok);
      });
      helper.stdin.write(a.join("\t") + "\n");
    });
  await Promise.race([
    started,
    sleep(30000 * SLOW).then(() => Promise.reject(new Error("no window"))),
    new Promise((_, j) => child.once("exit", (c) => j(new Error(`ended with ${c}: ${errors}`)))),
  ]);
  const tree = async () => {
    const t = await send("tree");
    for (const e of t) {
      e.kids = [];
      if (e.up >= 0) t[e.up].kids.push(e);
    }
    return t;
  };
  const inside = (e) => [e, ...e.kids.flatMap(inside)];
  /** What is on top: an open menu, then the last dialog, then the page. The status bar is always reachable. */
  const scope = (t) => {
    const top = t.findLast((e) => e.type === "List" && e.name === "menu") ?? t.findLast((e) => e.type === "Group" && e.name !== "status");
    if (!top) return t;
    return [...inside(top), ...t.filter((e) => e.name === "status").flatMap(inside)];
  };
  const seen = (e) => e.w > 0 && e.h > 0;
  const named = (e, s) => e.name === s || e.name.startsWith(`${s} `) || e.name.startsWith(`${s}(`);
  const area = { page: () => true, status: (t, e) => up(t, e, (p) => p.name === "status"), big: (_, e) => e.type === "Button" && e.h >= 50 };
  const up = (t, e, f) => {
    for (let p = e; p; p = t[p.up]) if (f(p)) return true;
    return false;
  };
  const get = async (name, { type = ["Button", "TabItem", "CheckBox"], where = "page", nth = 0 } = {}) => {
    const t = await tree();
    const all = scope(t).filter((e) => type.includes(e.type) && seen(e) && area[where](t, e));
    return (all.filter((e) => e.name === name)[nth] ?? all.filter((e) => named(e, name))[nth]) || null;
  };
  const list = async (name) => scope(await tree()).find((e) => e.type === "List" && e.name === name);
  const words = (e) => {
    const v = inside(e).flatMap((x) => [x.name, x.help]);
    return [...new Set(v.filter(Boolean))].join(" ").replace(/\s+/g, " ").trim();
  };
  const items = async (name) => (((l) => l && inside(l))(await list(name)) ?? []).filter((e) => e.type === "ListItem" && seen(e));
  const centre = (e, max = Infinity) => [Math.round(e.x + Math.min(e.w / 2, max)), Math.round(e.y + e.h / 2)];
  const mouse = ([x, y], { button = "left", n = 1 } = {}) => send("mouse", x, y, button, n);
  const text = async () => (await tree()).filter(seen).flatMap((e) => [e.name, e.value, e.help]).filter(Boolean).join("\n");
  const app = {
    child,
    send,
    tree,
    get,
    list,
    items,
    text,
    mouse,
    errors: () => errors,
    at: (name, o) => until(() => get(name, o), `"${name}"`),
    click: async (name, o) =>
      mouse(centre(await until(async () => ((e) => e?.on && e)(await get(name, o)), `enabled "${name}"`)), o),
    row: async (name, i, o) => mouse(centre(await until(async () => (await items(name))[i], `${name}[${i}]`), 160), o),
    rows: async (name) => (await items(name)).map(words),
    fill: async (name, value) => {
      await until(async () => {
        const e = await get(name, { type: ["Edit"] });
        return e && (await send("set", e.id, value));
      }, `field "${name}"`);
    },
    value: async (name) => (await get(name, { type: ["Edit", "ComboBox"] }))?.value,
    pick: async (name, value) => {
      const e = await until(() => get(name, { type: ["ComboBox"] }), `select "${name}"`);
      await mouse(centre(e));
      await app.click(value);
    },
    key: (k) => send("key", KEYS[k], ["Delete", "ArrowDown", "ArrowUp"].includes(k) ? 1 : 0),
    /** Run something while Shift is held down. */
    shift: async (f) => {
      await send("hold", 16, 1);
      try {
        await f();
        await sleep(200); // the click is only posted; the window must still see Shift when it gets there
      } finally {
        await send("hold", 16, 0);
      }
    },
    /** Turn the wheel, then wait until the page stands still. */
    scroll: async (x, y, by) => {
      const where = async () => JSON.stringify((await tree()).map((e) => e.y));
      const from = await where();
      await send("wheel", x, y, by);
      let last = from;
      await until(async () => {
        const now = await where(),
          still = now === last && now !== from;
        last = now;
        return still;
      }, "scrolled");
    },
    drop: async (paths) => void child.stdin.write(paths.join("\t") + "\n"),
    see: (s, ms) => until(async () => (await text()).includes(s), `text "${s}"`, ms),
    idle: async (ms = 30000) => {
      const busy = () => get(cancel, { where: "status" });
      await until(async () => !(await busy()) && (await sleep(150), !(await busy())), "idle", ms);
    },
    shot: async (file) => {
      await sleep(120);
      fs.mkdirSync(path.dirname(file), { recursive: true });
      await send("shot", path.resolve(file));
    },
    close: async () => {
      if (child.exitCode == null) {
        const done = new Promise((r) => child.once("exit", r));
        send("close").catch(() => {});
        const t = setTimeout(() => child.kill(), 4000 * SLOW);
        await done;
        clearTimeout(t);
      }
      helper.kill();
    },
  };
  await until(async () => (await tree()).length > 10, "ui ready");
  return app;
}
