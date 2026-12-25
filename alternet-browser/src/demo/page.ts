import type { Lang } from "../i18n";
import type { DemoSite } from "./sites";

/**
 * Stands in for the bridge that the real backend adds to every page: reports
 * the shown page and passes on clicks to other sites and to the web.
 */
const BRIDGE = `
const send = (data) => parent.postMessage({ alternet: 1, ...data }, "*");
const show = (path) => {
  const page = PAGES[path];
  if (!page) return;
  document.title = page.title;
  document.getElementById("page").innerHTML = page.body;
  for (const a of document.querySelectorAll("a")) a.toggleAttribute("aria-current", a.getAttribute("href") === path);
  scrollTo(0, 0);
  SITE_SCRIPT();
  send({ kind: "nav", path, title: page.title });
};
document.addEventListener("click", (event) => {
  const href = event.target.closest?.("a")?.getAttribute("href");
  if (!href) return;
  event.preventDefault();
  if (href.startsWith("/")) show(href);
  else if (href.startsWith("alter://")) send({ kind: "open", url: href });
  else send({ kind: "external", url: href });
});
show(START);
`;

const BASE = `*{box-sizing:border-box}[hidden]{display:none!important}html{-webkit-text-size-adjust:100%}body{margin:0;line-height:1.6}img,svg{display:block;max-width:100%;height:auto}`;

const literal = (value: unknown) => JSON.stringify(value).replace(/</g, "\\u003c");

export function pageUrl(site: DemoSite, path: string, scripts: boolean, lang: Lang): string {
  const pages = Object.fromEntries(
    Object.entries(site.pages).map(([key, page]) => [key, { title: page.title[lang], body: page.body[lang] }]),
  );
  const script = scripts && site.script ? site.script : "";
  const html = `<!doctype html><html lang="${lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><style>${BASE}${site.css}</style></head><body>${site.frame[lang]}<script>const PAGES=${literal(pages)};const START=${literal(path)};const SITE_SCRIPT=()=>{${script}};${BRIDGE}</script></body></html>`;
  return URL.createObjectURL(new Blob([html], { type: "text/html" }));
}
