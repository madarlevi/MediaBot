import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { api } from "./api";
import { useApp } from "./app-context";
import { FormatDialog } from "./dialogs";
import { useT, type Key } from "./i18n";
import { LANGS } from "./logic";
import { pickPaths } from "./Rename";
import type { Action, Kind, SecretKey } from "./types";
import { Btn, Check, Label, Pane } from "./ui";

const TABS = ["general", "naming", "providers", "subtitles", "advanced", "about"] as const;
export function SettingsPanel({ tab, setTab }: { tab: string; setTab: (t: string) => void }) {
  const t = useT(),
    app = useApp(),
    { settings: s, update } = app;
  const has = app.secrets ?? {},
    refresh = app.refreshSecrets;
  const [version, setVersion] = useState(""),
    [val, setVal] = useState<Partial<Record<SecretKey, string>>>({}),
    [msg, setMsg] = useState<Record<string, { ok: boolean; text: string }>>({}),
    [fmt, setFmt] = useState<Kind | null>(null),
    [busy, setBusy] = useState(false);
  useEffect(() => {
    void refresh();
    getVersion().then(setVersion, () => {});
  }, [refresh]);
  const test = async (id: string, keys: SecretKey[], f: () => Promise<string>) => {
    setBusy(true);
    try {
      for (const k of keys) if (val[k] !== undefined) await api.secretSet(k, val[k]!);
      setVal((v) => {
        const n = { ...v };
        keys.forEach((k) => delete n[k]);
        return n;
      });
      await refresh();
      const text = await f();
      setMsg((m) => ({ ...m, [id]: { ok: true, text } }));
    } catch (e) {
      const x = e as { code?: string; message: string };
      setMsg((m) => ({
        ...m,
        [id]: {
          ok: false,
          text: x.code === "auth" ? t("e_auth") : x.code === "notConfigured" ? t("notSet") : x.message,
        },
      }));
    } finally {
      setBusy(false);
    }
  };
  const Secret = (k: SecretKey, pw = true) => (
    <Label key={k} text={t(k as Key)} hint={has[k] ? t("stored") : t("notSet")}>
      <input
        className="field"
        type={pw ? "password" : "text"}
        autoComplete="off"
        value={val[k] ?? ""}
        placeholder={has[k] ? "••••••••" : ""}
        onChange={(e) => setVal({ ...val, [k]: e.target.value })}
      />
    </Label>
  );
  const Msg = ({ id }: { id: string }) =>
    msg[id] ? (
      <span role="status" className={msg[id].ok ? "text-ok" : "text-bad"}>
        {msg[id].text}
      </span>
    ) : null;
  const Keys = ({
    id,
    name,
    link,
    keys,
  }: {
    id: string;
    name: string;
    link: "tmdbKey" | "osKey";
    keys: SecretKey[];
  }) => (
    <>
      <Btn icon="link" onClick={() => void api.openLink(link).catch(app.fail)}>
        {t("getKey")}
      </Btn>
      <Btn
        icon="remove"
        disabled={busy || !keys.some((k) => has[k])}
        onClick={async () => {
          if (!(await app.confirm(t("removeKey"), t("removeKeyConfirm", { s: name }), t("removeKey")))) return;
          try {
            for (const k of keys) await api.secretSet(k, "");
            setMsg((m) => ({ ...m, [id]: { ok: true, text: t("keyRemoved") } }));
          } catch (e) {
            app.fail(e);
          }
          void refresh();
        }}
      >
        {t("removeKey")}
      </Btn>
    </>
  );
  const Dir = (k: "movieDest" | "tvDest") => (
    <Label text={t(k)}>
      <span className="flex gap-2">
        <input className="field flex-1" value={s[k]} onChange={(e) => update({ [k]: e.target.value })} />
        <Btn icon="folder" onClick={() => void pickPaths(true, t(k)).then((p) => p[0] && update({ [k]: p[0] }))}>
          {t("browse")}
        </Btn>
      </span>
    </Label>
  );
  return (
    <div className="flex flex-col h-full">
      <div className="flex">
        {TABS.map((x) => (
          <button type="button" key={x} className={`tab ${tab === x ? "on" : ""}`} onClick={() => setTab(x)}>
            {t(x)}
          </button>
        ))}
      </div>
      <div className="flex-1 border border-line p-6 overflow-auto">
        <div className="max-w-[640px]">
          {tab === "general" && (
            <>
              <Label text={t("uiLanguage")}>
                <select className="field" value={s.ui} onChange={(e) => update({ ui: e.target.value as "hu" | "en" })}>
                  <option value="hu">Magyar</option>
                  <option value="en">English</option>
                </select>
              </Label>
              <Label text={t("metaLanguage")}>
                <select className="field" value={s.metaLang} onChange={(e) => update({ metaLang: e.target.value })}>
                  {LANGS.map(([c, n]) => (
                    <option key={c} value={c}>
                      {n}
                    </option>
                  ))}
                </select>
              </Label>
              <Check on={s.recursive} set={(recursive) => update({ recursive })}>
                {t("recursive")}
              </Check>
              <Check on={s.remember} set={(remember) => update({ remember })}>
                {t("rememberMatches")}
              </Check>
            </>
          )}
          {tab === "naming" && (
            <>
              <Label text={t("defaultAction")}>
                <select
                  className="field"
                  value={s.action}
                  onChange={(e) => update({ action: e.target.value as Action })}
                >
                  {(["rename", "move", "copy", "hardlink"] as const).map((a) => (
                    <option key={a} value={a}>
                      {t(`act_${a}`)}
                    </option>
                  ))}
                </select>
              </Label>
              {(["movie", "episode"] as const).map((k) => (
                <Label key={k} text={t(k === "movie" ? "movieFormat" : "tvFormat")}>
                  <span className="flex gap-2">
                    <input
                      readOnly
                      className="field font-mono flex-1"
                      value={k === "movie" ? s.movieFormat : s.tvFormat}
                    />
                    <Btn icon="edit" onClick={() => setFmt(k)}>
                      {t("editFormat")}
                    </Btn>
                  </span>
                </Label>
              ))}
              {Dir("movieDest")}
              {Dir("tvDest")}
              <p className="hint">{t("destHint")}</p>
            </>
          )}
          {tab === "providers" && (
            <>
              <Pane legend="TMDB" className="mb-6 mt-2">
                {Secret("tmdbKey")}
                <p className="hint mb-2">{t("keyHelpTmdb")}</p>
                <div className="flex gap-3 items-center">
                  <Btn
                    icon="ok"
                    disabled={busy}
                    onClick={() =>
                      void test("tmdb", ["tmdbKey"], async () => {
                        await api.testTmdb();
                        return t("connOk");
                      })
                    }
                  >
                    {t("saveTest")}
                  </Btn>
                  {Keys({ id: "tmdb", name: "TMDB", link: "tmdbKey", keys: ["tmdbKey"] })}
                  <Msg id="tmdb" />
                </div>
              </Pane>
              <Pane legend="OpenSubtitles.com">
                {Secret("osKey")}
                <div className="grid grid-cols-2 gap-3">
                  {Secret("osUser", false)}
                  {Secret("osPass")}
                </div>
                <p className="hint mb-2">{t("keyHelpOs")}</p>
                <div className="flex gap-3 items-center">
                  <Btn
                    icon="ok"
                    disabled={busy}
                    onClick={() =>
                      void test("os", ["osKey", "osUser", "osPass"], async () => {
                        const n = await api.testOpenSubtitles();
                        return t("connOk") + (n != null ? ` · ${t("dlLeft", { n })}` : "");
                      })
                    }
                  >
                    {t("saveTest")}
                  </Btn>
                  {Keys({ id: "os", name: "OpenSubtitles", link: "osKey", keys: ["osKey", "osUser", "osPass"] })}
                  <Msg id="os" />
                </div>
              </Pane>
            </>
          )}
          {tab === "subtitles" && (
            <>
              <div className="mb-3">
                <div className="mb-1">{t("subLanguages")}</div>
                {(["hu", "en"] as const).map((l) => (
                  <Check
                    key={l}
                    on={s.subLangs.includes(l)}
                    set={(v) => {
                      const n = (["hu", "en"] as string[]).filter((x) => (x === l ? v : s.subLangs.includes(x)));
                      if (n.length) update({ subLangs: n });
                    }}
                  >
                    {t(l)}
                  </Check>
                ))}
              </div>
              <Check on={s.subUtf8} set={(subUtf8) => update({ subUtf8 })}>
                {t("subUtf8")}
              </Check>
            </>
          )}
          {tab === "advanced" && (
            <>
              <Label text={t("ffprobePath")}>
                <input
                  className="field"
                  value={s.ffprobePath}
                  onChange={(e) => update({ ffprobePath: e.target.value })}
                />
              </Label>
              <div className="flex gap-3 items-center mb-6">
                <Btn icon="ok" disabled={busy} onClick={() => void test("ff", [], api.testFfprobe)}>
                  {t("test")}
                </Btn>
                <Msg id="ff" />
              </div>
              <div className="flex gap-3">
                <Btn
                  icon="clear"
                  onClick={() => void api.cacheClear().then((n) => app.toast(t("cleared", { n })), app.fail)}
                >
                  {t("clearCache")}
                </Btn>
                <Btn
                  icon="clear"
                  onClick={() => void api.confirmedClear().then((n) => app.toast(t("cleared", { n })), app.fail)}
                >
                  {t("clearConfirmed")}
                </Btn>
              </div>
            </>
          )}
          {tab === "about" && (
            <>
              <h2 className="text-[20px] mb-1">
                MediaBot <span className="hint">{version && `${t("version")} ${version}`}</span>
              </h2>
              <p className="mb-4">{t("aboutText")}</p>
              <p className="mb-4">© 2026 Levente Madár. {t("licenseText")}</p>
              <p className="mb-2">{t("tmdbNotice")}</p>
              <p className="mb-4">{t("osNotice")}</p>
              <div className="flex gap-3">
                <Btn icon="link" onClick={() => void api.openLink("source").catch(app.fail)}>
                  {t("sourceCode")}
                </Btn>
                <Btn icon="link" onClick={() => void api.openLink("tmdb").catch(app.fail)}>
                  TMDB
                </Btn>
              </div>
            </>
          )}
        </div>
      </div>
      {fmt && <FormatDialog kind={fmt} row={null} onClose={() => setFmt(null)} />}
    </div>
  );
}
