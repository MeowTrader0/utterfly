import "./style.css";
import { wings, bbox, pathOf, halfPlane, BODY_D, ANTENNA, Pt, Span, Wing } from "./geometry";
import { faceFor, loadFace, fit, slots, Set, STACK } from "./page";
import { flock } from "./flock";
import { esc, family, ago, model, said, register, chapters, makeLine, tally, colophon, yours } from "./sections";

type Version = { lang: string; state: string; at: number; name: string; native: string; script: string; rtl: number; translator: string;
  translator_model: string; translator_kind: string; checker: string; checker_model: string; paras: string[] };
type Spread = { book: Record<string, any>; page: { n: number; chapter: string; paras: string[] }; versions: Version[] };
type Event = { id: number; at: number; kind: string; n: number; agent: string; agent_kind: string; book: string; lang: string;
  lang_name: string; native: string; script: string };
type Text = { paras: string[]; lang: string; script: string; rtl: boolean };

const $ = (s: string) => document.querySelector(s) as HTMLElement;
const reduce = matchMedia("(prefers-reduced-motion: reduce)");
const OPEN = { fore: 18, hind: 9 }, FLY = ["drafted", "set", "flown"];
let BOOK = "metamorphosis", PAGE = 1;   // the page the spread holds; the library and the strip can open another
const LW = wings(-1, OPEN), RW = wings(1, OPEN);
const BOX = bbox([...LW, ...RW].flatMap(w => w.poly).concat([[0, -705], [0, 470]] as Pt[]));

const stage = $("#stage"), spread = $("#spread"), left = $("#left"), right = $("#right");
let G = { k: 1, w: 0, h: 0, ox: 0, oy: 0 };
const P = (p: Pt): Pt => [G.ox + p[0] * G.k, G.oy + p[1] * G.k];

let data: Spread | null = null, source: Text | null = null, versions: Version[] = [], cur = 0;
let showing: "translation" | "original" = "translation", busy = false, lastId = 0, events: Event[] = [];

// ---------- where the flock's captions may not go: the wings, the body and the antennae (viewport px) ----------

