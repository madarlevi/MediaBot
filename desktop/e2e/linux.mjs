// A real rename on Linux, with mouse and keyboard on a virtual screen: node desktop/e2e/linux.mjs <exe> <folder for pictures>
// The detailed scenarios (run.mjs) need Windows; this one covers what differs: input, fonts, paths, renaming.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import * as mock from "./mock.mjs";
const [exe, shots] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (f, what) => {
  for (let i = 0; i < 200; i++) {
    if (await f()) return;
    await sleep(100);
  }
  throw new Error(`timeout: ${what}`);
};
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mediabot-")),
  media = path.join(dir, "media"),
  DISPLAY = ":92";
fs.mkdirSync(media);
fs.mkdirSync(shots, { recursive: true });
fs.writeFileSync(path.join(media, "Inception.2010.1080p.BluRay.x264-GRP.mkv"), "one");
fs.writeFileSync(path.join(media, "inception.2010.1080p.bluray.x264-grp.MKV"), "two"); // a different file on Linux
const chosen = path.join(dir, "Sorozatok és más");
fs.mkdirSync(chosen);
fs.writeFileSync(path.join(chosen, "Firefly.S01E02.mkv"), "three");
const screen = spawn("Xvfb", [DISPLAY, "-screen", "0", "1280x800x24"], { stdio: "ignore" });
const m = await mock.start();
await sleep(1000);
// a session bus of its own, so that nothing on the machine is asked
const line = (p) => new Promise((r) => p.stdout.once("data", (d) => r(d.toString().trim())));
const bus = spawn("dbus-daemon", ["--session", "--nofork", "--print-address"], { stdio: ["ignore", "pipe", "ignore"] });
const env = {
  ...process.env,
  DISPLAY,
  DBUS_SESSION_BUS_ADDRESS: await line(bus),
  MEDIABOT_DATA: path.join(dir, "data"),
  MEDIABOT_TMDB_URL: `${m.url}/3`,
  MEDIABOT_TVDB_URL: `${m.url}/tvdb`,
  MEDIABOT_LOCALE: "hu-HU",
  MEDIABOT_TMDBKEY: "test-key",
  MEDIABOT_TVDBKEY: "tvdb-key",
};
const portal = spawn("/usr/bin/python3", [path.join(import.meta.dirname, "portal.py"), chosen], { env, stdio: ["ignore", "pipe", "inherit"] });
assert.equal(await line(portal), "ready");
let dialogs = "";
portal.stdout.on("data", (d) => (dialogs += d));
let errors = "";
const app = spawn(exe, [], { env, stdio: ["pipe", "ignore", "pipe"] });
app.stderr.on("data", (d) => (errors += d));
const x = (...a) => execFileSync("xdotool", a.map(String), { env, timeout: 30000 });
const shot = (n) => execFileSync("import", ["-window", "root", path.join(shots, `linux-${n}.png`)], { env });
const click = (px, py) => x("mousemove", px, py, "sleep", 0.1, "click", 1);
const MATCH = [690, 348],
  RENAME = [690, 435],
  LOAD = [330, 733];
const asked = (s) => mock.log.filter((l) => l.includes(s)).length;
try {
  x("search", "--sync", "--onlyvisible", "--name", "^MediaBot$");
  x("windowfocus", x("search", "--name", "^MediaBot$").toString().trim().split("\n")[0]);
  await sleep(1500);
  app.stdin.write(path.join(media, "Inception.2010.1080p.BluRay.x264-GRP.mkv") + "\n");
  await sleep(700);
  // Shift + match: the title is typed by hand
  x("keydown", "shift");
  click(...MATCH);
  await sleep(300);
  x("keyup", "shift");
  await until(() => asked("/search/movie"), "own title is searched");
  await sleep(700);
  shot("title");
  x("key", "Return"); // the title was searched already, so this takes the result
  await sleep(1000);
  shot("matched");
  click(...RENAME);
  await sleep(1000);
  shot("confirm");
  x("key", "Return");
  const now = () => fs.readdirSync(media).sort();
  await until(() => now().includes("Eredet (2010).mkv"), `renamed: ${now()}`);
  await sleep(700);
  shot("done");
  assert.deepEqual(now(), ["Eredet (2010).mkv", "inception.2010.1080p.bluray.x264-grp.MKV"]);
  assert.equal(fs.readFileSync(path.join(media, "Eredet (2010).mkv"), "utf8"), "one");
  // the folder dialog of the desktop, and a folder name with spaces and accents
  click(...LOAD);
  await sleep(500);
  shot("load");
  x("key", "Down", "Return");
  await until(() => dialogs.includes("asked folder"), "folder dialog");
  await sleep(1000);
  shot("loaded");
  click(...MATCH);
  await until(() => asked("query=Firefly"), "file from the chosen folder is looked up");
  assert.equal(errors.replace(/^Error watching for xdg desktop settings.*\n/m, ""), ""); // no desktop session here
  console.log("ok: matched with Shift, confirmed, renamed; folder chosen through the desktop portal");
} catch (e) {
  shot("fail");
  console.log(`FAIL ${e.message}\n${errors}`);
  process.exitCode = 1;
}
app.kill();
portal.kill();
bus.kill();
screen.kill();
process.exit();
