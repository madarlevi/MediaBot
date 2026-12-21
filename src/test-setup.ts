import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";
afterEach(cleanup);
// jsdom has no layout: give the virtual lists a visible area
const box = { value: 600, configurable: true };
Object.defineProperties(HTMLElement.prototype, { offsetHeight: box, offsetWidth: box });
Object.defineProperties(Element.prototype, { clientHeight: box, clientWidth: box });
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;
