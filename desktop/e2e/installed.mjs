// Normal-mode check of an installed or portable copy: node desktop/e2e/installed.mjs <exe>
// Refuses to run when MediaBot already has user data or a stored key, so it can never touch real settings.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { launch, sleep, until } from "./app.mjs";
const exe = path.resolve(process.argv[2]),
  profile = path.join(process.env.APPDATA, "app.mediabot.desktop"),
  portable = fs.existsSync(path.join(path.dirname(exe), "portable.txt")),
  data = portable ? path.join(path.dirname(exe), "data") : profile;
if (fs.existsSync(data)) {
  console.log(`refusing: ${data} exists`);
  process.exit(2);
}
// must come before anything starts: the test stores and removes a key, which would destroy a real one
if (/\.MediaBot\b/i.test(execFileSync("cmdkey", ["/list"]).toString("latin1"))) {
  console.log("refusing: a MediaBot key is stored in Credential Manager");
  process.exit(2);
}
const dir = path.resolve("testdata/e2e/installed");
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });
fs.copyFileSync("testdata/seed.mkv", path.join(dir, "Árvíztűrő.Film.2010.mkv"));
const a = await launch(exe, null, {});
const ok = (s) => console.log(`ok   ${portable ? "portable" : "installed"}: ${s}`);
let stored = false;
try {
  ok("starts in normal mode");
  const hungarian = /^hu/i.test(Intl.DateTimeFormat().resolvedOptions().locale);
  assert.ok((await a.text()).includes(hungarian ? "Eredeti fájlok" : "Original Files"));
  ok("speaks the language of the system");
  if (hungarian) throw new Error("the rest of this test needs a system that is not Hungarian");
  assert.ok(fs.existsSync(path.join(data, "mediabot.db")));
  ok("creates its database");
  const second = spawn(exe, [], { stdio: "ignore" });
  await until(() => second.exitCode != null, "second instance exits");
  ok("second instance hands over and exits");
  await a.click("Load");
  await a.click("Select Folder");
  execFileSync("python", ["tools/inspect/pick.py", String(a.child.pid), dir]);
  await until(async () => (await a.rows("Original Files")).length === 1, "file from native dialog");
  ok("native folder dialog");
  await a.click("Match");
  await a.see("Open Settings");
  ok("missing key is explained");
  await a.click("Settings", { nth: 0 });
  await a.click("Providers");
  assert.ok(!(await a.text()).includes("password store"), "a key is already stored");
  await a.fill("TMDB API key", "0000invalid0000");
  stored = true;
  await a.click("Save and test");
  await a.see("rejected the API key", 20000);
  ok("live TMDB rejects an invalid key with a clear message");
  await a.see("password store");
  assert.ok(!fs.readFileSync(path.join(data, "mediabot.db")).includes("0000invalid0000"));
  ok("key is in Credential Manager, not in the database");
  await a.click("Remove");
  await a.see("Remove the stored keys");
  await a.click("Remove");
  await a.see("Key removed");
  assert.ok(!(await a.text()).includes("password store"));
  stored = false;
  ok("key removed again");
  if (portable) {
    assert.ok(!fs.existsSync(profile));
    ok("portable copy leaves the Windows profile alone");
  }
  assert.equal(a.errors(), "");
  await sleep(300);
} catch (e) {
  console.log(`FAIL: ${e.message}${stored ? "\nThe test key may still be stored in Credential Manager." : ""}`);
  await a.shot("testdata/e2e/fail-installed.png");
  process.exitCode = 1;
}
await a.close();
process.exit();