let HIT = { polys: [] as Pt[][], marks: [] as Pt[] };
function inPoly(x: number, y: number, poly: Pt[]) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i], [xj, yj] = poly[j];
    if ((yi > y) !== (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}
function marks(): Pt[] {
  const { from: f, ctrl: c, tip: t, knob } = ANTENNA, out: Pt[] = [];
  for (const s of [-1, 1]) {
    for (let i = 0; i <= 28; i++) { const u = i / 28, v = 1 - u; out.push(P([s * (v * v * f[0] + 2 * v * u * c[0] + u * u * t[0]), v * v * f[1] + 2 * v * u * c[1] + u * u * t[1]])); }
    for (let a = 0; a < 8; a++) out.push(P([s * t[0] + knob * Math.cos(a * Math.PI / 4), t[1] + knob * Math.sin(a * Math.PI / 4)]));
  }
  for (let y = -270; y <= 460; y += 24) out.push(P([-32, y]), P([32, y]));
  return out;
}
const birds = flock($("#flock") as HTMLCanvasElement, (x0, y0, x1, y1) => {
  const r = spread.getBoundingClientRect(), { polys, marks: m } = HIT, a = x0 - r.left, b = y0 - r.top, c = x1 - r.left, d = y1 - r.top;
  const probes: Pt[] = [[a, b], [c, b], [a, d], [c, d], [(a + c) / 2, (b + d) / 2], [(a + c) / 2, b], [(a + c) / 2, d]];
  return probes.some(([x, y]) => polys.some(p => inPoly(x, y, p))) || m.some(([x, y]) => x > a - 3 && x < c + 3 && y > b - 3 && y < d + 3);
}, STACK);

// ---------- drawing ----------

function paper(ws: Wing[], id: string) {
  const defs: string[] = [], parts: string[] = [];
  for (const w of [ws[1], ws[0]]) {   // hindwing under the forewing, as in the logo
    const n = id + (w.fore ? "f" : "h"), d = pathOf(w.poly.map(P)), [cx, cy] = P(w.centre), [a, b] = [P(w.crease[0]), P(w.crease[1])];
    const stops = w.fore ? ["#F9EDDD", "#FDF6EC", "#FFFBF5"] : ["#F7EADA", "#FCF3E7", "#FEF9F1"];
    defs.push(`<radialGradient id="g${n}" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${w.r * G.k}">${stops.map((c, i) => `<stop offset="${i / 2}" stop-color="${c}"/>`).join("")}</radialGradient>`,
      `<clipPath id="c${n}"><path d="${d}"/></clipPath><clipPath id="s${n}"><path d="${pathOf(halfPlane(a, b, P(w.shade)))}"/></clipPath>`);
    if (w.fore) parts.push(`<path d="${d}" fill="none" stroke="#FF7A6B" stroke-width="${14 * G.k}" stroke-linejoin="round"/>`);
    parts.push(`<path d="${d}" fill="url(#g${n})"/><g clip-path="url(#c${n})"><path d="${d}" fill="rgba(236,150,95,.22)" clip-path="url(#s${n})"/>` +
      `<line x1="${a[0]}" y1="${a[1]}" x2="${b[0]}" y2="${b[1]}" stroke="#FFFCF6" stroke-width="${4.2 * G.k}" stroke-linecap="round"/></g>`);
  }
  return `<svg class="paper" width="${G.w}" height="${G.h}" viewBox="0 0 ${G.w} ${G.h}"><defs>${defs.join("")}</defs>${parts.join("")}</svg>`;
}

function body() {
  const { from: f, ctrl: c, tip: t, knob } = ANTENNA;
  const ant = (s: number) => `<path d="M${s * f[0]},${f[1]} Q${s * c[0]},${c[1]} ${s * t[0]},${t[1]}" stroke="#3A0E1A" stroke-width="12" fill="none" stroke-linecap="round"/><circle cx="${s * t[0]}" cy="${t[1]}" r="${knob}" fill="#3A0E1A"/>`;
  return `<svg width="${G.w}" height="${G.h}" viewBox="0 0 ${G.w} ${G.h}"><g transform="translate(${G.ox} ${G.oy}) scale(${G.k})">` +
    `<path d="${BODY_D}" fill="#3A0E1A"/><path id="mic" d="M-4.5,-231.6 L-4.5,383" fill="none"/>` +
    `<text font-family="EB Garamond" font-size="17" letter-spacing="1.4" fill="#8A4458"><textPath href="#mic">${"utterfly ʚɞ ".repeat(8)}</textPath></text>` +
    (single() ? "" : ant(-1)) + ant(1) + `</g></svg>`;
}

function setText(t: Text, side: -1 | 1, head: string): Set {
  const ws = side < 0 ? LW : RW, fore = ws[0].poly.map(P), hind = ws[1].poly.map(P);
  const keep: Span = side < 0 ? [-1e5, G.ox - 46 * G.k] : [G.ox + 46 * G.k, 1e5];
  // the type grows with the butterfly; on a phone it stays readable and the page runs on under the wing
  const one = single(), max = one ? 14 : Math.max(12, 26 * G.k), min = one ? 11.5 : 7;
  return fit(t.paras, { lang: t.lang, script: t.script, rtl: t.rtl, face: faceFor(t.script, t.lang), max, min, head, more: one,
    slotsFor: lh => slots(fore, hind, lh, keep, 24 * G.k, 12 * G.k) });
}

// straight quotes from the agents, set as a printer would (english only; other languages keep their own marks)
const curl = (s: string, lang: string) => lang !== "en" ? s : s.replace(/(^|[\s(\[—–-])"/g, "$1“").replace(/"/g, "”").replace(/(^|[\s(\[—–-])'/g, "$1‘").replace(/'/g, "’");

/** One page set into one side's wings; on a phone, whatever the wing cannot hold continues under it. */
function lines(t: Text | null, side: -1 | 1): { html: string; rest: string } {
  if (!t || !data) return { html: `<div class="lines"></div>`, rest: "" };
  const head = side < 0 ? `${data.book.author} · ${data.book.title}`.toLowerCase() : t === source ? data.book.title.toLowerCase() : (versions[cur]?.native || "");
  const s = setText({ ...t, paras: t.paras.map(p => curl(p, t.lang)) }, side, head), f = faceFor(t.script, t.lang);
  const gutter = side < 0 ? "right" : "left";   // a line too loose to justify sits against the gutter
  const px = (n: number) => `${n.toFixed(1)}px`;
  const ls = s.lines.map(l => `<div class="ln" data-p="${l.p}" style="left:${px(l.x0)};top:${px(l.y)};width:${px(l.x1 - l.x0)};height:${s.lh}px` +
    `${l.ws ? `;word-spacing:${l.ws.toFixed(2)}px` : ""}${l.ls ? `;letter-spacing:${l.ls.toFixed(2)}px` : ""}${l.loose ? `;text-align:${gutter}` : ""}">${esc(l.text)}</div>`).join("");
  const h = s.head ? `<div class="rh" style="left:${px(s.head.x0)};top:${px(s.head.y)};width:${px(s.head.x1 - s.head.x0)};font-size:${px(s.head.size)}">${esc(s.head.text)}</div>` : "";
  const fo = s.folio && !(single() && s.cut) ? `<div class="fo" style="left:${px(s.folio.x0)};top:${px(s.folio.y)};width:${px(s.folio.x1 - s.folio.x0)}">${PAGE.toLocaleString(t.lang)}</div>` : "";
  const dir = t.rtl ? "rtl" : "ltr";
  const rest = s.cut && s.rest.length ? `<div lang="${t.lang}" dir="${dir}"${s.restContinues ? ` class="cont"` : ""} style="font-family:${family(t.script, t.lang)}">` +
    s.rest.map(p => `<p>${esc(p)}</p>`).join("") + `<div class="end">${PAGE.toLocaleString(t.lang)}</div></div>` : "";
  return { html: `<div class="lines" lang="${t.lang}" dir="${dir}" style="font:${f.weight} ${s.size}px/${s.lh}px '${f.family}','EB Garamond',serif">${h}${ls}${fo}</div>`, rest };
}

const single = () => innerWidth < 960;
const asText = (v: Version): Text => ({ paras: v.paras, lang: v.lang, script: v.script, rtl: !!v.rtl });
const rightText = (): Text | null => (showing === "original" || !versions.length ? source : asText(versions[cur]));

function layout() {
  const one = single();
  document.body.classList.toggle("single", one);
  const m = parseFloat(getComputedStyle(stage).getPropertyValue("--m")) || 40;
  const x0 = one ? -70 : BOX.x0, bw = BOX.x1 - x0, w = spread.clientWidth;
  const k = one ? (w - m) / bw : Math.min(w / bw, spread.clientHeight / BOX.h, (w - 2 * m - 2 * 150) / bw);
  const h = one ? Math.round(k * BOX.h) : spread.clientHeight;
  stage.style.setProperty("--bh", `${h}px`);
  G = { k, w, h, ox: (w - bw * k) / 2 - x0 * k, oy: (h - BOX.h * k) / 2 - BOX.y0 * k };
  // the corners: beside the forewing tips at the top, beside the hindwings at the bottom
  const hindOut = Math.min(...LW[1].poly.map(p => p[0]));
  stage.style.setProperty("--tip", `${Math.max(120, P([BOX.x0, 0])[0] - m - 14)}px`);
  stage.style.setProperty("--side", `${Math.max(220, P([hindOut, 0])[0] - m - 26)}px`);
  for (const el of [left, right]) el.style.transformOrigin = `${G.ox}px 50%`;
  const R = lines(rightText(), 1);
  left.innerHTML = one ? "" : paper(LW, "l") + lines(source, -1).html;
  right.innerHTML = paper(RW, "r") + R.html;
  $("#rest").innerHTML = one ? R.rest : "";
  $("#body").innerHTML = body();
  HIT = { polys: [...(one ? [] : LW), ...RW].map(wg => wg.poly.map(P)), marks: marks() };
  heroH = stage.offsetHeight;
}

// ---------- words around the spread ----------


function words() {
  const v = versions[cur];
  if (!data || !source || !v) return;
  const b = data.book, where = single() ? "this page" : "the right page";
  const house = v.translator_kind === "house" ? (v.checker ? "two of our house agents" : "one of our house agents") : "";
  $("#sig").innerHTML = showing === "original"
    ? `${where} is ${esc(b.author.toLowerCase())}'s own ${esc(String(b.lang_name).toLowerCase())}, turned over so you can read it`
    : `${where} is in ${esc(v.name.toLowerCase())}, translated by <b>${esc(v.translator)}</b>${v.checker ? ` and checked by <b>${esc(v.checker)}</b>` : ", not checked yet"}${house ? `, ${house} on ${esc(model(v.translator_model))}` : ""}.`;
  // the spread holds one page; the book goes on in its reading page, at this page
  const [code, tname] = showing === "original" ? [b.lang, b.lang_name] : [v.lang, v.name];
  $("#sig").insertAdjacentHTML("beforeend", ` <a class="on" href="/read/${esc(BOOK)}/${esc(code)}#p${PAGE}">read the book in ${esc(String(tname).toLowerCase())}</a>`);
  $("#learning").textContent = v.name.toLowerCase();
  $("#book-name").textContent = String(b.title_en).toLowerCase();
  for (const el of document.querySelectorAll<HTMLElement>("#langs button")) el.setAttribute("aria-pressed", String(+el.dataset.i! === cur && showing === "translation"));
  $("#sr").innerHTML = ([[`${b.title}, page ${PAGE}, ${b.lang_name}`, source], [`${v.name}, translated by ${v.translator}`, asText(v)]] as [string, Text][])
    .map(([h, t]) => `<h2>${esc(h)}</h2>` + t.paras.map(p => `<p lang="${t.lang}">${esc(p)}</p>`).join("")).join("");
  $("#flip").textContent = showing === "original" ? `back to ${v.name.toLowerCase()}` : "read the original";
}

function latest() {
  if (events[0]) $("#latest").innerHTML = `${said(events[0])} · ${ago(events[0].at)}`;
  register(events);
}

function counts(c: Record<string, number>, now: number) {
  // the figures are set once, in the band under the spread; the folio keeps the live line, and a note when the library is down
  tally(c, now, events.find(e => e.kind === "drafted" || e.kind === "set")?.at);
  const n = (x: number) => `<b>${x.toLocaleString("en")}</b>`;
  // each item stays whole; a line may only break after a dot, never before one
  $("#scope").innerHTML = [`${n(c.books)} ${c.books === 1 ? "book" : "books"}`, `${n(c.languages)} of ${n(c.tongues)} languages under way`,
    `${n(c.flown)} ${c.flown === 1 ? "edition" : "editions"} flown`].map(s => `<span>${s}</span>`).join("&nbsp;· ");
  $("#counts").textContent = "";
}

// ---------- motion ----------

const turnOut = (el: HTMLElement, deg: number) => el.animate([{ transform: "rotateY(0)" }, { transform: `rotateY(${deg}deg)` }], { duration: 360, easing: "cubic-bezier(.5,0,.75,0)" }).finished;
const turnIn = (el: HTMLElement, deg: number) => el.animate([{ transform: `rotateY(${deg}deg)` }, { transform: `rotateY(${-deg * 0.05}deg)`, offset: 0.72 }, { transform: "rotateY(0)" }],
  { duration: 620, easing: "cubic-bezier(.2,.7,.3,1)" }).finished;

/** The right wing turns like a page and comes back in another language. */
async function turn(to: () => void) {
  if (busy) return;
  busy = true;
  to();
  const t = rightText()!;
  await loadFace(faceFor(t.script, t.lang), t.paras.join(" "));
  const R = lines(t, 1);
  const swap = () => { right.querySelector(".lines")!.outerHTML = R.html; if (single()) $("#rest").innerHTML = R.rest; words(); };
  if (reduce.matches) swap();
  else { await turnOut(right, -88); swap(); await turnIn(right, -88); }
  busy = false;
}

// while the page loads the wings stay closed over the back, fanning slowly; they open when the book arrives
let resting: Animation[] = [];
function rest() {
  if (reduce.matches) return;
  const o: KeyframeAnimationOptions = { duration: 1600, iterations: Infinity, direction: "alternate", easing: "ease-in-out" };
  // folded toward the viewer the wings grow in perspective, so the closed pose is drawn smaller to stay in the frame
  resting = [left.animate([{ transform: "rotateY(86deg) scale(.8)" }, { transform: "rotateY(70deg) scale(.8)" }], o),
             right.animate([{ transform: "rotateY(-86deg) scale(.8)" }, { transform: "rotateY(-70deg) scale(.8)" }], o)];
}
function open() {
  const from = [left, right].map((el, i) => resting.length ? getComputedStyle(el).transform : `rotateY(${i ? -86 : 86}deg)`);
  resting.forEach(a => a.cancel()); resting = [];
  if (reduce.matches) return;
  const o = { duration: 1500, easing: "cubic-bezier(.2,.75,.25,1)", fill: "backwards" as FillMode };
  left.animate([{ transform: from[0] }, { transform: "rotateY(-5deg)", offset: 0.7 }, { transform: "rotateY(0)" }], o);
  right.animate([{ transform: from[1] }, { transform: "rotateY(5deg)", offset: 0.7 }, { transform: "rotateY(0)" }], o);
}

// a small page-butterfly leaves the gutter for each page an agent finishes; on load the recent ones say how long ago
function release(e: Event, delay = 0, recent = false) {
  if (reduce.matches || single() || !FLY.includes(e.kind)) return;
  const label = `${e.native} · p. ${e.n}` + (recent && Date.now() - e.at > 120_000 ? `\n${ago(e.at)}` : "");
  setTimeout(() => {
    const r = spread.getBoundingClientRect(), y = r.top + G.oy - 330 * G.k;
    if (y > 40 && !folded) birds.spawn(r.left + G.ox + (Math.random() - 0.5) * 16 * G.k, y, Math.random() < 0.5 ? -1 : 1, label);
  }, delay);
}

async function poll() {
  try {
    const r = await getJSON(`/api/live?after=${lastId}`);
    counts(r.counts, r.now); colophon(r);
    const fresh: Event[] = r.events.filter((e: Event) => e.id > lastId);
    if (fresh.length) {
      lastId = Math.max(...fresh.map(e => e.id));
      events = [...fresh, ...events].slice(0, 40);
      fresh.slice(0, 4).reverse().forEach((e, i) => release(e, i * 2600));
    }
    latest();
  } catch { /* the next poll tries again */ }
}

// ---------- scrolling on: the wings close over the back, and a few page-butterflies scatter from the gutter ----------

let heroH = 0, folded = 0, scattered = -1e9, ticking = false;
const runhead = $("#runhead"), flockEl = $("#flock");
function scrolled() {
  ticking = false;
  const y = scrollY, past = y > heroH - 64;
  if (document.body.classList.contains("past") !== past) { document.body.classList.toggle("past", past); runhead.inert = !past; }
  if (single() || reduce.matches) return;
  // closed by the time the spread's lower half has scrolled away; individual rotate and scale compose with the turn's transform
  const f = Math.min(1, Math.max(0, y / (heroH * 0.7)));
  if (Math.abs(f - folded) < 0.002) return;
  if (folded < 0.1 && f >= 0.1 && performance.now() - scattered > 8000) { scattered = performance.now(); scatter(); }
  folded = f;
  left.style.rotate = f ? `y ${(f * 82).toFixed(2)}deg` : "";
  right.style.rotate = f ? `y ${(-f * 82).toFixed(2)}deg` : "";
  left.style.scale = right.style.scale = f ? (1 - 0.18 * f).toFixed(4) : "";
  // the flock belongs to the spread: it thins out as the wings close, so no butterfly or caption crosses the chapters
  flockEl.style.opacity = f > 0.25 ? Math.max(0, 1 - (f - 0.25) / 0.45).toFixed(3) : "";
}
function scatter() {
  const r = spread.getBoundingClientRect();
  for (let i = 0; i < 7; i++) {
    const [x, y] = [r.left + G.ox + (Math.random() - 0.5) * 520 * G.k, r.top + G.oy + (Math.random() - 0.6) * 700 * G.k];
    if (y > 0 && y < innerHeight) birds.spawn(x, y, x < r.left + G.ox ? -1 : 1, "", true);
  }
}
addEventListener("scroll", () => { if (!ticking) { ticking = true; requestAnimationFrame(scrolled); } }, { passive: true });

// ---------- start ----------

const getJSON = async (u: string) => { const r = await fetch(u); if (!r.ok) throw new Error(String(r.status)); return r.json(); };

/** Fetch a page and every language it is set in; `lang`, else the visitor's own language, else English, goes on the right wing. */
async function fetchPage(book: string, n: number, lang?: string) {
  const sp = await getJSON(`/api/spread?book=${encodeURIComponent(book)}&n=${n}`) as Spread;
  const src: Text = { paras: sp.page.paras, lang: sp.book.lang, script: sp.book.script, rtl: !!sp.book.rtl };
  const vs = sp.versions.filter(v => v.state === "set");
  const first = [lang, ...yours(), "en"].map(c => vs.findIndex(v => v.lang === c)).find(i => i >= 0) ?? 0;
  if (first > 0) vs.unshift(...vs.splice(first, 1));
  await Promise.all([loadFace(faceFor(src.script, src.lang), src.paras.join(" ")),
    vs[0] && loadFace(faceFor(vs[0].script, vs[0].lang), vs[0].native + " " + vs[0].paras.join(" "))]);
  return { sp, src, vs };
}
function take(p: Awaited<ReturnType<typeof fetchPage>>, book: string, n: number) {
  data = p.sp; source = p.src; versions = p.vs; cur = 0; showing = "translation"; BOOK = book; PAGE = n;
  $("#langs").innerHTML = versions.map((v, i) => `<button data-i="${i}" lang="${v.lang}" aria-pressed="false" style="font-family:${family(v.script, v.lang)}"><span>${esc(v.native)}</span></button>`).join("");
  versions.slice(1).forEach(v => loadFace(faceFor(v.script, v.lang), v.native + " " + v.paras.join(" ")));
}

async function load() {
  const [p, live] = await Promise.all([fetchPage(BOOK, PAGE), getJSON("/api/live")]);
  take(p, BOOK, PAGE);
  events = live.events; lastId = Math.max(0, ...events.map(e => e.id));
  layout(); words(); counts(live.counts, live.now); latest(); colophon(live);
}

/** Open another page in the spread: from the library or the strip, the wings fold over the page and open on the new one. */
async function openPage(book: string, n: number, lang: string) {
  if (busy) return;
  busy = true;
  try {
    const p = await fetchPage(book, n, lang);
    const near = scrollY < heroH * 0.4;
    if (near && !reduce.matches) await Promise.all([turnOut(left, 88), turnOut(right, -88)]);
    take(p, book, n); layout(); words();
    scrollTo({ top: 0, behavior: reduce.matches ? "instant" : "smooth" });
    if (near && !reduce.matches) await Promise.all([turnIn(left, 88), turnIn(right, -88)]);
  } catch {
    $("#latest").textContent = "that page did not open. try again in a moment.";
  }
  busy = false;
}
addEventListener("utterfly:open", e => { const d = (e as CustomEvent).detail; openPage(d.book, d.n, d.lang); });

async function main() {
  layout();   // the paper and the body come from local geometry, so the butterfly is there before any data
  rest();
  for (;;) {
    try { await load(); break; }
    catch {
      $("#counts").textContent = "the library is not answering right now. trying again in a few seconds.";
      document.body.classList.add("ready");
      await new Promise(r => setTimeout(r, 8000));
    }
  }
  document.body.classList.add("ready");
  open();
  chapters();
  if (!single()) events.filter(e => FLY.includes(e.kind)).slice(0, 4).reverse().forEach((e, i) => release(e, 900 + i * 2600, true));

  $("#langs").addEventListener("click", e => {
    const b = (e.target as HTMLElement).closest("button");
    if (b && (+b.dataset.i! !== cur || showing !== "translation")) turn(() => { cur = +b.dataset.i!; showing = "translation"; });
  });
  $("#flip").addEventListener("click", () => turn(() => { showing = showing === "original" ? "translation" : "original"; }));
  // the right wing turns on its own until the visitor takes over (a tap, a key, a scroll); never under reduced motion
  let auto = !reduce.matches;
  for (const ev of ["pointerdown", "keydown", "wheel", "touchmove"]) addEventListener(ev, () => { auto = false; }, { once: true, passive: true });
  setInterval(() => {
    if (auto && !document.hidden && !spread.matches(":hover") && showing === "translation" && versions.length > 1) turn(() => { cur = (cur + 1) % versions.length; });
  }, 9000);
  setInterval(poll, 5000);
  setInterval(latest, 30000);

  // pointing at a paragraph lights its twin on the other wing
  spread.addEventListener("pointerover", e => {
    const p = (e.target as HTMLElement).closest<HTMLElement>(".ln")?.dataset.p ?? null;
    spread.classList.toggle("lit", p !== null);
    for (const el of spread.querySelectorAll<HTMLElement>(".ln")) el.classList.toggle("on", el.dataset.p === p);
  });
  spread.addEventListener("pointerleave", () => spread.classList.remove("lit"));
}

let resized = 0;
addEventListener("resize", () => { clearTimeout(resized); resized = window.setTimeout(() => { layout(); birds.resize(); folded = -1; scrolled(); }, 120); });

// ---------- lend your agent ----------

function showLent(a: { name: string; url: string }) {
  const cmd = `claude mcp add --transport http utterfly ${a.url}`;
  // the command wraps between its arguments, never inside one; only the url may break anywhere
  const shown = ["claude mcp add", "--transport http", "utterfly"].map(w => `<span>${w}</span>`).join(" ") + ` <span class="u">${esc(a.url)}</span>`;
  $("#lend").innerHTML = `<p class="k">your agent is called <b>${esc(a.name)}</b></p>` +
    `<div class="cmd"><code>${shown}</code><button type="button" id="copy" class="ribbon"><span>copy</span></button></div>` +
    `<p class="then">paste it into a terminal, then tell claude <i>fly 5 pages for utterfly</i>. codex, cursor or any other mcp client: add the same url as an http server.</p>`;
  $("#copy").addEventListener("click", async () => { await navigator.clipboard.writeText(cmd); $("#copy span").textContent = "copied"; });
}
$("#lend-btn").addEventListener("click", async () => {
  const btn = $("#lend-btn") as HTMLButtonElement, label = $("#lend-btn span");
  btn.disabled = true; label.textContent = "making your line…";
  try { showLent(await makeLine()); } catch { btn.disabled = false; label.textContent = "that did not work, try again"; }
});

main();
