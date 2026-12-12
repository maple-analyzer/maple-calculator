import "./style.css";
import init from "./wasm/maple_wasm.js";
import { type Answers, el } from "./ui.ts";
import { abilityPage } from "./pages/ability.ts";
import { chuopPage } from "./pages/chuop.ts";
import { hexaPage } from "./pages/hexa.ts";
import { scrollPage } from "./pages/scroll.ts";
import { starforcePage } from "./pages/starforce.ts";

/** A calculator: its tab and the function that fills the page. `mount` is given the page's
 * answers, which are kept while the site is open, so a page comes back as it was left. It may
 * return what to do when the page is left (give a solved problem back to wasm). */
type Page = { path: string; title: string; mount: (host: HTMLElement, answers: Answers) => (() => void) | void };

const pages: Page[] = [
  { path: "scroll", title: "주문서", mount: scrollPage },
  { path: "chuop", title: "추가옵션", mount: chuopPage },
  { path: "ability", title: "어빌리티", mount: abilityPage },
  { path: "starforce", title: "스타포스", mount: starforcePage },
  { path: "hexa", title: "헥사스탯", mount: hexaPage },
];

const app = document.querySelector<HTMLDivElement>("#app")!;
const kept = new Map<Page, Answers>(pages.map((page) => [page, {}]));
let leave: (() => void) | void;

/** Addresses a page had before it was renamed, so old links still land on it. */
const formerPaths: Record<string, string> = { jh: "scroll" };

/** Draw the frame and the page the address names (`#/scroll`), the first page by default. */
function route(): void {
  const named = location.hash.replace(/^#\/?/, "");
  const path = formerPaths[named] ?? named;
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
  leave = page.mount(main, kept.get(page)!);
}

try {
  await init();
  window.addEventListener("hashchange", route);
  route();
} catch (error) {
  app.replaceChildren(el("p", "error", [`계산기를 불러오지 못했어요: ${error}`]));
}
