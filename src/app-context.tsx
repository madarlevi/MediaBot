import { createContext, useContext } from "react";
import type { MenuState } from "./ui";
import type { SecretKey, Settings } from "./types";

export interface Ctx {
  settings: Settings;
  update: (p: Partial<Settings>) => void;
  toast: (text: string, kind?: "info" | "error") => void;
  /** Show an error the way the user can act on it. Cancellation is silent. */
  fail: (e: unknown) => void;
  /** Run a cancellable backend job with the global progress bar. Resolves to undefined on failure. */
  job: <T>(label: string, f: (id: string) => Promise<T>) => Promise<T | undefined>;
  busy: boolean;
  /** Which keys are set; null until known. The values themselves never reach the UI. */
  secrets: Partial<Record<SecretKey, boolean>> | null;
  refreshSecrets: () => Promise<void>;
  menu: (m: MenuState) => void;
  confirm: (title: string, text: string, ok: string) => Promise<boolean>;
  openSettings: (tab?: string) => void;
}
export const AppCtx = createContext<Ctx>(null as unknown as Ctx);
export const useApp = () => useContext(AppCtx);
