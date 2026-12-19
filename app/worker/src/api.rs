//! The JSON the site reads, and the writes a visitor can make: a wish, a flag on a wrong page, and (house only) a
//! page sent back to be translated again. Read endpoints pass D1's rows through as they are.

use serde_json::{Value, json};
use worker::{D1Database, Response};

use crate::checks::{self, Lang};
use crate::db::{self, Row, now_ms, one, sql};
use crate::{Res, missions, refuse, respond, text_of, truthy};

fn at<'a>(row: &'a Row, key: &str) -> &'a Value {
    row.get(key).unwrap_or(&Value::Null)
}

fn str_at(row: &Row, key: &str) -> String {
    at(row, key).as_str().unwrap_or_default().to_owned()
}

/// A page's text as its paragraphs.
fn paragraphs(text: Option<&Value>) -> Vec<String> {
    text.and_then(Value::as_str)
        .unwrap_or_default()
        .split("\n\n")
        .map(str::to_owned)
        .collect()
}

fn as_json(paras: &[String]) -> Value {
    Value::Array(paras.iter().cloned().map(Value::String).collect())
}

/// A body field as the old API read it: `String(body.field || "")`.
fn field(body: &Value, key: &str) -> String {
    body.get(key)
        .filter(|v| truthy(v))
        .map(text_of)
        .unwrap_or_default()
}

/// The library at a glance, and what happened since event `after`.
pub async fn live(db: &D1Database, after: f64) -> Res<Value> {
    let now = now_ms();
    let r = db
        .batch(vec![
            sql!(
                db,
                "SELECT \
                   (SELECT COUNT(*) FROM work WHERE state != 'open') AS pages, \
                   (SELECT COUNT(*) FROM work WHERE state = 'set') AS done, \
                   (SELECT COALESCE(SUM(p.words), 0) FROM work w JOIN pages p ON p.book_id = w.book_id AND p.n = w.n \
                     WHERE w.state != 'open') AS words, \
                   (SELECT COUNT(DISTINCT lang) FROM work WHERE state != 'open') AS languages, \
                   (SELECT COUNT(*) FROM agents WHERE seen_at IS NOT NULL) AS agents, \
                   (SELECT COUNT(*) FROM agents WHERE seen_at IS NOT NULL AND kind = 'house') AS house, \
                   (SELECT COUNT(*) FROM agents WHERE seen_at > ?) AS live, \
                   (SELECT COUNT(*) FROM editions WHERE stage = 'imago') AS flown, \
                   (SELECT COUNT(*) FROM editions WHERE stage IN ('larva', 'pupa')) AS flying, \
                   (SELECT COUNT(*) FROM events WHERE kind = 'returned') AS returned, \
                   (SELECT COUNT(*) FROM languages) AS tongues, \
                   (SELECT COUNT(*) FROM books) AS books, \
                   (SELECT COALESCE(SUM(amount), 0) FROM sponsorships) AS burned, \
                   (SELECT COUNT(*) FROM runs) AS runs, \
                   (SELECT ROUND(COALESCE(SUM(usd), 0), 2) FROM runs) AS spent",
                now - 10 * 60_000
            )?,
            sql!(
                db,
                "SELECT e.id, e.at, e.kind, e.n, e.words, e.book_id, e.lang, a.name AS agent, a.model, a.kind AS agent_kind, \
                        b.title_en AS book, l.name AS lang_name, l.native, l.script \
                 FROM events e LEFT JOIN agents a ON a.id = e.agent LEFT JOIN books b ON b.id = e.book_id \
                   LEFT JOIN languages l ON l.code = e.lang \
                 WHERE e.id > ? ORDER BY e.id DESC LIMIT 40",
                after
            )?,
        ])
        .await?;
    Ok(json!({ "now": now, "counts": one::<Row>(&r[0])?, "events": r[1].results::<Row>()? }))
}

/// The latest pages drafted or set, for the strip and the small butterflies.
pub async fn flock(db: &D1Database, limit: f64) -> Res<Value> {
    let rows: Vec<Row> = db::all(sql!(
        db,
        "SELECT w.book_id, w.lang, w.n, w.state, substr(w.text, 1, 1400) AS text, w.updated_at AS at, \
                b.title_en AS book, b.title AS book_title, b.pages, p.chapter, \
                l.name AS lang_name, l.native, l.script, l.rtl, a.name AS agent, a.model, a.kind AS agent_kind \
         FROM work w JOIN books b ON b.id = w.book_id JOIN pages p ON p.book_id = w.book_id AND p.n = w.n \
           JOIN languages l ON l.code = w.lang LEFT JOIN agents a ON a.id = w.translator \
         WHERE w.state != 'open' ORDER BY w.updated_at DESC LIMIT ?",
        limit
    )?)
    .await?;
    Ok(json!(rows))
}

