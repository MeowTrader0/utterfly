// Builds db/seed.sql: the shelf (public-domain books cut into pages), the languages, and one egg edition per
// book per language. Source texts come from Project Gutenberg, or Wikisource where Gutenberg has no original, and are
// cached in db/cache/ (not committed).
//   node scripts/ingest.mjs
import { mkdirSync, existsSync, readFileSync, writeFileSync } from "node:fs";

const HERE = new URL("../db/", import.meta.url).pathname;
const CACHE = HERE + "cache/";
mkdirSync(CACHE, { recursive: true });

const roman = "[IVXL]+";
const BOOKS = [
  { id: "metamorphosis", gid: 22367, title: "Die Verwandlung", title_en: "The Metamorphosis", author: "Franz Kafka",
    year: 1915, lang: "de", priority: 3, start: /^I\.$/m, chapter: line => line.match(/^(I|II|III)\.$/)?.[1] },
  { id: "gift-of-the-magi", gid: 7256, title: "The Gift of the Magi", title_en: "The Gift of the Magi", author: "O. Henry",
    year: 1905, lang: "en", priority: 2, start: /^by O\. Henry$/m, skipStart: true },
  { id: "christmas-carol", gid: 46, title: "A Christmas Carol", title_en: "A Christmas Carol", author: "Charles Dickens",
    year: 1843, lang: "en", priority: 2, start: /^STAVE I:/m,
    chapter: line => { const m = line.match(/^STAVE ([IV]+):\s+(.+)$/); return m && `${m[1]}. ${cap(m[2])}`; } },
  { id: "happy-prince", gid: 902, title: "The Happy Prince", title_en: "The Happy Prince", author: "Oscar Wilde",
    year: 1888, lang: "en", priority: 1, start: /^The Happy Prince\.$/m, skipStart: true, end: /^The Nightingale and the Rose\.$/m },
  { id: "alice", gid: 11, title: "Alice’s Adventures in Wonderland", title_en: "Alice’s Adventures in Wonderland",
    author: "Lewis Carroll", year: 1865, lang: "en", priority: 1, start: /^CHAPTER I\.$/m,
    chapter: line => { const m = line.match(new RegExp(`^CHAPTER (${roman})\\.\\s+(.+)$`)); return m && `${m[1]}. ${m[2]}`; } },
  { id: "little-match-girl", wiki: "https://da.wikisource.org/wiki/Den_lille_Pige_med_Svovlstikkerne", title: "Den lille Pige med Svovlstikkerne",
    title_en: "The Little Match Girl", author: "Hans Christian Andersen", year: 1845, lang: "da", priority: 2 },
  { id: "hansel-and-gretel", gid: 77905, title: "Hänsel und Gretel", title_en: "Hansel and Gretel", author: "Jacob and Wilhelm Grimm",
    year: 1812, lang: "de", priority: 2, start: /^ +Hänsel und Gretel$/m, skipStart: true, end: /^ +Von dem Fischer un syner Fru$/m },
  // the first thirty fables; their titles stay in the text, so every language gets them
  { id: "aesop", gid: 21, title: "Æsop’s Fables", title_en: "Aesop’s Fables", author: "Aesop, translated by George Fyler Townsend",
    year: 1867, lang: "en", priority: 2, start: /^The Lion And The Mouse$/m, end: /^The Fox and the Goat$/m },
];

function cap(s) { return s.toLowerCase().replace(/(^|\s)([a-z])/g, (_, a, b) => a + b.toUpperCase()).replace(/\bOf\b/g, "of").replace(/\bThe\b(?!$)/g, (m, i) => (i ? "the" : m)); }

async function source(b) {
  const f = b.wiki ? `${CACHE}${b.id}.wiki` : `${CACHE}pg${b.gid}.txt`;
  if (!existsSync(f)) {
    const u = b.wiki ? b.wiki.replace("/wiki/", "/w/index.php?action=raw&title=") : `https://www.gutenberg.org/cache/epub/${b.gid}/pg${b.gid}.txt`;
    const r = await fetch(u, { headers: { "user-agent": "utterfly-ingest" } });
    if (!r.ok) throw new Error(`${b.id}: ${r.status}`);
    writeFileSync(f, await r.text());
  }
  return readFileSync(f, "utf8").replace(/\r\n/g, "\n");
}

// a Wikisource page's wikitext as plain text: no templates, categories, links to other languages or markup
const unwiki = t => t.replace(/\{\{[^{}]*\}\}/g, "").replace(/^\[\[[^\]]*\]\]$/gm, "")
  .replace(/\[\[(?:[^|\]]*\|)?([^\]]*)\]\]/g, "$1").replace(/'{2,}/g, "").replace(/<[^>]+>/g, "").trim();

function body(txt, b) {
  if (b.wiki) return unwiki(txt);
  let from;
  if (b.startNth) { const all = [...txt.matchAll(b.start)]; from = all[b.startNth - 1].index; }
  else from = txt.search(b.start);
  if (from < 0) throw new Error(`${b.id}: start not found`);
  if (b.skipStart) from = txt.indexOf("\n", from) + 1;
  let to = txt.search(/^\*\*\* END OF THE PROJECT GUTENBERG/m);
  if (b.end) { const e = txt.slice(from).search(b.end); if (e > 0) to = from + e; }
  return txt.slice(from, to);
}

const words = s => s.split(/\s+/).filter(Boolean).length;
const junk = p => /^\[(Illustration|Picture)[^\]]*\]$/.test(p) || /^(\*\s*)+$/.test(p) || /^THE END\.?$/i.test(p);

