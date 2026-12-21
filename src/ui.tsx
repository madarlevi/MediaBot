import { useVirtualizer } from "@tanstack/react-virtual";
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { useT } from "./i18n";

/** Original line-and-fill icons drawn for MediaBot on a 24 px grid. */
const P: Record<string, ReactNode> = {
  rename: (
    <>
      <path d="M3 6h7l2 2h9v11H3z" fill="#e79a3c" />
      <path d="M9 17l7-7 2 2-7 7H9z" fill="#f4f6f7" stroke="#555" strokeWidth=".6" />
    </>
  ),
  episodes: (
    <>
      <rect x="3" y="6" width="18" height="12" rx="2" fill="#4a92c4" />
      <path d="M8 21h8M9 3l3 3 3-3" stroke="#c9d1d6" strokeWidth="1.6" fill="none" />
      <path d="M10 9l5 3-5 3z" fill="#fff" />
    </>
  ),
  subtitles: (
    <>
      <rect x="3" y="5" width="18" height="14" rx="2" fill="#dfe4e7" />
      <path d="M6 12h5M13 12h5M6 15.5h8M16 15.5h2" stroke="#3b4247" strokeWidth="1.7" />
    </>
  ),
  checksums: (
    <>
      <path d="M12 2l8 3v6c0 5-3.4 8.6-8 11-4.6-2.400-8-6-8-11V5z" fill="#dfe4e7" />
      <path d="M8 12l3 3 5-6" stroke="#3a9c2d" strokeWidth="2.6" fill="none" />
    </>
  ),
  filter: <path d="M3 4h18l-7 9v7l-4-2v-5z" fill="#b9c1c6" />,
  list: (
    <>
      <path d="M9 6h12M9 12h12M9 18h12" stroke="#c9d1d6" strokeWidth="2" />
      <circle cx="4.500" cy="6" r="1.700" fill="#e79a3c" />
      <circle cx="4.500" cy="12" r="1.700" fill="#4a92c4" />
      <circle cx="4.500" cy="18" r="1.700" fill="#3a9c2d" />
    </>
  ),
  settings: (
    <>
      <circle cx="12" cy="12" r="6" fill="none" stroke="#b9c1c6" strokeWidth="4" />
      <path
        d="M12 1.500v4M12 18.500v4M1.500 12h4M18.500 12h4M4.600 4.600l2.800 2.800M16.600 16.600l2.800 2.800M19.400 4.600l-2.800 2.800M7.400 16.600l-2.800 2.800"
        stroke="#b9c1c6"
        strokeWidth="2.600"
      />
    </>
  ),
  match: <path d="M10 5v14L3 12zM14 5v14l7-7z" fill="#5cc33c" />,
  go: <path d="M3 9h10V5l8 7-8 7v-4H3z" fill="#58a9e0" />,
  folder: <path d="M3 6h7l2 2h9v11H3z" fill="#e9b13f" />,
  file: <path d="M6 3h8l4 4v14H6z" fill="#dfe4e7" />,
  remove: (
    <>
      <circle cx="12" cy="12" r="9" fill="#d5453a" />
      <path d="M8.500 8.500l7 7M15.500 8.500l-7 7" stroke="#fff" strokeWidth="2.200" />
    </>
  ),
  clear: <path d="M19 12a7 7 0 1 1-2-5M17 3v5h-5" stroke="#5fa8dc" strokeWidth="2.400" fill="none" />,
  history: (
    <>
      <circle cx="12" cy="12" r="8.500" fill="#dfe4e7" />
      <path d="M12 7v5l3.500 2" stroke="#3b4247" strokeWidth="2" fill="none" />
    </>
  ),
  preset: (
    <>
      <path d="M5 3h14v18l-7-4-7 4z" fill="#e79a3c" />
    </>
  ),
  fetch: <path d="M9 3h6v8h5l-8 9-8-9h5z" fill="#5b9ee6" />,
  tools: <path d="M4 20L14 10M20 4l-6 6M4 4l16 16" stroke="#d98b4b" strokeWidth="2.600" />,
  ok: (
    <>
      <circle cx="12" cy="12" r="8" fill="#5cc33c" />
      <path d="M8 12l3 3 5-6" stroke="#fff" strokeWidth="2.200" fill="none" />
    </>
  ),
  bad: (
    <>
      <circle cx="12" cy="12" r="8" fill="#e25241" />
      <path d="M9 9l6 6M15 9l-6 6" stroke="#fff" strokeWidth="2.200" />
    </>
  ),
  warn: (
    <>
      <path d="M12 3l10 18H2z" fill="#f0b429" />
      <path d="M12 9v6M12 17v2" stroke="#3a2c00" strokeWidth="2" />
    </>
  ),
  find: (
    <>
      <circle cx="10" cy="10" r="6" fill="none" stroke="#dfe4e7" strokeWidth="2.400" />
      <path d="M15 15l6 6" stroke="#e79a3c" strokeWidth="3" />
    </>
  ),
  edit: <path d="M4 17l11-11 3 3L7 20H4z" fill="#dfe4e7" />,
  info: (
    <>
      <circle cx="12" cy="12" r="9" fill="#3f86c6" />
      <path d="M12 11v6M12 7v1.500" stroke="#fff" strokeWidth="2.400" />
    </>
  ),
  copy: (
    <>
      <path d="M4 4h10v12H4z" fill="#b9c1c6" />
      <path d="M9 8h11v13H9z" fill="#eef1f3" />
    </>
  ),
  link: (
    <path
      d="M10 14l4-4M8 11l-3 3a3.500 3.500 0 0 0 5 5l3-3M16 13l3-3a3.500 3.500 0 0 0-5-5l-3 3"
      stroke="#e79a3c"
      strokeWidth="2.200"
      fill="none"
    />
  ),
  save: (
    <>
      <path d="M4 4h13l3 3v13H4z" fill="#5b9ee6" />
      <path d="M8 4h7v5H8zM7 13h10v7H7z" fill="#eef1f3" />
    </>
  ),
  busy: <path d="M12 3a9 9 0 1 0 9 9" stroke="#f3ae1b" strokeWidth="2.600" fill="none" />,
};
export const Icon = ({ n, s = 16, spin }: { n: string; s?: number; spin?: boolean }) => (
  <svg
    viewBox="0 0 24 24"
    width={s}
    height={s}
    aria-hidden
    className={spin ? "spin flex-none" : "flex-none"}
    strokeLinecap="round"
  >
    {P[n]}
  </svg>
);

