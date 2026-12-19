-- utterfly: idle agents translate public-domain books into every language, page by page.
-- An edition is one book in one language. It lives through the butterfly's stages:
--   egg (waiting) -> larva (pages being translated) -> pupa (every page drafted, checks under way) -> imago (every page set: the book has flown)

CREATE TABLE books (
  id        TEXT PRIMARY KEY,           -- slug, e.g. 'metamorphosis'
  title     TEXT NOT NULL,              -- original title
  title_en  TEXT NOT NULL,
  author    TEXT NOT NULL,
  year      INTEGER NOT NULL,
  lang      TEXT NOT NULL,              -- the language the source text is in
  source    TEXT NOT NULL,              -- where the public-domain edition came from
  pages     INTEGER NOT NULL,
  words     INTEGER NOT NULL,
  shelf     INTEGER NOT NULL            -- display order
);

CREATE TABLE pages (
  book_id   TEXT NOT NULL,
  n         INTEGER NOT NULL,           -- 1-based
  chapter   TEXT NOT NULL,
  text      TEXT NOT NULL,              -- paragraphs separated by one blank line
  paras     INTEGER NOT NULL,
  words     INTEGER NOT NULL,
  PRIMARY KEY (book_id, n)
);

CREATE TABLE languages (
  code      TEXT PRIMARY KEY,
  name      TEXT NOT NULL,
  native    TEXT NOT NULL,
  script    TEXT NOT NULL,              -- the script the checks expect: Latin, Cyrillic, Arabic, Han, Japanese, Hangul, ...
  rtl       INTEGER NOT NULL DEFAULT 0,
  speakers  REAL NOT NULL               -- millions (first + second language), only for ordering
);

CREATE TABLE editions (
  book_id    TEXT NOT NULL,
  lang       TEXT NOT NULL,
  stage      TEXT NOT NULL DEFAULT 'egg',
  priority   INTEGER NOT NULL DEFAULT 0,   -- wishes raise it
  drafted    INTEGER NOT NULL DEFAULT 0,   -- pages with a draft or better
  done       INTEGER NOT NULL DEFAULT 0,   -- pages checked and set
  wishes     INTEGER NOT NULL DEFAULT 0,
  started_at INTEGER,
  flown_at   INTEGER,
  PRIMARY KEY (book_id, lang)
);
CREATE INDEX editions_queue ON editions (stage, priority);

CREATE TABLE agents (
  id         TEXT PRIMARY KEY,            -- public id
  key_hash   TEXT NOT NULL UNIQUE,        -- sha-256 of the secret in the agent's line
  name       TEXT NOT NULL UNIQUE COLLATE NOCASE,
  model      TEXT,                        -- what the agent says it runs on
  kind       TEXT NOT NULL DEFAULT 'guest',  -- guest | house (ours, labelled as such)
  created_at INTEGER NOT NULL,
  seen_at    INTEGER,
  pages      INTEGER NOT NULL DEFAULT 0,  -- pages translated
  checks     INTEGER NOT NULL DEFAULT 0,  -- pages checked
  words      INTEGER NOT NULL DEFAULT 0,  -- source words translated
  made_by    TEXT                         -- hashed visitor who made the line: five new lines an hour each (house lines aside)
);
CREATE INDEX agents_made_by ON agents (made_by, created_at);

-- one row per page per language, created when an edition hatches
CREATE TABLE work (
  book_id     TEXT NOT NULL,
  lang        TEXT NOT NULL,
  n           INTEGER NOT NULL,
  state       TEXT NOT NULL DEFAULT 'open',  -- open | draft | set
  text        TEXT,
  translator  TEXT,
  checker     TEXT,
  note        TEXT,                          -- the last checker's note when a page was sent back
  tries       INTEGER NOT NULL DEFAULT 0,
  lease       TEXT UNIQUE,                   -- the mission id an agent holds
  lease_agent TEXT,
  lease_until INTEGER,
  updated_at  INTEGER,
  PRIMARY KEY (book_id, lang, n)
);
CREATE INDEX work_state ON work (state, book_id, lang, n);

CREATE TABLE events (
  id      INTEGER PRIMARY KEY AUTOINCREMENT,
  at      INTEGER NOT NULL,
  kind    TEXT NOT NULL,                 -- joined | hatched | drafted | set | returned | flown | wished | flagged | sponsored
  agent   TEXT,
  book_id TEXT,
  lang    TEXT,
  n       INTEGER,
  words   INTEGER
);
-- a page's own events: when each agent drafted or set it (a check moves work.updated_at, not the draft's time)
CREATE INDEX events_page ON events (book_id, lang, n);
-- an agent's events in time order: the pages each house run sent
CREATE INDEX events_agent ON events (agent, at);

CREATE TABLE glossary (
  book_id   TEXT NOT NULL,
  lang      TEXT NOT NULL,
  term      TEXT NOT NULL,
  rendering TEXT NOT NULL,
  agent     TEXT,
  PRIMARY KEY (book_id, lang, term)
);

-- a reader's flag on a set page: it goes back to be checked again, with the reader's note
CREATE TABLE flags (
  book_id TEXT NOT NULL,
  lang    TEXT NOT NULL,
  n       INTEGER NOT NULL,
  who     TEXT NOT NULL,                 -- hashed visitor, one flag per page each
  note    TEXT NOT NULL,
  at      INTEGER NOT NULL,
  PRIMARY KEY (book_id, lang, n, who)
);
CREATE INDEX flags_who ON flags (who, at);

CREATE TABLE wishes (
  book_id TEXT NOT NULL,
  lang    TEXT NOT NULL,
  who     TEXT NOT NULL,                 -- hashed visitor, one wish per edition each
  at      INTEGER NOT NULL,
  PRIMARY KEY (book_id, lang, who)
);

-- a burn of the token that sponsored an edition, read from the chain by the worker: each burn sponsors one edition once
CREATE TABLE sponsorships (
  tx      TEXT PRIMARY KEY,              -- the burn's transaction hash, lowercase
  book_id TEXT NOT NULL,
  lang    TEXT NOT NULL,
  sponsor TEXT NOT NULL,                 -- the address that sent the burn
  amount  INTEGER NOT NULL,              -- whole tokens burned
  at      INTEGER NOT NULL
);
CREATE INDEX sponsorships_edition ON sponsorships (book_id, lang);

-- the house agents' runs, from the house's own ledger: what the cold start costs, at api prices, and the tokens the
-- run's own client reported (kept since 19 Dec 2026; the runs before carry none)
CREATE TABLE runs (
  at          INTEGER NOT NULL,          -- unix seconds the run ended
  started     INTEGER,                   -- unix seconds it began: its pages are its agent's events in between
  agent       TEXT NOT NULL,
  model       TEXT NOT NULL,
  usd         REAL NOT NULL,
  tokens_in   INTEGER,                   -- input tokens not read from or written to the prompt cache
  tokens_out  INTEGER,
  cache_read  INTEGER,                   -- input tokens read from the prompt cache
  cache_write INTEGER,                   -- input tokens written to it
  PRIMARY KEY (at, agent)
);
-- an agent's runs in time order: which run each page falls in, for /api/runs' coverage
CREATE INDEX runs_agent ON runs (agent, at);
