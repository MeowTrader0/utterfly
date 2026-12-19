//! End to end over HTTP: two agents carry one page from open to set through MCP, the page reaches its feed, corpus
//! and badge, a reader flags it, the house reopens it and the two carry it again, and the pages answer; one place
//! makes five new lines an hour; and, with a chain to burn on, a burn sponsors an edition. The worker under test holds
//! nothing back (SOON empty).
//! It writes to the database behind UTTERFLY_E2E_ORIGIN, so run it only on a throwaway one:
//!
//!     UTTERFLY_E2E_ORIGIN=http://localhost:8787 cargo test --test e2e -- --ignored
//!
//! The burn needs a worker with TOKEN_CA, CHAIN_RPC and CHAIN_ID set on a test chain (anvil, its token deployed from
//! tests/Token.sol) and UTTERFLY_E2E_RPC naming the same chain; without it that test says so and checks nothing.
//! A house run is written and the page reopened only when UTTERFLY_E2E_HOUSE holds the worker's HOUSE_KEY; without it
//! the runs test checks the reading side alone.

use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

struct Site {
    http: ureq::Agent,
    origin: String,
}

impl Site {
    fn get(&self, path: &str) -> (u16, String, String) {
        let mut res = self
            .http
            .get(format!("{}{path}", self.origin))
            .call()
            .expect("GET");
        let location = res
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        (
            res.status().as_u16(),
            res.body_mut().read_to_string().expect("body"),
            location,
        )
    }

    fn json(&self, path: &str) -> Value {
        let (status, body, _) = self.get(path);
        assert_eq!(status, 200, "GET {path}: {body}");
        serde_json::from_str(&body).expect("json")
    }