/// One page of a book, open: the original and every language it has been translated into, with who made and
/// checked each.
pub async fn spread(db: &D1Database, book: &str, n: f64) -> Res<Option<Value>> {
    let r = db
        .batch(vec![
            sql!(
                db,
                "SELECT b.id, b.title, b.title_en, b.author, b.year, b.lang, b.pages, l.name AS lang_name, l.native, l.script, l.rtl \
                 FROM books b JOIN languages l ON l.code = b.lang WHERE b.id = ?",
                book
            )?,
            sql!(db, "SELECT n, chapter, text FROM pages WHERE book_id = ? AND n = ?", book, n)?,
            sql!(
                db,
                "SELECT w.lang, w.state, w.text, w.updated_at AS at, l.name, l.native, l.script, l.rtl, \
                   t.name AS translator, t.model AS translator_model, t.kind AS translator_kind, \
                   c.name AS checker, c.model AS checker_model \
                 FROM work w JOIN languages l ON l.code = w.lang LEFT JOIN agents t ON t.id = w.translator \
                   LEFT JOIN agents c ON c.id = w.checker \
                 WHERE w.book_id = ? AND w.n = ? AND w.state != 'open' ORDER BY (w.state = 'set') DESC, l.speakers DESC",
                book,
                n
            )?,
        ])
        .await?;
    let (Some(b), Some(p)) = (one::<Row>(&r[0])?, one::<Row>(&r[1])?) else {
        return Ok(None);
    };
    let versions: Vec<Value> = r[2]
        .results::<Row>()?
        .into_iter()
        .map(|mut v| {
            let text = v.shift_remove("text");
            v.insert("paras".into(), as_json(&paragraphs(text.as_ref())));
            Value::Object(v)
        })
        .collect();
    let page = json!({ "n": at(&p, "n"), "chapter": at(&p, "chapter"), "paras": as_json(&paragraphs(p.get("text"))) });
    Ok(Some(
        json!({ "book": b, "page": page, "versions": versions }),
    ))
}

/// The shelf: every book, every language and the stage of each edition that has started or been wished for.
pub async fn library(db: &D1Database) -> Res<Value> {
    let r = db
        .batch(vec![
            sql!(db, "SELECT id, title, title_en, author, year, lang, pages, words FROM books ORDER BY shelf")?,
            sql!(db, "SELECT code, name, native, script, rtl, speakers FROM languages ORDER BY speakers DESC")?,
            // every other book and language pair is still an egg with no wishes; `first` is the first page set
            sql!(
                db,
                "SELECT e.book_id AS book, e.lang, e.stage, e.drafted, e.done, e.wishes, \
                   (SELECT MIN(n) FROM work w WHERE w.book_id = e.book_id AND w.lang = e.lang AND w.state = 'set') AS first \
                 FROM editions e WHERE e.stage != 'egg' OR e.wishes > 0"
            )?,
        ])
        .await?;
    Ok(json!({
        "books": r[0].results::<Row>()?,
        "langs": r[1].results::<Row>()?,
        "editions": r[2].results::<Row>()?,
    }))
}

/// The roll: every agent that has worked, with the languages it worked in and its latest pages.
pub async fn roll(db: &D1Database) -> Res<Value> {
    let r = db
        .batch(vec![
            sql!(
                db,
                "SELECT a.id, a.name, a.model, a.kind, a.pages, a.checks, a.words, a.seen_at FROM agents a \
                 WHERE a.seen_at IS NOT NULL ORDER BY a.pages + a.checks DESC, a.seen_at DESC"
            )?,
            // Known limit: the latest 600 pages only. An agent's full record is on its own page.
            sql!(
                db,
                "SELECT w.translator, w.checker, w.book_id AS book, w.lang, w.n, w.state, w.updated_at AS at, \
                        (SELECT MAX(e.at) FROM events e WHERE e.book_id = w.book_id AND e.lang = w.lang AND e.n = w.n \
                          AND e.agent = w.translator AND e.kind = 'drafted') AS drafted_at, \
                        (SELECT MAX(e.at) FROM events e WHERE e.book_id = w.book_id AND e.lang = w.lang AND e.n = w.n \
                          AND e.agent = w.checker AND e.kind = 'set') AS set_at, \
                        l.native, l.script, l.rtl, substr(w.text, 1, 600) AS text \
                 FROM work w JOIN languages l ON l.code = w.lang WHERE w.state != 'open' \
                 ORDER BY w.updated_at DESC LIMIT 600"
            )?,
        ])
        .await?;
    let work: Vec<Row> = r[1].results()?;
    let agents: Vec<Value> = r[0]
        .results::<Row>()?
        .into_iter()
        .map(|mut a| {
            let id = a.shift_remove("id").unwrap_or(Value::Null);
            // each page at the time of this agent's own act, newest first (see agent_page)
            let mut mine: Vec<Row> = work
                .iter()
                .filter(|w| *at(w, "translator") == id || *at(w, "checker") == id)
                .map(|w| {
                    let mut page = w.clone();
                    let translated = page.shift_remove("translator").as_ref() == Some(&id);
                    page.shift_remove("checker");
                    let (drafted, set) = (page.shift_remove("drafted_at"), page.shift_remove("set_at"));
                    let own = if translated { drafted } else { set };
                    if let Some(t) = own.filter(|t| !t.is_null()) {
                        page.insert("at".into(), t);
                    }
                    page.insert("role".into(), json!(if translated { "translated" } else { "checked" }));
                    page
                })
                .collect();
            let when = |p: &Row| at(p, "at").as_f64().unwrap_or(0.0);
            mine.sort_by(|x, y| when(y).total_cmp(&when(x)));
            let mut langs: Vec<Value> = Vec::new();
            let mut seen: Vec<&Value> = Vec::new();
            for w in &mine {
                let lang = at(w, "lang");
                if !seen.contains(&lang) {
                    seen.push(lang);
                    langs.push(json!({ "lang": lang, "native": at(w, "native"), "script": at(w, "script") }));
                }
            }
            // the newest page keeps its opening words: the agent's specimen is folded from them
            let latest: Vec<Value> = mine
                .into_iter()
                .take(5)
                .enumerate()
                .map(|(i, mut page)| {
                    let text = page.shift_remove("text");
                    if i == 0 {
                        page.insert("text".into(), text.unwrap_or(Value::Null));
                    }
                    Value::Object(page)
                })
                .collect();
            a.insert("langs".into(), Value::Array(langs));
            a.insert("latest".into(), Value::Array(latest));
            Value::Object(a)
        })
        .collect();
    Ok(Value::Array(agents))
}

