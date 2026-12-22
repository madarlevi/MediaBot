// Launches MediaBot in test mode and drives its WebView2 over the DevTools protocol (no extra dependencies).
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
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
/** Without `data` the app runs in normal mode: real settings folder and Windows Credential Manager. */
export async function launch(exe, data, env, port) {
  const child = spawn(exe, [], {
    env: {
      ...process.env,
      ...(data
        ? { MEDIABOT_DATA: data, MEDIABOT_DEBUG_PORT: String(port) }
        : { WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}` }),
      ...env,
    },
    stdio: "inherit",
  });
  const page = await until(
    async () =>
      (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find(
        (t) => t.type === "page" && !t.url.startsWith("about:"),
      ),
    "debug port",
  );
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r, j) => {
    ws.onopen = r;
    ws.onerror = j;
  });
  let id = 0;
  const wait = new Map(),
    errors = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id) {
      wait.get(d.id)?.(d);
      wait.delete(d.id);
    } else if (d.method === "Runtime.exceptionThrown")
      errors.push(d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text);
    else if (d.method === "Runtime.consoleAPICalled" && d.params.type === "error")
      errors.push(d.params.args.map((a) => a.value ?? a.description).join(" "));
  };
  const send = (method, params = {}) =>
    new Promise((r, j) => {
      const n = ++id;
      // input events are never answered while the window is minimised
      const t = setTimeout(() => j(new Error(`no answer to ${method}; is the window minimised?`)), 15000 * SLOW);
      wait.set(n, (d) => {
        clearTimeout(t);
        if (d.error) j(new Error(d.error.message));
        else r(d.result);
      });
      ws.send(JSON.stringify({ id: n, method, params }));
    });
  await send("Runtime.enable");
  await send("Page.enable");
  const ev = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  // element lookup: visible elements only, topmost dialog first; `text` matches the trimmed label exactly or by prefix
  const at = (sel, text) =>
    until(
      () =>
        ev(
          `(()=>{const e=__q(${JSON.stringify(sel)},${JSON.stringify(text ?? null)});if(!e||e.disabled)return null;e.scrollIntoView({block:'nearest'});const b=e.getBoundingClientRect();return [b.x+b.width/2,b.y+b.height/2]})()`,
        ),
      `${sel} "${text ?? ""}"`,
    );
  const mouse = async ([x, y], { button = "left", n = 1, mod = 0 } = {}) => {
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
    for (let c = 1; c <= n; c++) {
      await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button, clickCount: c, modifiers: mod });
      await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button, clickCount: c, modifiers: mod });
    }
  };
  const app = {
    child,
    ev,
    errors,
    send,
    at,
    mouse,
    click: async (text, sel = "button", o) => mouse(await at(sel, text), o),
    row: async (list, i, o) =>
      mouse(
        await until(
          () =>
            ev(
              `(()=>{const l=__q('[role=listbox]',${JSON.stringify(list)});const e=l?.querySelectorAll('[role=option]')[${i}];if(!e)return null;const b=e.getBoundingClientRect();return [b.x+Math.min(b.width/2,160),b.y+b.height/2]})()`,
            ),
          `${list}[${i}]`,
        ),
        o,
      ),
    rows: (list) =>
      ev(
        `[...(__q('[role=listbox]',${JSON.stringify(list)})?.querySelectorAll('[role=option]')??[])].map(e=>e.innerText.replace(/\\s+/g,' ').trim())`,
      ),
    fill: async (label, value) => {
      await mouse(await at("input", label), { n: 3 });
      await send("Input.insertText", { text: value });
    },
    pick: async (label, value) => {
      await at("select", label);
      await ev(
        `(()=>{const e=__q('select',${JSON.stringify(label)});Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype,'value').set.call(e,${JSON.stringify(value)});e.dispatchEvent(new Event('change',{bubbles:true}))})()`,
      );
    },
    key: async (key, code = key, mod = 0) => {
      const vk = { Enter: 13, Escape: 27, Delete: 46, F2: 113, ArrowDown: 40, a: 65 }[key];
      await send("Input.dispatchKeyEvent", {
        type: "keyDown",
        key,
        code,
        windowsVirtualKeyCode: vk,
        modifiers: mod,
        ...(key === "Enter" && { text: "\r" }),
      });
      await send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: vk, modifiers: mod });
    },
    /** Same event the native drop handler emits. */
    drop: (paths) =>
      ev(
        `window.__TAURI_INTERNALS__.invoke('plugin:event|emit',{event:'tauri://drag-drop',payload:${JSON.stringify({ paths, position: { x: 400, y: 300 } })}})`,
      ),
    text: () => ev("document.body.innerText"),
    see: (s, ms) => until(async () => (await ev("document.body.innerText")).includes(s), `text "${s}"`, ms),
    idle: (ms = 30000) =>
      until(
        async () => {
          const q = `!document.querySelector('footer[role=status] button')`;
          if (!(await ev(q))) return false;
          await sleep(150);
          return ev(q);
        },
        "idle",
        ms,
      ),
    shot: async (file) => {
      await sleep(120);
      const r = await send("Page.captureScreenshot", { format: "png" });
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, Buffer.from(r.data, "base64"));
    },
    close: async () => {
      spawn("taskkill", ["/PID", String(child.pid)], { stdio: "ignore" });
      /* no /F: a normal WM_CLOSE */ const t = setTimeout(() => child.kill(), 4000);
      if (child.exitCode == null) await new Promise((r) => child.once("exit", r));
      clearTimeout(t);
    },
  };
  await until(
    () =>
      ev(
        "document.documentElement.dataset.ready==='1'&&!!document.querySelector('nav button')&&!!document.querySelector('[role=listbox]')",
      ),
    "ui ready",
  );
  // after the document is final: a navigation would drop it
  await ev(
    `window.__q=(sel,text)=>{const d=[...document.querySelectorAll('[role=dialog]')].at(-1);const m=document.querySelector('.menu');const root=m??d??document;return [...root.querySelectorAll(sel)].filter(e=>e.checkVisibility()).filter(e=>text==null||e.textContent.trim()===text||e.getAttribute('aria-label')===text||e.title===text||e.labels?.[0]?.textContent.startsWith(text)||e.textContent.trim().startsWith(text+' ')||e.textContent.trim().startsWith(text+'('))[0]}`,
  );
  return app;
}