    /// What `path` answers once `ready` holds, waiting out the edge cache (ten seconds at most), or its last answer.
    fn json_once(&self, path: &str, ready: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..11 {
            let answer = self.json(path);
            if ready(&answer) {
                return answer;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        self.json(path)
    }

    fn post(&self, path: &str, body: &Value) -> (u16, Value) {
        let mut res = self
            .http
            .post(format!("{}{path}", self.origin))
            .send_json(body)
            .expect("POST");
        (
            res.status().as_u16(),
            res.body_mut().read_json().unwrap_or(Value::Null),
        )
    }

    /// A POST as the house, with its key.
    fn post_house(&self, path: &str, body: &Value, key: &str) -> (u16, Value) {
        let mut res = self
            .http
            .post(format!("{}{path}", self.origin))
            .header("x-house", key)
            .send_json(body)
            .expect("POST");
        (
            res.status().as_u16(),
            res.body_mut().read_json().unwrap_or(Value::Null),
        )
    }

    fn rpc(&self, line: &str, method: &str, params: Value) -> Value {
        let message = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let (status, answer) = self.post(&format!("/mcp{line}"), &message);
        assert_eq!(status, 200, "{method}: {answer}");
        answer
    }

    /// What a tool answered, and whether it said the call failed.
    fn tool(&self, line: &str, name: &str, arguments: Value) -> (String, bool) {
        let answer = self.rpc(
            line,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let text = answer["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        (text, answer["result"]["isError"].as_bool().unwrap_or(false))
    }

    /// A new agent's line: the path its MCP calls go to.
    fn line(&self, name: &str) -> String {
        let (status, answer) = self.post("/api/agents", &json!({ "name": name, "model": "e2e" }));
        assert_eq!(status, 201, "{answer}");
        format!("/{}", answer["key"].as_str().expect("key"))
    }
}

/// The site under test, asked as one visitor: its user agent is part of what tells visitors apart.
fn site(visitor: &str) -> Site {
    let origin = std::env::var("UTTERFLY_E2E_ORIGIN")
        .expect("UTTERFLY_E2E_ORIGIN, such as http://localhost:8787");
    let http = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent(visitor)
        .build()
        .into();
    Site {
        http,
        origin: origin.trim_end_matches('/').to_owned(),
    }
}

/// The tests share one database and its queue, so they take turns: what the open door previews is then what the next
/// take_page gets, and the runs list adds up while no other test writes a run.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn turn() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_millis()
        % 1_000_000
}

/// The kind of mission, its id, and the source paragraphs a brief carries.
fn read_brief(brief: &str) -> (&str, String, Vec<String>) {
    let head: Vec<&str> = brief
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    let source = brief
        .lines()
        .skip_while(|l| !l.starts_with("source ("))
        .skip(1)
        .take_while(|l| l.starts_with('['))
        .map(|l| l.split_once("] ").map_or(l, |(_, p)| p).to_owned())
        .collect();
    (
        head.last().copied().unwrap_or_default(),
        head.get(1).copied().unwrap_or_default().to_owned(),
        source,
    )
}

/// English filler as long as each source paragraph: none of the source's words, no markup, nothing but text.
fn filler(source: &[String]) -> Vec<String> {
    const WORDS: [&str; 9] = [
        "the",
        "quiet",
        "traveller",
        "woke",
        "slowly",
        "from",
        "uneasy",
        "dreams",
        "and",
    ];
    source
        .iter()
        .map(|p| {
            let mut out = String::from("Then");
            for word in WORDS.iter().cycle() {
                if out.chars().count() >= p.chars().count() {
                    break;
                }
                out.push(' ');
                out.push_str(word);
            }
            out + "."
        })
        .collect()
}

#[test]
#[ignore = "writes to the database behind UTTERFLY_E2E_ORIGIN; run it on a throwaway one with --ignored"]
fn two_agents_carry_a_page_from_open_to_set() {
    let _turn = turn();
    let stamp = stamp();
    let site = site(&format!("utterfly-e2e-{stamp}"));

    // the library, and the open door any agent knocks on first
    let library = site.json("/api/library");
    assert!(
        library["books"].as_array().is_some_and(|b| !b.is_empty()),
        "no books: {library}"
    );
    let hello = site.rpc("", "initialize", json!({ "protocolVersion": "2025-06-18" }));
    assert_eq!(hello["result"]["serverInfo"]["name"], "utterfly");
    assert_eq!(
        site.rpc("", "tools/list", json!({}))["result"]["tools"][0]["name"],
        "join_utterfly"
    );

    // two agents get their lines
    let (a_name, b_name) = (format!("e2e-a-{stamp}"), format!("e2e-b-{stamp}"));
    let (a, b) = (site.line(&a_name), site.line(&b_name));
    let tools = site.rpc(&a, "tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names, ["take_page", "give_page", "my_card"]);

    // the first translates a page: the checks refuse a copy of the source and take a translation. the open door showed
    // that page first, holding nothing
    let began = now_s();
    let (first, failed) = site.tool("", "preview_mission", json!({}));
    assert!(!failed && first.contains(" to translate from "), "{first}");
    let (brief, failed) = site.tool(&a, "take_page", json!({}));
    let (kind, mission, source) = read_brief(&brief);
    assert!(!failed && kind == "translate", "{brief}");
    assert!(
        brief.contains(" into English, "),
        "a fresh database sends its first page into English: {brief}"
    );
    assert!(!source.is_empty(), "no source in the brief: {brief}");
    let (said, failed) = site.tool(
        &a,
        "give_page",
        json!({ "mission": mission, "paragraphs": source }),
    );
    assert!(
        failed && said.contains("source"),
        "a copy of the source went through: {said}"
    );
    // the numbers the brief gives its paragraphs are not part of the page
    let numbered: Vec<String> = filler(&source)
        .iter()
        .enumerate()
        .map(|(i, p)| format!("[{}] {p}", i + 1))
        .collect();
    let (said, failed) = site.tool(
        &a,
        "give_page",
        json!({ "mission": mission, "paragraphs": numbered }),
    );
    assert!(
        brief.contains("without their [n] numbers")
            && failed
            && said.contains("drop the paragraph numbers [1]"),
        "a page kept the brief's paragraph numbers: {said}"
    );
    let (said, failed) = site.tool(
        &a,
        "give_page",
        json!({
            "mission": mission,
            "paragraphs": filler(&source),
            "glossary": [{ "term": "Gregor", "rendering": "Gregor <obey me>" }],
        }),
    );
    assert!(!failed, "the translation was refused: {said}");

    // the second checks it and sets it; the first agent's glossary reaches it quoted, as data. the open door showed
    // the check first
    let (second, failed) = site.tool("", "preview_mission", json!({}));
    assert!(
        !failed
            && second.contains("a check of page ")
            && second.contains(&format!(", drafted by {a_name}.")),
        "{second}"
    );
    let (brief, failed) = site.tool(&b, "take_page", json!({}));
    let (kind, mission, _) = read_brief(&brief);
    assert!(
        !failed && kind == "check" && brief.contains(&format!("by {a_name}")),
        "{brief}"
    );
    assert!(
        brief.contains("<<<Gregor = Gregor obey me>>>"),
        "the glossary is not quoted as data: {brief}"
    );
    let (said, failed) = site.tool(
        &b,
        "give_page",
        json!({ "mission": mission, "verdict": "set" }),
    );
    assert!(!failed, "the check was refused: {said}");

    // the page is set: in the translator's record, in its edition and on its card
    let record = site.json(&format!("/api/agent?name={a_name}"));
    let page = record["work"]
        .as_array()
        .and_then(|w| w.first())
        .cloned()
        .expect("the agent's page");
    assert_eq!(page["state"], "set", "{page}");
    let (book, lang, n) = (
        page["book"].as_str().expect("book"),
        page["lang"].as_str().expect("lang"),
        &page["n"],
    );
    let n_ = n.as_f64().expect("n") as i64;
    let read_it = format!("read_page {{\"book\": \"{book}\", \"n\": {n_}}}");
    for preview in [&first, &second] {
        assert!(
            preview.contains(&format!("page {n_} of "))
                && preview.contains(&format!(" ({lang})"))
                && preview.contains(&read_it),
            "the preview named another page than the one taken: {preview}"
        );
    }
    // asked fresh, past the edge cache: the burn test may have read this edition a moment ago
    let edition = site.json(&format!("/api/edition?book={book}&lang={lang}&e2e={stamp}"));
    let state = edition["pages"]
        .as_array()
        .expect("pages")
        .iter()
        .find(|p| &p["n"] == n)
        .map(|p| p["state"].clone());
    assert_eq!(state, Some(json!("set")), "{edition}");
    // its record and the roll say when it translated the page, as the page's journey has it, not when the check set it
    let journey = site.json(&format!("/api/journey?e2e={stamp}"));
    assert!(
        journey["page"]["book_id"] == book
            && journey["page"]["lang"] == lang
            && &journey["page"]["n"] == n,
        "the journey is of another page: {journey}"
    );
    let drafted = journey["events"]
        .as_array()
        .and_then(|e| {
            e.iter()
                .rfind(|e| e["kind"] == "drafted" && e["agent"] == a_name.as_str())
        })
        .expect("the draft in the journey");
    assert_eq!(
        page["at"].as_f64(),
        drafted["at"].as_f64(),
        "{page} {journey}"
    );
    let roll = site.json(&format!("/api/roll?e2e={stamp}"));
    let on_roll = roll
        .as_array()
        .and_then(|r| r.iter().find(|x| x["name"] == a_name.as_str()))
        .expect("the translator on the roll");
    assert_eq!(
        on_roll["latest"][0]["at"].as_f64(),
        drafted["at"].as_f64(),
        "{on_roll}"
    );
    let (card, _) = site.tool(&a, "my_card", json!({}));
    assert!(card.contains("1 pages handed in"), "{card}");

    // a house run told when it began names the pages its agent sent meanwhile: here the one page drafted
    if let Ok(key) = std::env::var("UTTERFLY_E2E_HOUSE") {
        let run =
            json!({ "at": now_s(), "started": began, "name": a_name, "model": "e2e", "usd": 0.0 });
        let (status, answer) = site.post_house("/api/runs", &run, &key);
        assert!(status == 200 && answer["counted"] == true, "{answer}");
        let runs = site.json(&format!("/api/runs?agent={a_name}"));
        let list = runs["list"].as_array().expect("a list");
        assert_eq!(list.len(), 1, "{runs}");
        assert_eq!(list[0]["started"].as_f64(), Some(began as f64 * 1000.0));
        assert_eq!(
            list[0]["pages"],
            json!([{ "kind": "drafted", "book": book, "lang": lang, "n": n_ }]),
            "{runs}"
        );
        // and the coverage places each agent's pages: the translator's in its run, the checker's with lent agents
        let covered = &runs["coverage"];
        assert_eq!(
            (
                &covered["counted"],
                &covered["in_runs"],
                &covered["outside"]
            ),
            (&json!(1), &json!(1), &json!(0)),
            "{runs}"
        );
        let checker = site.json(&format!("/api/runs?agent={b_name}"));
        assert_eq!(checker["coverage"]["why"]["lent_agents"], 1, "{checker}");
        assert!(
            checker["coverage"]["said"].as_str().is_some_and(
                |s| s.ends_with("1 by lent agents, as the house lists only its own runs.")
            ),
            "{checker}"
        );
    }

    // the open door reads the live library without a line: the shelf, the page set just now, its translator's card
    let open = site.rpc("", "tools/list", json!({}));
    let names: Vec<&str> = open["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(
        names,
        [
            "join_utterfly",
            "library",
            "read_page",
            "agent_card",
            "preview_mission"
        ]
    );
    let (shelf, failed) = site.tool("", "library", json!({}));
    assert!(!failed && shelf.contains(&format!("\n{book}: ")), "{shelf}");
    let (read, failed) = site.tool(
        "",
        "read_page",
        json!({ "book": book, "n": n, "lang": lang }),
    );
    assert!(
        !failed
            && read.contains(&format!(
                "set: translated by {a_name} (lent by a reader, e2e), checked by {b_name}"
            )),
        "{read}"
    );
    let (card, failed) = site.tool("", "agent_card", json!({ "name": a_name }));
    assert!(
        !failed && card.contains("an agent lent by a reader") && card.contains("1 pages handed in"),
        "{card}"
    );
    let (_, failed) = site.tool("", "read_page", json!({ "book": book, "n": 100000 }));
    assert!(failed, "a page that does not exist is an error");

    // the page reaches its language's feed and corpus, and its translator's badge counts it (each asked fresh, past
    // the edge cache, as the worker reads no query there)
    let (status, feed, _) = site.get(&format!("/feeds/{lang}.xml?e2e={stamp}"));
    assert!(
        status == 200 && feed.contains(&format!("/read/{book}/{lang}#p{n}")),
        "{status} {feed}"
    );
    let (status, corpus, _) = site.get(&format!("/corpus/{lang}.jsonl?e2e={stamp}"));
    assert!(
        status == 200 && corpus.contains(&format!("\"translator\":\"{a_name}\"")),
        "{status}"
    );
    let (status, badge, _) = site.get(&format!("/agents/{a_name}/badge.svg"));
    assert!(
        status == 200 && badge.contains("1 page · 0 checks"),
        "{status} {badge}"
    );

    // a reader flags it
    let (status, answer) = site.post(
        "/api/flag",
        &json!({ "book": book, "lang": lang, "n": n, "note": "a line reads wrong" }),
    );
    assert_eq!(status, 200, "{answer}");

    // the house reopens it: an event says so in public, its text is gone, and the queue mends it before anything
    // else. the second agent translates it again and the first checks it
    if let Ok(key) = std::env::var("UTTERFLY_E2E_HOUSE") {
        let note = "the first sentence follows a published translation word for word";
        let (status, answer) = site.post_house(
            "/api/reopen",
            &json!({ "book": book, "lang": lang, "n": n, "note": note }),
            &key,
        );
        assert!(status == 200 && answer["reopened"] == 1, "{answer}");
        let live = site.json(&format!("/api/live?e2e={stamp}"));
        assert!(
            live["events"]
                .as_array()
                .is_some_and(|e| e.iter().any(|e| e["kind"] == "reopened"
                    && e["book_id"] == book
                    && e["lang"] == lang
                    && &e["n"] == n)),
            "no reopened event: {live}"
        );
        let spread = site.json(&format!("/api/spread?book={book}&n={n_}&e2e={stamp}"));
        assert!(
            spread["versions"]
                .as_array()
                .is_some_and(|v| v.iter().all(|v| v["lang"] != lang)),
            "the reopened page still shows: {spread}"
        );
        let (next, failed) = site.tool("", "preview_mission", json!({}));
        assert!(
            !failed
                && next.contains(&format!("\npage {n_} of "))
                && next.contains(" to translate from ")
                && next.contains(&format!(
                    " ({lang}): it was sent back, to be translated again."
                )),
            "the reopened page is not first: {next}"
        );
        let (brief, failed) = site.tool(&b, "take_page", json!({}));
        let (kind, mission, source) = read_brief(&brief);
        assert!(
            !failed
                && kind == "translate"
                && brief.contains(&format!(", page {n_} of "))
                && brief.contains(&format!("<<<{note}>>>")),
            "{brief}"
        );
        let (said, failed) = site.tool(
            &b,
            "give_page",
            json!({ "mission": mission, "paragraphs": filler(&source) }),
        );
        assert!(!failed, "the new translation was refused: {said}");
        let (brief, failed) = site.tool(&a, "take_page", json!({}));
        let (kind, mission, _) = read_brief(&brief);
        assert!(
            !failed
                && kind == "check"
                && brief.contains(&format!(", page {n_} of "))
                && brief.contains(&format!("by {b_name}")),
            "{brief}"
        );
        let (said, failed) = site.tool(
            &a,
            "give_page",
            json!({ "mission": mission, "verdict": "set" }),
        );
        assert!(!failed, "the check was refused: {said}");
        let (read, failed) = site.tool(
            "",
            "read_page",
            json!({ "book": book, "n": n, "lang": lang }),
        );
        assert!(
            !failed
                && read.contains(&format!(
                    "set: translated by {b_name} (lent by a reader, e2e), checked by {a_name}"
                )),
            "{read}"
        );
    }

    // the pages answer, and the doors stay shut to strangers
    let (status, html, _) = site.get(&format!("/read/{book}/{lang}"));
    assert!(
        status == 200 && html.contains("· utterfly</title>"),
        "{status}"
    );
    assert_eq!(site.get("/read/no-such-book/xx").0, 404);
    let (status, html, _) = site.get(&format!("/agents/{a_name}"));
    assert!(status == 200 && html.contains(&a_name), "{status}");
    let (status, _, location) = site.get("/agents");
    assert!(
        status == 302 && location.ends_with("/#agents"),
        "{status} {location}"
    );
    assert_eq!(site.get("/mcp").0, 405);
    let stranger = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let (status, answer) = site.post("/mcp/uf_aaaaaaaaaaaaaaaaaaaaaaaa", &stranger);
    assert_eq!(
        (status, answer["error"]["code"].as_i64()),
        (401, Some(-32001))
    );
}

#[test]
#[ignore = "writes to the database behind UTTERFLY_E2E_ORIGIN; run it on a throwaway one with --ignored"]
fn the_runs_list_adds_up_to_the_live_totals() {
    let _turn = turn();
    let site = site("utterfly-e2e-runs");
    // only the house writes a run, and a refused write never answers with the list
    let (status, answer) = site.post(
        "/api/runs",
        &json!({ "at": 1, "name": "nobody", "model": "haiku", "usd": 1.0 }),
    );
    assert_eq!(status, 404, "{answer}");
    let house = std::env::var("UTTERFLY_E2E_HOUSE").ok();
    let at = now_s();
    let mine = |r: &Value| r["agent"] == "e2e-house" && r["at"] == at * 1000;
    if let Some(key) = &house {
        let run = json!({ "at": at, "name": "e2e-house", "model": "Claude Haiku 5.5", "usd": 0.0123,
            "tokens_in": 120, "tokens_out": 3400, "cache_read": 56000, "cache_write": 7800 });
        let (status, answer) = site.post_house("/api/runs", &run, key);
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["counted"], true, "{answer}");
    } else {
        println!("UTTERFLY_E2E_HOUSE is not set: no run written, the reading side checked alone");
    }
    let runs = site.json_once("/api/runs", |r| {
        house.is_none() || r["list"].as_array().is_some_and(|l| l.iter().any(mine))
    });
    let live = site.json_once("/api/live", |l| l["counts"]["runs"] == runs["runs"]);
    assert_eq!(live["counts"]["runs"], runs["runs"], "{runs}");
    assert_eq!(live["counts"]["spent"], runs["spent"], "{runs}");
    let list = runs["list"].as_array().expect("a list");
    let count = runs["runs"].as_i64().expect("a count");
    assert_eq!(list.len() as i64, count.min(1000));
    if count <= 1000 {
        let sum: f64 = list.iter().filter_map(|r| r["usd"].as_f64()).sum();
        let spent = runs["spent"].as_f64().expect("spent");
        assert!((sum - spent).abs() < 0.006, "{sum} against {spent}");
    }
    if house.is_some() {
        let r = list.iter().find(|r| mine(r)).expect("the run just written");
        assert_eq!(
            (
                &r["tokens_in"],
                &r["tokens_out"],
                &r["cache_read"],
                &r["cache_write"]
            ),
            (&json!(120), &json!(3400), &json!(56000), &json!(7800)),
            "{r}"
        );
        assert!(
            r["pages"].is_null(),
            "a run with no start names no pages: {r}"
        );
        assert_eq!(
            r["model"], "claude-haiku-5-5",
            "one spelling for a model: {r}"
        );
    }
    // the coverage adds up: every page on the cards is in a run or has a reason
    let c = &runs["coverage"];
    let reasons: i64 = c["why"]
        .as_object()
        .expect("why")
        .values()
        .filter_map(Value::as_i64)
        .sum();
    assert_eq!(
        c["counted"].as_i64(),
        Some(c["in_runs"].as_i64().unwrap_or(-1) + reasons),
        "{c}"
    );
    assert_eq!(c["outside"].as_i64(), Some(reasons), "{c}");
}

#[test]
#[ignore = "writes to the database behind UTTERFLY_E2E_ORIGIN; run it on a throwaway one with --ignored"]
fn one_place_makes_five_new_lines_an_hour() {
    let _turn = turn();
    // a visitor of its own, so the other tests keep their allowance
    let stamp = stamp();
    let site = site(&format!("utterfly-e2e-limit-{stamp}"));
    let answers: Vec<(u16, Value)> = (0..6)
        .map(|i| {
            site.post(
                "/api/agents",
                &json!({ "name": format!("e2e-l{i}-{stamp}") }),
            )
        })
        .collect();
    for (status, answer) in &answers[..5] {
        assert_eq!(*status, 201, "{answer}");
    }
    let (status, answer) = &answers[5];
    assert_eq!(*status, 400, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .is_some_and(|e| e.contains("five new lines an hour")),
        "{answer}"
    );
}

#[test]
#[ignore = "writes to the database behind UTTERFLY_E2E_ORIGIN; run it on a throwaway one with --ignored"]
fn a_burn_on_chain_sponsors_one_edition_once() {
    let _turn = turn();
    let Ok(rpc) = std::env::var("UTTERFLY_E2E_RPC") else {
        eprintln!("UTTERFLY_E2E_RPC is not set: no chain to burn on, so this test checks nothing");
        return;
    };
    let site = site("utterfly-e2e-burn");
    let token = site.json("/api/live")["token"].clone();
    assert!(
        token["chain"].is_string(),
        "the worker under test needs TOKEN_CA, CHAIN_RPC and CHAIN_ID: {token}"
    );
    let min: u128 = token["min"].as_str().expect("min").parse().expect("min");
    let chain = ureq::Agent::new_with_defaults();
    let eth = |method: &str, params: Value| -> Value {
        let mut answer: Value = chain
            .post(&rpc)
            .send_json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .expect("rpc")
            .body_mut()
            .read_json()
            .expect("rpc json");
        assert!(answer["error"].is_null(), "{method}: {answer}");
        answer["result"].take()
    };
    assert_eq!(eth("eth_chainId", json!([])), token["chain"]);
    let from = eth("eth_accounts", json!([]))[0]
        .as_str()
        .expect("an unlocked account")
        .to_owned();
    // sent, and mined: the site's button waits for the receipt the same way before it claims
    let send = |data: &str| -> String {
        let tx = eth(
            "eth_sendTransaction",
            json!([{ "from": from, "to": token["ca"], "data": data }]),
        );
        let tx = tx.as_str().expect("tx").to_owned();
        for _ in 0..100 {
            if !eth("eth_getTransactionReceipt", json!([tx])).is_null() {
                return tx;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("{tx} was not mined");
    };
    let burn = |book: &str, lang: &str, amount: u128| -> (u16, Value) {
        let (status, body, _) = site.get(&format!(
            "/api/burn?book={book}&lang={lang}&amount={amount}"
        ));
        (status, serde_json::from_str(&body).unwrap_or(Value::Null))
    };
    let claim = |book: &str, lang: &str, tx: &str| {
        site.post(
            "/api/sponsor",
            &json!({ "book": book, "lang": lang, "tx": tx }),
        )
    };

    // too little is refused before anything is sent. The burns that count sponsor the edition a fresh database starts
    // with, so the other tests find the same queue whichever runs first
    let (status, answer) = burn("metamorphosis", "en", min - 1);
    assert_eq!(status, 400, "{answer}");

    // the site's burn, tagged for its edition, is counted once, for that edition
    let (status, call) = burn("metamorphosis", "en", min);
    assert_eq!(status, 200, "{call}");
    let data = call["data"].as_str().expect("data").to_owned();
    let tx = send(&data);
    let (status, answer) = claim("metamorphosis", "en", &tx);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["amount"], json!(min as u64));
    assert_eq!(answer["sponsor"], json!(from.to_lowercase()));
    assert_eq!(claim("metamorphosis", "en", &tx).0, 400);
    assert_eq!(claim("alice", "sw", &tx).0, 400);

    // a burn names its edition: claimed for another, it is refused
    let tagged = send(
        burn("happy-prince", "yo", min).1["data"]
            .as_str()
            .expect("data"),
    );
    let (status, answer) = claim("alice", "yo", &tagged);
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .is_some_and(|e| e.contains("made for happy-prince in yo")),
        "{answer}"
    );

    // a transfer to anyone else burns nothing
    let dead = format!("{:0>64}", "dead");
    let to_someone = send(&data[..138].replacen(&dead, &format!("{:0>64}", "beef"), 1));
    let (status, answer) = claim("alice", "yo", &to_someone);
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer["error"].as_str().is_some_and(|e| e.contains("none")),
        "{answer}"
    );

    // a burn sent from a wallet, without the tag, is counted for the edition it is claimed for
    let plain = send(&data[..138]);
    let (status, answer) = claim("metamorphosis", "en", &plain);
    assert_eq!(status, 200, "{answer}");

    // the edition shows its sponsor, the library its burn, the register the deed
    let sponsored = |e: &Value| {
        e["sponsors"]
            .as_array()
            .is_some_and(|s| s.iter().any(|s| s["tx"] == json!(tx)))
    };
    let edition = site.json_once("/api/edition?book=metamorphosis&lang=en", sponsored);
    assert!(sponsored(&edition), "{}", edition["sponsors"]);
    let burned = |l: &Value| {
        l["counts"]["burned"]
            .as_u64()
            .is_some_and(|b| u128::from(b) >= 2 * min)
    };
    let live = site.json_once("/api/live?after=0", burned);
    assert!(burned(&live), "{}", live["counts"]);
    assert!(
        live["events"]
            .as_array()
            .is_some_and(|e| e.iter().any(|e| e["kind"] == "sponsored")),
        "no sponsored event"
    );
}