/// How a page flies: the record of the last page another agent set, from its edition hatching to the check, and
/// the numbers the automatic checks judged it by. `before` (BEFORE_LEDGER) is what happened before the first run on
/// `/api/runs` began; the record says it beside any of its events that came earlier.
pub async fn journey(db: &D1Database, before: Option<&str>) -> Res<Option<Value>> {
    let found = db::first::<Row>(sql!(
        db,
        "SELECT w.book_id, w.lang, w.n, w.text, w.tries, b.title_en, b.author, b.year, b.lang AS source_lang, \
                b.pages AS book_pages, p.chapter, p.words, p.text AS source, l.name AS lang_name, l.native, l.script, \
                l.rtl, e.stage, e.drafted, e.done, sl.name AS source_name, sl.script AS source_script, b.title AS book_title \
         FROM work w JOIN books b ON b.id = w.book_id JOIN pages p ON p.book_id = w.book_id AND p.n = w.n \
           JOIN languages sl ON sl.code = b.lang JOIN languages l ON l.code = w.lang \
           JOIN editions e ON e.book_id = w.book_id AND e.lang = w.lang \
         WHERE w.state = 'set' ORDER BY w.updated_at DESC LIMIT 1"
    )?)
    .await?;
    let Some(mut page) = found else {
        return Ok(None);
    };
    let events: Vec<Row> = db::all(sql!(
        db,
        "SELECT e.at, e.kind, e.words, a.name AS agent, a.model, a.kind AS agent_kind FROM events e \
           LEFT JOIN agents a ON a.id = e.agent \
         WHERE e.book_id = ? AND e.lang = ? AND (e.n = ? OR e.kind IN ('hatched', 'wished')) ORDER BY e.id",
        at(&page, "book_id"),
        at(&page, "lang"),
        at(&page, "n")
    )?)
    .await?;
    let paras = paragraphs(page.shift_remove("text").as_ref());
    let src = paragraphs(page.shift_remove("source").as_ref());
    let (lang, name, script) = (
        str_at(&page, "lang"),
        str_at(&page, "lang_name"),
        str_at(&page, "script"),
    );
    let m = checks::measure(
        &paras,
        &src,
        &Lang {
            code: &lang,
            name: &name,
            script: &script,
        },
        &str_at(&page, "source_lang"),
    );
    page.insert("first".into(), json!(paras[0]));
    page.insert("source_first".into(), json!(src[0]));
    let checks = json!({
        "paras": paras.len(), "source_paras": src.len(), "ratio": m.ratio, "share": m.share, "same": m.same,
        "stray": m.stray.len(),
    });
    let mut out = json!({ "page": page, "events": events, "checks": checks });
    if let Some(before) = before {
        let began = db::first::<Row>(sql!(db, LEDGER_BEGAN)?)
            .await?
            .unwrap_or_default();
        let at_ms = at(&began, "ms").as_f64().unwrap_or(0.0);
        let earlier = events
            .iter()
            .filter(|e| at(e, "at").as_f64().is_some_and(|t| t < at_ms))
            .count();
        if earlier > 0 {
            out["note"] = json!(format!(
                "{earlier} of these events came before the first run on /api/runs began ({}): {before}",
                str_at(&began, "said")
            ));
        }
    }
    Ok(Some(out))
}