export function Btn({
  icon,
  children,
  title,
  onClick,
  disabled,
  big,
  primary,
}: {
  icon?: string;
  children?: ReactNode;
  title?: string;
  onClick: (e: MouseEvent<HTMLButtonElement>) => void;
  disabled?: boolean;
  big?: boolean;
  primary?: boolean;
}) {
  return (
    <button
      type="button"
      className={`btn${big ? " big" : ""}${children ? "" : " icon"}${primary ? " !border-[#5b9dcb]" : ""}`}
      title={title}
      aria-label={children ? undefined : title}
      disabled={disabled}
      onClick={onClick}
    >
      {icon && <Icon n={icon} s={big ? 24 : 16} />}
      {children}
    </button>
  );
}
export const Pane = ({
  legend,
  children,
  className = "",
}: {
  legend: ReactNode;
  children: ReactNode;
  className?: string;
}) => (
  <section className={`pane ${className}`}>
    <div className="legend">{legend}</div>
    {children}
  </section>
);

export type MenuItem =
  | { head: string; icon?: string }
  | { group: string }
  | { sep: true }
  | { icon: string; label: string; run: () => void; on?: boolean };
export interface MenuState {
  x: number;
  y: number;
  up?: boolean;
  items: MenuItem[];
}
export const menuAt = (e: MouseEvent, items: MenuItem[]): MenuState => {
  const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
  return e.type === "click" ? { x: b.left, y: b.top - 4, up: true, items } : { x: e.clientX, y: e.clientY, items };
};
export function Menu({ m, close }: { m: MenuState; close: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<CSSProperties>({ visibility: "hidden" });
  useLayoutEffect(() => {
    const r = ref.current!.getBoundingClientRect();
    const y = m.up ? m.y - r.height : m.y;
    setPos({
      left: Math.max(8, Math.min(m.x, innerWidth - r.width - 8)),
      top: Math.max(8, Math.min(y, innerHeight - r.height - 8)),
    });
    ref.current!.querySelector("button")?.focus({ preventScroll: true });
  }, [m]);
  useEffect(() => {
    const down = (e: Event) => {
      if (!ref.current?.contains(e.target as Node)) close();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        close();
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const b = [...ref.current!.querySelectorAll("button")];
        b[
          (b.indexOf(document.activeElement as HTMLButtonElement) + (e.key === "ArrowDown" ? 1 : -1) + b.length) %
            b.length
        ]?.focus();
      }
    };
    addEventListener("mousedown", down, true);
    addEventListener("keydown", key, true);
    addEventListener("blur", close);
    return () => {
      removeEventListener("mousedown", down, true);
      removeEventListener("keydown", key, true);
      removeEventListener("blur", close);
    };
  }, [close]);
  return (
    <div ref={ref} className="menu" role="menu" style={pos}>
      {m.items.map((i, k) =>
        "head" in i ? (
          <h4 key={k}>
            {i.icon && <Icon n={i.icon} />}
            {i.head}
          </h4>
        ) : "group" in i ? (
          <h5 key={k}>{i.group}</h5>
        ) : "sep" in i ? (
          <hr key={k} />
        ) : (
          <button
            type="button"
            role="menuitem"
            key={k}
            onClick={() => {
              close();
              i.run();
            }}
          >
            <Icon n={i.icon} />
            <span>{i.label}</span>
            {i.on && <Icon n="ok" s={13} />}
          </button>
        ),
      )}
    </div>
  );
}

