// Sets a page of text into wing-shaped line slots: one face per script, greedy breaking measured on a canvas,
// justified by word spacing (letter spacing where a script has no spaces), the size fitted so the page fills the wings.

import { Pt, Span, scan, intersect, subtract } from "./geometry";

export type Face = { family: string; weight: number; lh: number; spaced: boolean };
export type Line = { x0: number; x1: number; y: number; text: string; p: number; ws: number; ls: number; loose: boolean };
export type Set = { size: number; lh: number; lines: Line[]; cut: boolean; head: { x0: number; x1: number; y: number; text: string; size: number } | null;
  folio: { x0: number; x1: number; y: number } | null; rest: string[]; restContinues: boolean };

const G = (family: string, weight = 500, lh = 1.3, spaced = true): Face => ({ family, weight, lh, spaced });
const FACES: Record<string, Face> = {
  Latin: G("EB Garamond"), Cyrillic: G("EB Garamond"), Greek: G("EB Garamond"),
  Arabic: G("Amiri", 400, 1.55), Hebrew: G("Frank Ruhl Libre", 500, 1.35),
  Devanagari: G("Noto Serif Devanagari", 500, 1.6), Bengali: G("Noto Serif Bengali", 500, 1.6),
  Gurmukhi: G("Noto Serif Gurmukhi", 500, 1.6), Gujarati: G("Noto Serif Gujarati", 500, 1.6),
  Oriya: G("Noto Serif Oriya", 500, 1.6), Tamil: G("Noto Serif Tamil", 500, 1.6), Telugu: G("Noto Serif Telugu", 500, 1.65),
  Kannada: G("Noto Serif Kannada", 500, 1.65), Malayalam: G("Noto Serif Malayalam", 500, 1.6), Sinhala: G("Noto Serif Sinhala", 500, 1.6),
  Han: G("Noto Serif SC", 500, 1.55, false), Japanese: G("Shippori Mincho", 500, 1.55, false), Hangul: G("Noto Serif KR", 500, 1.5),
  Thai: G("Noto Serif Thai", 500, 1.7, false), Lao: G("Noto Serif Lao", 500, 1.7, false), Khmer: G("Noto Serif Khmer", 500, 1.75, false),
  Myanmar: G("Noto Serif Myanmar", 500, 1.85, false), Tibetan: G("Noto Serif Tibetan", 500, 1.9, false),
  Ethiopic: G("Noto Serif Ethiopic"), Georgian: G("Noto Serif Georgian"), Armenian: G("Noto Serif Armenian"),
};

/** Every family the site may use, for places that mix scripts in one line (canvas captions). */
export const STACK = [...new Set(Object.values(FACES).map(f => `"${f.family}"`))].join(",") + ',"Noto Nastaliq Urdu",serif';

export const faceFor = (script: string, lang: string): Face =>
  lang === "ur" ? G("Noto Nastaliq Urdu", 400, 2.1) : FACES[script] || FACES.Latin;

const loaded = new Map<string, Promise<void>>();
/** Load a face from Google Fonts once (EB Garamond is served from this site); resolves when the glyphs for `sample` can be measured. */
export function loadFace(f: Face, sample: string): Promise<void> {
  const key = `${f.family}:${f.weight}`;
  if (f.family === "EB Garamond") loaded.set(key, Promise.resolve());
  if (!loaded.has(key)) loaded.set(key, new Promise<void>(done => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = `https://fonts.googleapis.com/css2?family=${f.family.replace(/ /g, "+")}:wght@${f.weight}&display=swap`;
    link.onload = link.onerror = () => done();
    document.head.append(link);
  }));
  return loaded.get(key)!.then(() =>
    Promise.race([document.fonts.load(`${f.weight} 20px "${f.family}"`, sample.slice(0, 400)), new Promise(r => setTimeout(r, 4000))]).then(() => {}));
}