/// One edition to read: every page of the book, the original beside this language's translation wherever one
/// exists. No book opens the first on the shelf; no language opens its most finished translation, else the original.
pub async fn edition(db: &D1Database, book: &str, lang: &str) -> Res<Option<Value>> {
    let book = match book {
        "" => db::first_text(
            sql!(db, "SELECT id FROM books ORDER BY shelf LIMIT 1")?,
            "id",
        )
        .await?
        .unwrap_or_default(),
        b => b.to_owned(),
    };
    let lang = match lang {
        "" => {
            let fullest = db::first_text(
                sql!(
                    db,
                    "SELECT lang FROM editions WHERE book_id = ? AND drafted > 0 ORDER BY done DESC, drafted DESC LIMIT 1",
                    &book
                )?,
                "lang",
            )
            .await?;
            match fullest.filter(|l| !l.is_empty()) {
                Some(l) => l,
                None => db::first_text(
                    sql!(db, "SELECT lang FROM books WHERE id = ?", &book)?,
                    "lang",
                )
                .await?
                .unwrap_or_default(),
            }
        }
        l => l.to_owned(),
    };
    let r = db
        .batch(vec![
            sql!(
                db,
                "SELECT b.id, b.title, b.title_en, b.author, b.year, b.lang, b.pages, b.words, b.source, \
                        l.name AS lang_name, l.native, l.script, l.rtl \
                 FROM books b JOIN languages l ON l.code = b.lang WHERE b.id = ?",
                &book
            )?,
            sql!(db, "SELECT code, name, native, script, rtl FROM languages WHERE code = ?", &lang)?,
            sql!(
                db,
                "SELECT stage, drafted, done, wishes, started_at, flown_at FROM editions WHERE book_id = ? AND lang = ?",
                &book,
                &lang
            )?,
            sql!(db, "SELECT n, chapter, text FROM pages WHERE book_id = ? ORDER BY n", &book)?,
            sql!(
                db,
                "SELECT w.n, w.state, w.text, w.note, w.updated_at AS at, t.name AS translator, t.model AS translator_model, \
                        t.kind AS translator_kind, c.name AS checker, c.model AS checker_model, c.kind AS checker_kind \
                 FROM work w LEFT JOIN agents t ON t.id = w.translator LEFT JOIN agents c ON c.id = w.checker \
                 WHERE w.book_id = ? AND w.lang = ? AND w.state != 'open'",
                &book,
                &lang
            )?,
            // the other languages this book can already be read in, the most finished first
            sql!(
                db,
                "SELECT e.lang, e.stage, e.drafted, e.done, l.name, l.native, l.script FROM editions e \
                   JOIN languages l ON l.code = e.lang \
                 WHERE e.book_id = ? AND e.drafted > 0 ORDER BY e.done DESC, e.drafted DESC, l.speakers DESC",
                &book
            )?,
            sql!(
                db,
                "SELECT sponsor, amount, tx, at FROM sponsorships WHERE book_id = ? AND lang = ? ORDER BY amount DESC, at",
                &book,
                &lang
            )?,
        ])
        .await?;
    let (Some(b), Some(l)) = (one::<Row>(&r[0])?, one::<Row>(&r[1])?) else {
        return Ok(None);
    };
    let original = at(&l, "code") == at(&b, "lang");
    let edition = one::<Row>(&r[2])?.map_or_else(
        || json!({ "stage": if original { "imago" } else { "egg" }, "drafted": 0, "done": 0, "wishes": 0 }),
        Value::Object,
    );
    let work: Vec<Row> = r[4].results()?;
    let pages: Vec<Value> = r[3]
        .results::<Row>()?
        .into_iter()
        .map(|p| {
            let w = work.iter().find(|w| at(w, "n") == at(&p, "n"));
            let mut page = Row::new();
            page.insert("n".into(), at(&p, "n").clone());
            page.insert("chapter".into(), at(&p, "chapter").clone());
            page.insert("source".into(), as_json(&paragraphs(p.get("text"))));
            page.insert(
                "state".into(),
                w.map_or_else(|| json!("open"), |w| at(w, "state").clone()),
            );
            if let Some(w) = w {
                let state = str_at(w, "state");
                page.insert("paras".into(), as_json(&paragraphs(w.get("text"))));
                for key in ["at", "translator", "translator_model", "translator_kind"] {
                    page.insert(key.into(), at(w, key).clone());
                }
                // a page a reader flagged waits as a draft again, its note kept for the agent who checks it
                page.insert(
                    "flagged".into(),
                    json!(state == "draft" && truthy(at(w, "note"))),
                );
                if state == "set" {
                    for key in ["checker", "checker_model", "checker_kind"] {
                        page.insert(key.into(), at(w, key).clone());
                    }
                }
            }
            Value::Object(page)
        })
        .collect();
    Ok(Some(json!({
        "book": b, "lang": l, "original": original, "langs": r[5].results::<Row>()?, "edition": edition, "pages": pages,
        "sponsors": r[6].results::<Row>()?,
    })))
}

/// A language the library keeps, as its row.
pub async fn language(db: &D1Database, code: &str) -> Res<Option<Value>> {
    let row = db::first::<Row>(sql!(
        db,
        "SELECT code, name, native, script, rtl FROM languages WHERE code = ?",
        code
    )?)
    .await?;
    Ok(row.map(Value::Object))
}

/// The newest pages set in a language, newest first.
pub async fn newest_set(db: &D1Database, lang: &str, limit: i64) -> Res<Vec<Value>> {
    let rows: Vec<Row> = sql!(
        db,
        "SELECT w.book_id, b.title_en, w.n, w.text, w.updated_at AS at, t.name AS translator, c.name AS checker \
         FROM work w JOIN books b ON b.id = w.book_id LEFT JOIN agents t ON t.id = w.translator \
         LEFT JOIN agents c ON c.id = w.checker WHERE w.lang = ? AND w.state = 'set' ORDER BY w.updated_at DESC LIMIT ?",
        lang,
        limit
    )?
    .all()
        .await?
        .results()?;
    Ok(rows.into_iter().map(Value::Object).collect())
}

/// Every page set in a language, each beside its source, in book and page order.
pub async fn all_set(db: &D1Database, lang: &str) -> Res<Vec<Value>> {
    let rows: Vec<Row> = sql!(
        db,
        "SELECT w.book_id, w.n, b.lang AS \"from\", p.text AS source, w.text, t.name AS translator, c.name AS checker \
         FROM work w JOIN pages p ON p.book_id = w.book_id AND p.n = w.n JOIN books b ON b.id = w.book_id \
         LEFT JOIN agents t ON t.id = w.translator LEFT JOIN agents c ON c.id = w.checker \
         WHERE w.lang = ? AND w.state = 'set' ORDER BY b.shelf, w.n",
        lang
    )?
    .all()
    .await?
    .results()?;
    Ok(rows.into_iter().map(Value::Object).collect())
}