function paragraphs(text) {
  return text.split(/\n\s*\n/)
    .map(p => p.split("\n").map(l => l.trim()).join(" ")
      .replace(/\[(Illustration|Picture)[^\]]*\]/g, "")
      .replace(/\s*--\s*/g, " – ").replace(/ – ([»«“”"’,.;:!?])/g, " –$1")
      .replace(/_([^_]+)_/g, "$1").replace(/\s+/g, " ").trim())
    .filter(p => p && !junk(p));
}

// cut one long paragraph at sentence ends into pieces of about `max` words.
// It splits only on the space after a sentence end, so no character is ever dropped.
function splitLong(p, max) {
  if (words(p) <= max) return [p];
  const sentences = p.split(/(?<=[.!?…][»«“”’"]?)\s+/);
  const out = []; let cur = "";
  for (const s of sentences) {
    if (cur && words(cur + " " + s) > max) { out.push(cur); cur = ""; }
    cur = cur ? cur + " " + s : s;
  }
  if (cur) out.push(cur);
  return out;
}
const squash = s => s.replace(/\s+/g, "");

function pages(b, text) {
  const paras = paragraphs(text);
  const chapters = [], kept = []; let cur = { label: "", paras: [] };
  for (let i = 0; i < paras.length; i++) {
    const head = b.chapter?.(paras[i]);
    if (head) {
      if (cur.paras.length) chapters.push(cur);
      let label = head;
      if (b.titled && paras[i + 1]) label = `${head}. ${paras[++i]}`;
      cur = { label, paras: [] };
      continue;
    }
    kept.push(paras[i]);
    cur.paras.push(...splitLong(paras[i], 300));
  }
  if (cur.paras.length) chapters.push(cur);

  const out = [];
  for (const ch of chapters) {
    let pg = [];
    for (const p of ch.paras) {
      const w = words(pg.join(" "));
      if (pg.length && ((w >= 200 && w + words(p) > 330) || w + words(p) > 420)) { out.push({ chapter: ch.label, paras: pg }); pg = []; }
      pg.push(p);
    }
    if (pg.length) {
      // a short tail joins the page before it in the same chapter
      const last = out[out.length - 1];
      if (last && last.chapter === ch.label && words(pg.join(" ")) < 90) last.paras.push(...pg);
      else out.push({ chapter: ch.label, paras: pg });
    }
  }
  // the pages must hold every character of the book, in order (headings aside)
  const book = squash(chapters.flatMap(c => c.paras).join("")), cut = squash(out.flatMap(p => p.paras).join(""));
  if (book !== cut) throw new Error(`${b.id}: pages lost text (${book.length} vs ${cut.length} characters)`);
  if (squash(kept.join("")) !== book) throw new Error(`${b.id}: splitting long paragraphs lost text`);
  return out;
}

const q = v => (v === null || v === undefined ? "NULL" : typeof v === "number" ? String(v) : `'${String(v).replace(/'/g, "''")}'`);
const sql = [];
const langs = readFileSync(HERE + "languages.tsv", "utf8").trim().split("\n").slice(1).map(l => {
  const [code, name, native, script, rtl, speakers] = l.split("\t");
  return { code, name, native, script, rtl: +rtl, speakers: +speakers };
});
for (const l of langs) sql.push(`INSERT INTO languages VALUES (${[l.code, l.name, l.native, l.script, l.rtl, l.speakers].map(q).join(",")});`);

let shelf = 0;
for (const b of BOOKS) {
  const ps = pages(b, body(await source(b), b));
  const total = ps.reduce((s, p) => s + words(p.paras.join(" ")), 0);
  sql.push(`INSERT INTO books VALUES (${[b.id, b.title, b.title_en, b.author, b.year, b.lang, b.wiki || `https://www.gutenberg.org/ebooks/${b.gid}`, ps.length, total, ++shelf].map(q).join(",")});`);
  ps.forEach((p, i) => sql.push(`INSERT INTO pages VALUES (${[b.id, i + 1, p.chapter, p.paras.join("\n\n"), p.paras.length, words(p.paras.join(" "))].map(q).join(",")});`));
  for (const l of langs) if (l.code !== b.lang) sql.push(`INSERT INTO editions (book_id, lang, priority) VALUES (${q(b.id)},${q(l.code)},${b.priority});`);
  const sizes = ps.map(p => words(p.paras.join(" ")));
  console.log(`${b.id}: ${ps.length} pages, ${total} words, page words ${Math.min(...sizes)}-${Math.max(...sizes)}, chapters ${[...new Set(ps.map(p => p.chapter))].join(" | ")}`);
}
writeFileSync(HERE + "seed.sql", sql.join("\n") + "\n");
console.log(`seed.sql: ${sql.length} statements, ${langs.length} languages`);