type Tok = { t: string; w: number; sp: boolean };   // sp: a space comes before it
const NO_START = /^[、。，．・：；？！）」』】〕〉》ー々ゝゞぁぃぅぇぉっゃゅょァィゥェォッャュョ!),.:;?»”’]/;
const NO_END = /[（「『【〔〈《(«“‘]$/;

function tokens(text: string, lang: string, f: Face, script: string): Tok[] {
  if (f.spaced) return text.split(/\s+/).filter(Boolean).map((t, i) => ({ t, w: 0, sp: i > 0 }));
  const cjk = script === "Han" || script === "Japanese";
  const out: Tok[] = []; let sp = false;
  for (const { segment } of new Intl.Segmenter(lang, { granularity: cjk ? "grapheme" : "word" }).segment(text)) {
    if (!segment.trim()) { sp = out.length > 0; continue; }
    const prev = out[out.length - 1];
    const glue = prev && !sp && (NO_START.test(segment) || NO_END.test(prev.t) || (/^[\w.]+$/.test(segment) && /[\w.]$/.test(prev.t)));
    if (glue) prev.t += segment; else out.push({ t: segment, w: 0, sp });
    sp = false;
  }
  return out;
}

const ctx = document.createElement("canvas").getContext("2d")!;
const widths = new Map<string, number>();
const width = (t: string) => { const k = ctx.font + "|" + t; let w = widths.get(k); if (w === undefined) widths.set(k, (w = ctx.measureText(t).width)); return w; };

// Where the browser itself may hyphenate a word: each long word is set alone in a very narrow box with
// hyphens: auto, and every line break inside it is a place we may break too. No dictionaries shipped.
const hyph = new Map<string, number[]>();
function probe(words: string[], lang: string, font: string) {
  const todo = [...new Set(words)].filter(w => w.length >= 6 && !hyph.has(lang + "|" + w));
  if (!todo.length) return;
  const box = document.createElement("div");
  box.lang = lang;
  box.style.cssText = `position:absolute;left:-99999px;top:0;width:1.9em;font:${font};line-height:2;hyphens:auto;-webkit-hyphens:auto;visibility:hidden`;
  for (const w of todo) box.append(Object.assign(document.createElement("div"), { textContent: w }));
  document.body.append(box);
  // a character that starts a new line sits back at the box's left edge (its top is reported on the line before)
  const range = document.createRange(), x0 = box.getBoundingClientRect().left;
  // only between whole letters: a vowel sign or a combining mark is never parted from the letter it sits on
  const letters = new Intl.Segmenter(lang, { granularity: "grapheme" });
  todo.forEach((w, i) => {
    const node = box.children[i].firstChild as Text, cuts: number[] = [];
    for (const { index: c } of letters.segment(w)) {
      if (c < 2 || c >= w.length - 1) continue;
      range.setStart(node, c); range.setEnd(node, c + 1);
      const r = range.getBoundingClientRect();
      if (r.width && r.left - x0 < 0.5) cuts.push(c);
    }
    hyph.set(lang + "|" + w, cuts);
  });
  box.remove();
}

/** Line slots, top to bottom: the forewing first, then the hindwing where the forewing does not cover it. */
export function slots(fore: Pt[], hind: Pt[], lh: number, keep: Span, pad: number, gap: number) {
  const out: Slot[] = [];
  const run = (poly: Pt[], cover: Pt[] | null) => {
    const ys = poly.map(p => p[1]), bot = Math.max(...ys) - pad * 0.5;
    for (let y = Math.min(...ys) + pad * 0.5; y + lh <= bot; y += lh) {
      const t = y + lh * 0.1, b = y + lh * 0.95;
      let s = intersect(intersect(scan(poly, t), scan(poly, b)), [keep]);
      if (cover) s = subtract(s, [...scan(cover, t), ...scan(cover, (t + b) / 2), ...scan(cover, b)].map(([a, c]) => [a - gap, c + gap] as Span));
      const best = s.map(([a, c]) => [a + pad, c - pad] as Span).filter(([a, c]) => c - a > 8)
        .sort((m, n) => (n[1] - n[0]) - (m[1] - m[0]))[0];
      if (best) out.push({ x0: best[0], x1: best[1], y, fore: !cover });
    }
  };
  run(fore, null); run(hind, fore);
  return out;
}
type Slot = { x0: number; x1: number; y: number; fore: boolean };

/** Fit the paragraphs, under a running head, into the slots at the largest size between max and min. */
export function fit(paras: string[], o: { lang: string; script: string; rtl: boolean; face: Face; max: number; min: number; head: string;
  more: boolean; slotsFor: (lh: number) => Slot[] }): Set {
  const f = o.face, font = (px: number) => `${f.weight} ${px}px "${f.family}"`;
  ctx.font = font(100);
  const space = width(" ");
  const toks = paras.map(p => tokens(p, o.lang, f, o.script));
  for (const ts of toks) for (const k of ts) k.w = width(k.t);
  // hyphens only where the script's own typesetting uses them; Indic, Arabic and the rest break between words
  if (f.spaced && /^(Latin|Cyrillic|Greek)$/.test(o.script)) probe(toks.flat().map(k => k.t), o.lang, font(20));

  let last: Set | null = null;
  for (let S = o.max; S >= o.min - 1e-6; S -= 0.25) {
    const lh = Math.round(S * f.lh * 10) / 10, u = S / 100, all = o.slotsFor(lh), lines: Line[] = [];
    // the running head takes the first slot wide enough for it; the text starts a line below
    const hs = Math.max(9, S * 0.86), hw = width(o.head) * (hs / 100) * 0.86 + o.head.length * hs * 0.09 + 16;
    const hi = all.findIndex(s => s.x1 - s.x0 >= hw);
    const head = hi >= 0 ? { ...all[hi], text: o.head, size: hs } : null;
    // the folio (page number) takes the lowest hindwing slot
    const fi = all.map((s, n) => [s, n] as const).filter(([s]) => !s.fore && s.x1 - s.x0 >= lh * 2.5).pop()?.[1] ?? -1;
    const folio = fi >= 0 ? { x0: all[fi].x0, x1: all[fi].x1, y: all[fi].y } : null;
    const sl = all.filter((s, n) => n > hi + 1 && n !== fi && s.x1 - s.x0 >= lh * 7);
    const cap = space * u * 0.8;   // a justified gap may grow to 1.8 spaces; looser lines sit against the gutter instead
    let si = 0, cut = false, rest: string[] = [], restContinues = false;
    for (let p = 0; p < toks.length && !cut; p++) {
      const ts = toks[p];
      let i = 0, rem: Tok | null = null, first = true;
      while (rem || i < ts.length) {
        if (si >= sl.length) {
          cut = true; restContinues = !!rem || i > 0;   // the rest opens mid-paragraph, so it takes no indent
          const tail = (rem ? rem.t : "") + ts.slice(i).map((k, m) => ((m || rem) && k.sp ? " " : "") + k.t).join("");
          rest = [tail, ...paras.slice(p + 1)];
          break;
        }
        const s = sl[si++]; let x0 = s.x0, x1 = s.x1;
        if (first && p > 0) { if (o.rtl) x1 -= S * 1.2; else x0 += S * 1.2; }
        first = false;
        const W = x1 - x0, parts: string[] = [];
        let w: number, gaps = 0, n = 1;
        if (rem) { parts.push(rem.t); w = rem.w * u; rem = null; } else { parts.push(ts[i].t); w = ts[i].w * u; i++; }
        for (; i < ts.length; i++) {
          const t = ts[i], sp = t.sp ? space * u : 0;
          if (w + sp + t.w * u <= W - 0.5) { parts.push((t.sp ? " " : "") + t.t); w += sp + t.w * u; if (t.sp) gaps++; n++; continue; }
          // the word that does not fit is hyphenated when the line would otherwise be loose
          const cuts = hyph.get(o.lang + "|" + t.t);
          if (cuts && i < ts.length - 1 && W - w > Math.max(2.2 * space * u, W * 0.07)) for (let c = cuts.length - 1; c >= 0; c--) {
            const head = t.t.slice(0, cuts[c]), pre = /[-‐–—]$/.test(head) ? head : head + "-", pw = width(pre) * u;
            if (w + sp + pw > W - 0.5) continue;
            parts.push((t.sp ? " " : "") + pre); w += sp + pw; if (t.sp) gaps++; n++;
            const rest = t.t.slice(cuts[c]); rem = { t: rest, w: width(rest), sp: false }; i++;
            break;
          }
          break;
        }
        const end = !rem && i >= ts.length;
        const want = !end && gaps ? (W - w) / gaps : 0, loose = want > cap;
        const ls = !end && !gaps && n > 1 ? Math.min((W - w) / n, S * 0.3) : 0;
        lines.push({ x0, x1, y: s.y, text: parts.join(""), p, ws: Math.min(want, cap), ls, loose });
      }
    }
    if (cut && !o.more && lines.length) { const l = lines[lines.length - 1]; l.text = l.text.replace(/[\s,;:.–—-]*$/, "…"); l.ws = l.ls = 0; }
    last = { size: S, lh, lines, cut, head, folio, rest, restContinues };
    if (!cut) return last;
  }
  return last!;
}