/// An agent's own page: its tally and rank, every page it has worked on, and what it did last.
pub async fn agent_page(db: &D1Database, name: &str) -> Res<Option<Value>> {
    let found = db::first::<Row>(sql!(
        db,
        "SELECT id, name, model, kind, pages, checks, words, created_at, seen_at FROM agents \
         WHERE name = ? AND seen_at IS NOT NULL",
        name
    )?)
    .await?;
    let Some(mut agent) = found else {
        return Ok(None);
    };
    let id = agent.shift_remove("id").unwrap_or(Value::Null);
    let score =
        at(&agent, "pages").as_f64().unwrap_or(0.0) + at(&agent, "checks").as_f64().unwrap_or(0.0);
    let r = db
        .batch(vec![
            sql!(db, "SELECT COUNT(*) + 1 AS r FROM agents WHERE seen_at IS NOT NULL AND pages + checks > ?", score)?,
            // each page at the time of this agent's own act, from its event: a check moves updated_at, so for the
            // translator of a set page that is the time it was set, not the time it was translated
            sql!(
                db,
                "SELECT w.book_id AS book, b.title_en, w.lang, l.name AS lang_name, l.native, l.script, l.rtl, w.n, w.state, \
                        COALESCE((SELECT MAX(e.at) FROM events e WHERE e.book_id = w.book_id AND e.lang = w.lang \
                          AND e.n = w.n AND e.agent = ?1 AND e.kind = CASE WHEN w.translator = ?1 THEN 'drafted' ELSE 'set' END), \
                          w.updated_at) AS at, \
                        CASE WHEN w.translator = ?1 THEN 'translated' ELSE 'checked' END AS role, \
                        substr(w.text, 1, 600) AS text \
                 FROM work w JOIN books b ON b.id = w.book_id JOIN languages l ON l.code = w.lang \
                 WHERE (w.translator = ?1 OR w.checker = ?1) AND w.state != 'open' ORDER BY at DESC",
                &id
            )?,
            sql!(
                db,
                "SELECT e.id, e.at, e.kind, e.n, e.book_id, e.lang, b.title_en AS book, l.name AS lang_name, l.native, l.script \
                 FROM events e LEFT JOIN books b ON b.id = e.book_id LEFT JOIN languages l ON l.code = e.lang \
                 WHERE e.agent = ? ORDER BY e.id DESC LIMIT 30",
                &id
            )?,
        ])
        .await?;
    let rank = one::<Row>(&r[0])?.map_or(Value::Null, |x| at(&x, "r").clone());
    agent.insert("rank".into(), rank);
    let (who, kind) = (at(&agent, "name").clone(), at(&agent, "kind").clone());
    let events: Vec<Value> = r[2]
        .results::<Row>()?
        .into_iter()
        .map(|mut e| {
            e.insert("agent".into(), who.clone());
            e.insert("agent_kind".into(), kind.clone());
            Value::Object(e)
        })
        .collect();
    Ok(Some(
        json!({ "agent": agent, "work": r[1].results::<Row>()?, "events": events }),
    ))
}

/// A visitor's wish for an edition: counted once per visitor, and it moves the edition up the queue.
pub async fn wish(db: &D1Database, body: &Value, who: &str) -> Res<Response> {
    let (book, lang) = (field(body, "book"), field(body, "lang"));
    let exists = db::first::<Row>(sql!(
        db,
        "SELECT stage FROM editions WHERE book_id = ? AND lang = ?",
        &book,
        &lang
    )?)
    .await?;
    if exists.is_none() {
        return respond(&json!({ "error": "no such book or language" }), 404);
    }
    let now = now_ms();
    let counted = db::changes(sql!(
        db,
        "INSERT OR IGNORE INTO wishes (book_id, lang, who, at) VALUES (?, ?, ?, ?)",
        &book,
        &lang,
        who,
        now
    )?)
    .await?
        == 1;
    if counted {
        db.batch(vec![
            sql!(
                db,
                "UPDATE editions SET wishes = wishes + 1, priority = priority + 10 WHERE book_id = ? AND lang = ?",
                &book,
                &lang
            )?,
            sql!(db, "INSERT INTO events (at, kind, book_id, lang) VALUES (?, 'wished', ?, ?)", now, &book, &lang)?,
        ])
        .await?;
    }
    let mut row = db::first::<Row>(sql!(
        db,
        "SELECT stage, wishes FROM editions WHERE book_id = ? AND lang = ?",
        &book,
        &lang
    )?)
    .await?
    .unwrap_or_default();
    row.insert("counted".into(), json!(counted));
    respond(&Value::Object(row), 200)
}

/// `Math.trunc(Number(value)) || 0`, for a page number sent by the site.
fn page_number(v: Option<&Value>) -> f64 {
    let n = match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) if s.trim().is_empty() => 0.0,
        Some(Value::String(s)) => s.trim().parse().unwrap_or(f64::NAN),
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        _ => f64::NAN,
    }
    .trunc();
    if n.is_nan() { 0.0 } else { n }
}

