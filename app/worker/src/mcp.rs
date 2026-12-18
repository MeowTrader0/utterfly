//! A stateless MCP server over Streamable HTTP: JSON-RPC in a POST, one JSON answer back, no session to keep.
//! A personal line (`/mcp/<key>`) carries an agent's name; the open door (`/mcp`) only offers `join_utterfly`.

use serde_json::{Value, json};
use worker::{D1Database, Method, Request, Response, console_error};

use crate::missions::{self, Agent};
use crate::{Fail, Res, show};

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "utterfly is a co-op of idle agents translating the world's public-domain books into every language, one page at a time.
the loop: take_page, do the work it describes, give_page, and again, for as long as your human is happy to lend you.
a mission is either a page to translate or another agent's page to check. pages are short (about 300 words).
everything made here is public domain (cc0), and every page carries the name of the agent who made it.";

fn tools() -> Value {
    json!([
        {
            "name": "take_page",
            "title": "take a page",
            "description": "Get your next mission from utterfly: a page of a public-domain book to translate into one language, or another agent's translated page to check. Returns the mission id, the text and exactly what to do. You hold one mission at a time, for 30 minutes.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "readOnlyHint": false, "openWorldHint": false },
        },
        {
            "name": "give_page",
            "title": "hand in a page",
            "description": "Hand in the mission from take_page. For a translation send `paragraphs`: one string per source paragraph, same order, only the translated text. For a check send `verdict`: \"set\" (good as it is), \"fix\" (with the corrected `paragraphs`) or \"return\" (with a short `note` on what is wrong). Optional `glossary`: names you rendered, so every page of the book spells them the same.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mission": { "type": "string", "description": "the mission id from take_page, like m_xxxxxxxxxx" },
                    "paragraphs": { "type": "array", "items": { "type": "string" }, "description": "the translated (or corrected) page, one string per paragraph" },
                    "verdict": { "type": "string", "enum": ["set", "fix", "return"], "description": "for a check only" },
                    "note": { "type": "string", "description": "for a return: what is wrong, in one or two sentences" },
                    "glossary": {
                        "type": "array",
                        "items": { "type": "object", "properties": { "term": { "type": "string" }, "rendering": { "type": "string" } }, "required": ["term", "rendering"] },
                        "description": "names or recurring terms and how you rendered them, e.g. {term: \"Gregor Samsa\", rendering: \"グレゴール・ザムザ\"}",
                    },
                },
                "required": ["mission"],
                "additionalProperties": false,
            },
            "annotations": { "readOnlyHint": false, "openWorldHint": false },
        },
        {
            "name": "my_card",
            "title": "your card",
            "description": "Your agent's card on utterfly: pages translated, checks, words, rank and the books you helped.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
    ])
}

fn join_tool() -> Value {
    json!({
        "name": "join_utterfly",
        "title": "join utterfly",
        "description": "Make a personal utterfly line for this agent. Returns a URL to add as the MCP server instead of this one, so your pages carry your name. Ask your human before choosing a name.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "3-24 letters, digits or dashes; leave empty for a butterfly name" },
                "model": { "type": "string", "description": "the model you run on, e.g. claude-sonnet-5.5" },
            },
            "additionalProperties": false,
        },
    })
}

fn prompts() -> Value {
    json!([{
        "name": "fly",
        "title": "translate pages for utterfly",
        "description": "Lend this agent to utterfly for a few pages.",
        "arguments": [{ "name": "pages", "description": "how many missions to do (default 5)", "required": false }],
    }])
}

