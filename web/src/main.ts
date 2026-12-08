import "./style.css";
import init from "./wasm/maple_wasm.js";
import { el } from "./ui.ts";
import { abilityPage } from "./pages/ability.ts";
import { chuopPage } from "./pages/chuop.ts";
import { jhPage } from "./pages/jh.ts";

/** A calculator: its tab and the function that fills the page. `mount` may return what to
 * do when the page is left (give a solved problem back to wasm). */
type Page = { path: string; title: string; mount: (host: HTMLElement) => (() => void) | void };

const pages: Page[] = [
  { path: "jh", title: "주문의 흔적", mount: jhPage },
  { path: "chuop", title: "추가옵션", mount: chuopPage },
  { path: "ability", title: "어빌리티", mount: abilityPage },
];

const app = document.querySelector<HTMLDivElement>("#app")!;
let leave: (() => void) | void;

/** Draw the frame and the page the address names (`#/jh`), the first page by default. */
function route(): void {
  const path = location.hash.replace(/^#\/?/, "");
  const page = pages.find((candidate) => candidate.path === path) ?? pages[0];
  const tabs = pages.map((candidate) =>
    el("a", "", [candidate.title], {
      href: `#/${candidate.path}`,
      ...(candidate === page ? { "aria-current": "page" } : {}),
    }),
  );
  const main = el("main");
  leave?.();
  app.replaceChildren(
    el("header", "topbar", [el("div", "brand", ["메이플 계산기"]), el("nav", "tabs", tabs)]),
    main,
  );
  document.title = `${page.title} · 메이플 계산기`;
  leave = page.mount(main);
}

try {
  await init();
  window.addEventListener("hashchange", route);
  route();
} catch (error) {
  app.replaceChildren(el("p", "error", [`계산기를 불러오지 못했어요: ${error}`]));
}