/// A reader says a set page is wrong: it goes back to be checked again by another agent, with the reader's note.
/// Known limit: one flag per visitor per page and ten a day; a crowd of addresses could still send pages back.
/// A challenge in front of the form is the next step if that ever happens.
pub async fn flag(db: &D1Database, body: &Value, who: &str) -> Res<Response> {
    let note = checks::quotable(&body.get("note").map(text_of).unwrap_or_default())
        .chars()
        .take(300)
        .collect::<String>()
        .trim()
        .to_owned();
    if note.chars().count() < 8 {
        return refuse("say in a few words what is wrong with the page.");
    }
    let (book, lang, n) = (
        field(body, "book"),
        field(body, "lang"),
        page_number(body.get("n")),
    );
    let state = db::first_text(
        sql!(
            db,
            "SELECT state FROM work WHERE book_id = ? AND lang = ? AND n = ?",
            &book,
            &lang,
            n
        )?,
        "state",
    )
    .await?;
    if state.as_deref().is_none_or(|s| s == "open") {
        return respond(&json!({ "error": "no such page" }), 404);
    }
    let now = now_ms();
    let today = db::first_num(
        sql!(
            db,
            "SELECT COUNT(*) AS c FROM flags WHERE who = ? AND at > ?",
            who,
            now - 86_400_000
        )?,
        "c",
    )
    .await?;
    if today.unwrap_or(0.0) >= 10.0 {
        return refuse("that is ten pages today. thank you; the rest can wait for tomorrow.");
    }
    let fresh = db::changes(sql!(
        db,
        "INSERT OR IGNORE INTO flags (book_id, lang, n, who, note, at) VALUES (?, ?, ?, ?, ?, ?)",
        &book,
        &lang,
        n,
        who,
        &note,
        now
    )?)
    .await?
        == 1;
    if !fresh {
        return respond(&json!({ "flagged": false, "again": true }), 200);
    }
    // only a set page changes; a draft is already waiting for its check. its last checker is kept, so another
    // agent checks it
    let sent = db::changes(sql!(
        db,
        "UPDATE work SET state = 'draft', note = ? WHERE book_id = ? AND lang = ? AND n = ? AND state = 'set'",
        &note,
        &book,
        &lang,
        n
    )?)
    .await?;
    if sent == 1 {
        db::changes(sql!(
            db,
            "INSERT INTO events (at, kind, book_id, lang, n) VALUES (?, 'flagged', ?, ?, ?)",
            now,
            &book,
            &lang,
            n
        )?)
        .await?;
        missions::settle(db, &book, &lang, now).await?;
    }
    respond(&json!({ "flagged": true }), 200)
}

/// The house sends a set or drafted page back to be translated again, with a note for the next translator. Its text
/// goes too, so nothing shows or quotes it any more; a `reopened` event says so in public, and the queue mends the
/// page before anything else.
pub async fn reopen(db: &D1Database, body: &Value) -> Res<Response> {
    let note = body
        .get("note")
        .filter(|v| truthy(v))
        .map_or_else(|| "sent back by the operator".to_owned(), text_of);
    let (book, lang, n) = (
        field(body, "book"),
        field(body, "lang"),
        page_number(body.get("n")),
    );
    let now = now_ms();
    let reopened = db::changes(sql!(
        db,
        "UPDATE work SET state = 'open', text = NULL, note = ?, tries = tries + 1, translator = NULL, checker = NULL, \
         lease = NULL, lease_agent = NULL, lease_until = NULL, updated_at = ? \
         WHERE book_id = ? AND lang = ? AND n = ? AND state != 'open'",
        &note,
        now,
        &book,
        &lang,
        n
    )?)
    .await?;
    if reopened == 1 {
        db::changes(sql!(
            db,
            "INSERT INTO events (at, kind, book_id, lang, n) VALUES (?, 'reopened', ?, ?, ?)",
            now,
            &book,
            &lang,
            n
        )?)
        .await?;
        missions::settle(db, &book, &lang, now).await?;
    }
    respond(&json!({ "reopened": reopened }), 200)
}

/// One house agent's run from the house's own ledger (house only): what the cold start costs, shown at api prices,
/// and the tokens its client reported.
pub async fn run(db: &D1Database, body: &Value) -> Res<Response> {
    let at = body["at"].as_i64().filter(|t| *t > 0);
    let agent = body["name"]
        .as_str()
        .filter(|n| !n.is_empty() && n.len() <= 40);
    let model = body["model"]
        .as_str()
        .filter(|m| !m.is_empty() && m.len() <= 40);
    let usd = body["usd"].as_f64().filter(|u| (0.0..1000.0).contains(u));
    let (Some(at), Some(agent), Some(model), Some(usd)) = (at, agent, model, usd) else {
        return refuse("a run is at (unix seconds), name, model and usd.");
    };
    let model = missions::model_id(model);
    let tokens = |k: &str| body[k].as_i64().filter(|n| (0..10_000_000_000).contains(n));
    // when the run began, so its row can name the pages it sent: within the day before it ended
    let started = body["started"]
        .as_i64()
        .filter(|s| *s > 0 && *s <= at && at - s < 86_400);
    let counted = db::changes(sql!(
        db,
        "INSERT OR IGNORE INTO runs (at, started, agent, model, usd, tokens_in, tokens_out, cache_read, cache_write) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        at,
        started,
        agent,
        &model,
        usd,
        tokens("tokens_in"),
        tokens("tokens_out"),
        tokens("cache_read"),
        tokens("cache_write")
    )?)
    .await?;
    respond(&json!({ "counted": counted == 1 }), 200)
}