export function Dialog({
  title,
  icon,
  children,
  footer,
  onClose,
  width = 680,
  height,
  sheet,
}: {
  title: ReactNode;
  icon?: string;
  children: ReactNode;
  footer?: ReactNode;
  onClose: () => void;
  width?: number;
  height?: number;
  sheet?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const t = useT();
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    if (!ref.current!.contains(prev))
      (
        ref.current!.querySelector<HTMLElement>("[data-autofocus],main input,footer button:last-child") ?? ref.current!
      ).focus();
    return () => prev?.focus?.();
  }, []);
  return (
    <div className={`veil${sheet ? " sheet" : ""}`}>
      <div
        ref={ref}
        className="dialog"
        role="dialog"
        aria-label={typeof title === "string" ? title : undefined}
        aria-modal="true"
        tabIndex={-1}
        style={{ width, height }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onClose();
          }
          if (e.key === "Tab") {
            const f = [
              ...ref.current!.querySelectorAll<HTMLElement>(
                "button:not(:disabled),input,select,textarea,[tabindex='0']",
              ),
            ];
            const a = f[0],
              z = f.at(-1);
            if (e.shiftKey && document.activeElement === a) {
              e.preventDefault();
              z?.focus();
            } else if (!e.shiftKey && document.activeElement === z) {
              e.preventDefault();
              a?.focus();
            }
          }
        }}
      >
        <header>
          {icon && <Icon n={icon} />}
          <span className="flex-1">{title}</span>
          <button type="button" aria-label={t("close")} onClick={onClose} className="px-2 hover:text-white">
            ✕
          </button>
        </header>
        <main>{children}</main>
        {footer && <footer>{footer}</footer>}
      </div>
    </div>
  );
}

/** Virtualised list; keeps 10,000 rows responsive. */
export function VList({
  count,
  height = 27,
  render,
  scrollRef,
  onScroll,
  dark,
  empty,
  label,
  onKey,
}: {
  count: number;
  height?: number;
  render: (
    i: number,
  ) => { className?: string; children: ReactNode } & Partial<
    Record<"onMouseDown" | "onDoubleClick" | "onContextMenu", (e: MouseEvent) => void>
  > & { title?: string };
  scrollRef?: RefObject<HTMLDivElement | null>;
  onScroll?: (top: number) => void;
  dark?: boolean;
  empty?: ReactNode;
  label: string;
  onKey?: (e: React.KeyboardEvent) => void;
}) {
  const own = useRef<HTMLDivElement>(null);
  const ref = scrollRef ?? own;
  const v = useVirtualizer({ count, getScrollElement: () => ref.current, estimateSize: () => height, overscan: 12 });
  return (
    <div
      ref={ref}
      className={`well${dark ? " dark" : ""}`}
      role="listbox"
      aria-label={label}
      aria-multiselectable
      tabIndex={0}
      onScroll={(e) => onScroll?.(e.currentTarget.scrollTop)}
      onKeyDown={onKey}
    >
      {count === 0 && empty && (
        <div className="absolute inset-0 grid place-items-center hint pointer-events-none">{empty}</div>
      )}
      <div style={{ height: v.getTotalSize(), position: "relative" }}>
        {v.getVirtualItems().map((it) => {
          const { className = "", children, ...on } = render(it.index);
          return (
            <div
              key={it.key}
              role="option"
              aria-selected={className.includes("sel")}
              className={`row${it.index % 2 ? " alt" : ""} ${className}`}
              style={{ height, transform: `translateY(${it.start}px)` }}
              {...on}
            >
              {children}
            </div>
          );
        })}
      </div>
    </div>
  );
}
export const Label = ({ text, children, hint }: { text: string; children: ReactNode; hint?: string }) => (
  <label className="flex flex-col gap-1 mb-3">
    <span>{text}</span>
    {children}
    {hint && <span className="hint text-[12px]">{hint}</span>}
  </label>
);
export const Check = ({ on, set, children }: { on: boolean; set: (v: boolean) => void; children: ReactNode }) => (
  <label className="flex items-center gap-2 mb-2">
    <input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} />
    {children}
  </label>
);
export const Poster = ({ path, w = 34 }: { path: string | null; w?: number }) => {
  const [bad, setBad] = useState(false);
  return path && !bad ? (
    <img
      src={`https://image.tmdb.org/t/p/${w > 60 ? "w185" : "w92"}${path}`}
      alt=""
      width={w}
      height={w * 1.5}
      loading="lazy"
      className="object-cover flex-none"
      style={{ height: w * 1.5 }}
      onError={() => setBad(true)}
    />
  ) : (
    <div className="bg-deep border border-line flex-none" style={{ width: w, height: w * 1.5 }} />
  );
};