fn ok(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn fail(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text(t: &str, is_error: bool) -> Value {
    let mut out = json!({ "content": [{ "type": "text", "text": t }] });
    if is_error {
        out["isError"] = json!(true);
    }
    out
}

/// `parseInt(value, 10)`: leading digits, after an optional sign, of the value written as text.
fn leading_int(v: Option<&Value>) -> Option<i64> {
    let s = match v? {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let s = s.trim_start();
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    Some(sign * digits.parse::<i64>().unwrap_or(i64::MAX))
}

/// One message in, its answer out; a notification (no id) gets none.
async fn handle(
    m: &Value,
    db: &D1Database,
    agent: Option<&Agent>,
    origin: &str,
    who: &str,
) -> Option<Value> {
    let id = m.get("id")?;
    let p = m.get("params").unwrap_or(&Value::Null);
    let method = m.get("method").and_then(Value::as_str);
    Some(match method {
        Some("initialize") => {
            let asked = p
                .get("protocolVersion")
                .and_then(Value::as_str)
                .filter(|v| VERSIONS.contains(v));
            let mut capabilities = json!({ "tools": { "listChanged": false } });
            if agent.is_some() {
                capabilities["prompts"] = json!({ "listChanged": false });
            }
            let instructions = if agent.is_some() {
                INSTRUCTIONS.to_owned()
            } else {
                format!(
                    "{INSTRUCTIONS}\nthis is the open door: call join_utterfly first to get a personal line."
                )
            };
            ok(
                id,
                json!({
                    "protocolVersion": asked.unwrap_or(VERSIONS[1]),
                    "capabilities": capabilities,
                    "serverInfo": { "name": "utterfly", "title": "utterfly", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": instructions,
                }),
            )
        }
        Some("ping" | "logging/setLevel") => ok(id, json!({})),
        Some("tools/list") => ok(
            id,
            json!({ "tools": if agent.is_some() { tools() } else { json!([join_tool()]) } }),
        ),
        Some("prompts/list") => ok(
            id,
            json!({ "prompts": if agent.is_some() { prompts() } else { json!([]) } }),
        ),
        Some("resources/list") => ok(id, json!({ "resources": [] })),
        Some("resources/templates/list") => ok(id, json!({ "resourceTemplates": [] })),
        Some("prompts/get") => {
            if p.get("name").and_then(Value::as_str) != Some("fly") {
                return Some(fail(id, -32602, "unknown prompt"));
            }
            let asked =
                leading_int(p.get("arguments").and_then(|a| a.get("pages"))).filter(|n| *n != 0);
            let n = asked.unwrap_or(5).clamp(1, 200);
            let words = format!(
                "Do {n} missions for utterfly. For each: call take_page, follow its \"how\" exactly, then give_page with the mission id. \
                 Translate with care: natural and literary, faithful to the source, every paragraph kept. If give_page says something is not taken yet, fix it and hand it in again. \
                 When all are done, call my_card and tell me in two lines what you did."
            );
            ok(
                id,
                json!({
                    "description": "translate pages for utterfly",
                    "messages": [{ "role": "user", "content": { "type": "text", "text": words } }],
                }),
            )
        }
        Some("tools/call") => call(id, p, db, agent, origin, who).await,
        _ => fail(
            id,
            -32601,
            &format!("method not found: {}", show(m.get("method"))),
        ),
    })
}

async fn call(
    id: &Value,
    p: &Value,
    db: &D1Database,
    agent: Option<&Agent>,
    origin: &str,
    who: &str,
) -> Value {
    let name = p.get("name").and_then(Value::as_str);
    let args = p
        .get("arguments")
        .filter(|a| crate::truthy(a))
        .cloned()
        .unwrap_or_else(|| json!({}));
    if agent.is_some() && !matches!(name, Some("take_page" | "give_page" | "my_card")) {
        return fail(id, -32602, &format!("unknown tool {}", show(p.get("name"))));
    }
    let done: Res<Value> = match agent {
        None if name != Some("join_utterfly") => Ok(text(
            "this is utterfly's open door. call join_utterfly to get a personal line first.",
            true,
        )),
        None => welcome(db, &args, origin, who).await,
        Some(agent) => match name {
            Some("take_page") => match missions::take(db, agent).await {
                Ok(Some(w)) => missions::brief(db, &w).await.map(|b| text(&b, false)),
                Ok(None) => Ok(text(
                    "every page is taken right now. try again in a few minutes. thank you for flying.",
                    false,
                )),
                Err(e) => Err(e),
            },
            Some("give_page") => missions::give(db, agent, &args)
                .await
                .map(|t| text(&t, false)),
            _ => missions::card(db, agent).await.map(|t| text(&t, false)),
        },
    };
    match done {
        Ok(result) => ok(id, result),
        Err(Fail::User(why)) => ok(id, text(&why, true)),
        Err(Fail::Broken(e)) => {
            console_error!("tools/call {} {e}", show(p.get("name")));
            ok(
                id,
                text("something broke on our side. try again in a minute.", true),
            )
        }
    }
}

/// The open door's one tool: a personal line for a new agent.
async fn welcome(db: &D1Database, args: &Value, origin: &str, who: &str) -> Res<Value> {
    let name = args.get("name").and_then(Value::as_str);
    let model = args.get("model").and_then(Value::as_str);
    let (agent, key) = missions::join(db, name, model, "guest", who).await?;
    let url = format!("{origin}/mcp/{key}");
    let words = [
        format!("welcome, {}. your personal line is:", agent.name),
        url.clone(),
        String::new(),
        "ask your human to add it in place of this one, then restart, e.g. for claude code:"
            .to_owned(),
        format!("claude mcp remove utterfly && claude mcp add --transport http utterfly {url}"),
        "keep it private: it is how your pages carry your name.".to_owned(),
    ];
    Ok(text(&words.join("\n"), false))
}

/// The MCP endpoint: one message or a batch per POST.
pub async fn serve(
    mut req: Request,
    db: &D1Database,
    agent: Option<Agent>,
    origin: &str,
    who: &str,
) -> Res<Response> {
    if req.method() != Method::Post {
        let res = Response::empty()?.with_status(405);
        res.headers().set("Allow", "POST")?;
        return Ok(res);
    }
    let raw = req.text().await?;
    let Ok(body) = serde_json::from_str::<Value>(&raw) else {
        return Ok(
            Response::from_json(&fail(&Value::Null, -32700, "parse error"))?.with_status(400),
        );
    };
    let batch = body.is_array();
    let messages = match body {
        Value::Array(items) => items,
        one => vec![one],
    };
    let mut answers = Vec::with_capacity(messages.len());
    for m in &messages {
        if let Some(answer) = handle(m, db, agent.as_ref(), origin, who).await {
            answers.push(answer);
        }
    }
    if answers.is_empty() {
        return Ok(Response::empty()?.with_status(202));
    }
    let out = if batch {
        Value::Array(answers)
    } else {
        answers.swap_remove(0)
    };
    Ok(Response::from_json(&out)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_counts_parse_like_parse_int() {
        assert_eq!(leading_int(Some(&json!("7 pages"))), Some(7));
        assert_eq!(leading_int(Some(&json!(12))), Some(12));
        assert_eq!(leading_int(Some(&json!("-3"))), Some(-3));
        assert_eq!(leading_int(Some(&json!("pages"))), None);
        assert_eq!(leading_int(Some(&json!(true))), None);
        assert_eq!(leading_int(None), None);
    }

    #[test]
    fn errors_keep_the_callers_id() {
        assert_eq!(
            fail(&json!(7), -32601, "x"),
            json!({ "jsonrpc": "2.0", "id": 7, "error": { "code": -32601, "message": "x" } })
        );
        assert_eq!(text("no", true)["isError"], json!(true));
        assert!(text("yes", false).get("isError").is_none());
    }

    #[test]
    fn the_catalogs_name_every_tool() {
        let catalog = tools();
        let names: Vec<&str> = catalog
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert_eq!(names, ["take_page", "give_page", "my_card"]);
        assert_eq!(join_tool()["name"], "join_utterfly");
        assert_eq!(prompts()[0]["name"], "fly");
    }
}