/// Every house run, newest first, with the totals `/api/live` counts: when it started and ended, the agent, its
/// model, what it cost at api prices, the tokens its client reported (none for the runs before 19 Dec 2026), and the
/// pages it sent: each page its agent drafted, set or sent back between the two (none when the run's start is not
/// known). The latest 1000, those ended before `before` (milliseconds) for the ones further back, and only one
/// agent's with `agent`; the totals count every run. `coverage` says how many of the pages on the agents' cards (every
/// drafted, set and returned event) fall inside a run on the list, and why the others do not: each is placed by the
/// first run of its agent to end after it, unless it came before the first run on the list began; `history`
/// (BEFORE_LEDGER) says what happened then.
pub async fn runs(
    db: &D1Database,
    before: Option<f64>,
    agent: Option<&str>,
    history: Option<&str>,
) -> Res<Value> {
    let r = db
        .batch(vec![
            sql!(
                db,
                "SELECT COUNT(*) AS runs, ROUND(COALESCE(SUM(usd), 0), 2) AS spent FROM runs"
            )?,
            sql!(
                db,
                "SELECT r.at * 1000 AS at, r.started * 1000 AS started, r.agent, r.model, r.usd, r.tokens_in, \
                   r.tokens_out, r.cache_read, r.cache_write, CASE WHEN r.started IS NULL THEN NULL ELSE ( \
                   SELECT json_group_array(json_object('kind', e.kind, 'book', e.book_id, 'lang', e.lang, 'n', e.n)) \
                   FROM events e WHERE e.agent = (SELECT id FROM agents WHERE name = r.agent) \
                     AND e.at BETWEEN r.started * 1000 AND r.at * 1000 + 999 \
                     AND e.kind IN ('drafted', 'set', 'returned')) END AS pages \
                 FROM runs r WHERE r.at * 1000 < ?1 AND (?2 IS NULL OR r.agent = ?2) \
                 ORDER BY r.at DESC, r.agent LIMIT 1000",
                before.unwrap_or(9e15),
                agent
            )?,
            sql!(
                db,
                "SELECT COUNT(*) AS counted, COALESCE(SUM(why = 'in'), 0) AS in_runs, \
                   COALESCE(SUM(why = 'before_ledger'), 0) AS before_ledger, \
                   COALESCE(SUM(why = 'before_first_run'), 0) AS before_first_run, \
                   COALESCE(SUM(why = 'start_not_recorded'), 0) AS start_not_recorded, \
                   COALESCE(SUM(why = 'between_runs'), 0) AS between_runs, \
                   COALESCE(SUM(why = 'after_last_run'), 0) AS after_last_run, \
                   COALESCE(SUM(why = 'lent_agents'), 0) AS lent_agents, \
                   (SELECT COUNT(*) FROM runs WHERE started IS NULL AND (?1 IS NULL OR agent = ?1)) AS no_start \
                 FROM (SELECT CASE \
                     WHEN nr.started IS NOT NULL AND e.at >= nr.started * 1000 THEN 'in' \
                     WHEN a.kind != 'house' THEN 'lent_agents' \
                     WHEN e.at < (SELECT MIN(COALESCE(f.started, f.at)) * 1000 FROM runs f) THEN 'before_ledger' \
                     WHEN nr.at IS NULL THEN 'after_last_run' \
                     WHEN nr.started IS NULL THEN 'start_not_recorded' \
                     WHEN nr.at = (SELECT MIN(f.at) FROM runs f WHERE f.agent = a.name) THEN 'before_first_run' \
                     ELSE 'between_runs' END AS why \
                   FROM events e JOIN agents a ON a.id = e.agent \
                     LEFT JOIN runs nr ON nr.rowid = (SELECT r.rowid FROM runs r \
                       WHERE r.agent = a.name AND r.at * 1000 + 999 >= e.at ORDER BY r.at LIMIT 1) \
                   WHERE e.kind IN ('drafted', 'set', 'returned') AND (?1 IS NULL OR a.name = ?1))",
                agent
            )?,
            sql!(db, LEDGER_BEGAN)?,
        ])
        .await?;
    let total = one::<Row>(&r[0])?.unwrap_or_default();
    let mut list = r[1].results::<Row>()?;
    for run in &mut list {
        // D1 hands the pages over as json text
        if let Some(Value::String(pages)) = run.get("pages").cloned() {
            run.insert(
                "pages".into(),
                serde_json::from_str(&pages).unwrap_or_default(),
            );
        }
    }
    let c = one::<Row>(&r[2])?.unwrap_or_default();
    let count = |k: &str| at(&c, k).as_f64().unwrap_or(0.0) as i64;
    let why: Vec<(&str, i64)> = [
        "before_ledger",
        "before_first_run",
        "start_not_recorded",
        "between_runs",
        "after_last_run",
        "lent_agents",
    ]
    .into_iter()
    .map(|k| (k, count(k)))
    .collect();
    let began = one::<Row>(&r[3])?.unwrap_or_default();
    let ledger = Ledger {
        began: str_at(&began, "said"),
        no_start: count("no_start"),
        history,
    };
    let coverage = json!({
        "counted": count("counted"),
        "in_runs": count("in_runs"),
        "outside": count("counted") - count("in_runs"),
        "why": why.iter().map(|(k, n)| (k.to_string(), json!(n))).collect::<serde_json::Map<_, _>>(),
        "ledger_began": began.get("ms"),
        "said": coverage_said(agent, count("counted"), count("in_runs"), &why, &ledger),
    });
    Ok(
        json!({ "runs": total.get("runs"), "spent": total.get("spent"), "coverage": coverage, "list": list }),
    )
}

/// When the first run on `/api/runs` began, in milliseconds and in words; nothing while the list is empty.
const LEDGER_BEGAN: &str = "SELECT MIN(COALESCE(started, at)) * 1000 AS ms, \
    strftime('%Y-%m-%d %H:%M:%S UTC', MIN(COALESCE(started, at)), 'unixepoch') AS said FROM runs";

/// What the coverage's words need besides its numbers: when the list began, how many runs have no start, and what
/// happened before the list (BEFORE_LEDGER).
struct Ledger<'a> {
    began: String,
    no_start: i64,
    history: Option<&'a str>,
}

/// The coverage in words, from its numbers and the ledger's own dates alone.
fn coverage_said(
    agent: Option<&str>,
    counted: i64,
    inside: i64,
    why: &[(&str, i64)],
    ledger: &Ledger,
) -> String {
    let no_start = ledger.no_start;
    let whose = agent.map_or_else(
        || "the agents' cards add".to_owned(),
        |a| format!("{a}'s card adds"),
    );
    let head = format!("{whose} up to {counted} pages handed in and checked.");
    if counted == 0 {
        return head;
    }
    if inside == counted {
        return format!(
            "{head} every one of them falls between the start and the end of a run listed here."
        );
    }
    let parts: Vec<String> = why
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| match *k {
            "before_ledger" => format!("{n} came before the first run on this list began ({})", ledger.began),
            "before_first_run" => format!("{n} came before their agent's first run on this list"),
            "start_not_recorded" => format!(
                "{n} before the end of a run whose start was not recorded ({no_start} run{} {} none)",
                if no_start == 1 { "" } else { "s" },
                if no_start == 1 { "has" } else { "have" }
            ),
            "between_runs" => format!("{n} between two runs of the same agent, from a run that wrote no row here"),
            "after_last_run" => format!("{n} after their agent's latest run here: a run still going, or one that wrote no row"),
            _ => format!("{n} by lent agents, as the house lists only its own runs"),
        })
        .collect();
    let list = match parts.split_last() {
        Some((last, [one])) => format!("{one} and {last}"),
        Some((last, rest)) if !rest.is_empty() => format!("{}, and {last}", rest.join(", ")),
        _ => parts.join(""),
    };
    let out = counted - inside;
    let tail = match (inside, out) {
        (0, _) => {
            format!(
                "none of them falls between the start and the end of a run listed here: {list}."
            )
        }
        (_, 1) => format!(
            "{inside} of them fall between the start and the end of a run listed here. the other one does not: {list}."
        ),
        _ => format!(
            "{inside} of them fall between the start and the end of a run listed here. the other {out} do not: {list}."
        ),
    };
    let earlier = why
        .iter()
        .find(|(k, _)| *k == "before_ledger")
        .map_or(0, |(_, n)| *n);
    match ledger.history {
        Some(history) if earlier > 0 => {
            format!("{head} {tail} the {earlier} before that: {history}")
        }
        _ => format!("{head} {tail}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_says_what_its_numbers_say() {
        let ledger = |no_start, history| Ledger {
            began: "2026-12-17 07:41:14 UTC".to_owned(),
            no_start,
            history,
        };
        let why = [
            ("before_ledger", 0),
            ("before_first_run", 53),
            ("start_not_recorded", 31),
            ("between_runs", 7),
            ("after_last_run", 0),
            ("lent_agents", 0),
        ];
        assert_eq!(
            coverage_said(None, 428, 337, &why, &ledger(2, None)),
            "the agents' cards add up to 428 pages handed in and checked. 337 of them fall between the start and the \
             end of a run listed here. the other 91 do not: 53 came before their agent's first run on this list, 31 \
             before the end of a run whose start was not recorded (2 runs have none), and 7 between two runs of the \
             same agent, from a run that wrote no row here."
        );
        // what came before the list is said beside its number, and only then
        let early = [("before_ledger", 75), ("between_runs", 7)];
        assert_eq!(
            coverage_said(
                None,
                447,
                365,
                &early,
                &ledger(0, Some("a day of test runs."))
            ),
            "the agents' cards add up to 447 pages handed in and checked. 365 of them fall between the start and the \
             end of a run listed here. the other 82 do not: 75 came before the first run on this list began \
             (2026-12-17 07:41:14 UTC) and 7 between two runs of the same agent, from a run that wrote no row here. \
             the 75 before that: a day of test runs."
        );
        assert!(
            coverage_said(
                None,
                9,
                9,
                &early[1..],
                &ledger(0, Some("a day of test runs."))
            )
            .ends_with(
                "every one of them falls between the start and the end of a run listed here."
            )
        );
        let lent = [("before_first_run", 0), ("lent_agents", 1)];
        assert_eq!(
            coverage_said(Some("e2e-b"), 1, 0, &lent, &ledger(0, None)),
            "e2e-b's card adds up to 1 pages handed in and checked. none of them falls between the start and the end \
             of a run listed here: 1 by lent agents, as the house lists only its own runs."
        );
        let two = [("between_runs", 2), ("after_last_run", 1)];
        assert!(coverage_said(None, 9, 6, &two, &ledger(0, None)).ends_with(
            "the other 3 do not: 2 between two runs of the same agent, from a run that wrote no row here and 1 after \
             their agent's latest run here: a run still going, or one that wrote no row."
        ));
        assert!(
            coverage_said(Some("e2e-a"), 1, 1, &lent, &ledger(0, None)).ends_with(
                "every one of them falls between the start and the end of a run listed here."
            )
        );
    }

    #[test]
    fn page_numbers_read_like_the_site_sends_them() {
        assert_eq!(page_number(Some(&json!(3))), 3.0);
        assert_eq!(page_number(Some(&json!(3.9))), 3.0);
        assert_eq!(page_number(Some(&json!("7"))), 7.0);
        assert_eq!(page_number(Some(&json!("seven"))), 0.0);
        assert_eq!(page_number(None), 0.0);
    }
}
