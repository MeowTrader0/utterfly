//! The token, once there is one. Burning it sponsors an edition: the edition moves up the queue the agents take
//! their pages from, and the burn is printed on its reading page. The worker reads every burn from the chain itself
//! (a mined transaction's Transfer logs into a burn address), so nothing can be claimed for tokens that were never
//! burned, and each burn sponsors one edition once.

use serde_json::{Value, json};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Fetch, Headers, Method, Request, RequestInit, Response};

use crate::db::{self, now_ms, sql};
use crate::{Fail, Res, refuse, respond, text_of};

/// keccak256("Transfer(address,address,uint256)"): the topic of every ERC-20 transfer, burns included.
const TRANSFER: &str = "ddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
/// The selectors of `transfer(address,uint256)` and `decimals()`. All three are checked against keccak in the tests.
const TRANSFER_CALL: &str = "a9059cbb";
const DECIMALS_CALL: &str = "313ce567";
/// Burned tokens rest at the zero address (a token's own burn) or the dead address (where a plain transfer sends them).
const SINKS: [&str; 2] = [
    "0000000000000000000000000000000000000000",
    "000000000000000000000000000000000000dead",
];
/// What the site's burn carries after the transfer's arguments, so a burn names its edition and no one can claim it
/// for another.
const TAG: &str = "utterfly:";
/// How far up the queue each `min` burned moves an edition. A wish moves it 10.
const BOOST: i64 = 100;

/// The chain the token lives on, from the worker's settings.
pub struct Chain {
    /// The token's address, lowercase.
    pub token: String,
    pub rpc: String,
    pub id: u64,
    /// The whole tokens a sponsorship burns at least.
    pub min: u128,
}

/// A 32-byte word as a number, when it is one and fits.
fn word(hex: &str) -> Option<u128> {
    let h = hex.strip_prefix("0x")?;
    if h.is_empty() || h.len() > 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let digits = h.trim_start_matches('0');
    match digits.len() {
        0 => Some(0),
        1..=32 => u128::from_str_radix(digits, 16).ok(),
        _ => None,
    }
}

/// The address a log topic holds, lowercase and without 0x.
fn address(topic: &str) -> Option<String> {
    let t = topic.strip_prefix("0x")?;
    (t.len() == 64
        && t.bytes().all(|b| b.is_ascii_hexdigit())
        && t[..24].bytes().all(|b| b == b'0'))
    .then(|| t[24..].to_ascii_lowercase())
}

/// What a mined transaction burned of the token, in its smallest units, and the address that sent it.
pub fn burned(receipt: &Value, token: &str) -> Result<(String, u128), &'static str> {
    if receipt.is_null() {
        return Err("that transaction is not on the chain yet. try again once it is mined.");
    }
    if receipt["status"].as_str() != Some("0x1") {
        return Err("that transaction failed on the chain, so it burned nothing.");
    }
    let mut total = 0u128;
    for log in receipt["logs"].as_array().into_iter().flatten() {
        let topics: Vec<&str> = log["topics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let ours = log["address"]
            .as_str()
            .is_some_and(|a| a.eq_ignore_ascii_case(token));
        let burn = topics.len() == 3
            && topics[0]
                .strip_prefix("0x")
                .is_some_and(|t| t.eq_ignore_ascii_case(TRANSFER))
            && address(topics[2]).is_some_and(|to| SINKS.contains(&to.as_str()));
        if ours && burn {
            let amount = word(log["data"].as_str().unwrap_or_default());
            total = amount
                .and_then(|a| total.checked_add(a))
                .ok_or("that burn is too large to count.")?;
        }
    }
    if total == 0 {
        return Err("that transaction burned none of the token.");
    }
    let from = receipt["from"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    Ok((from, total))
}

/// The call the site's burn button makes: `transfer(dead, amount)`, the edition's tag after the arguments.
pub fn burn_call(amount: u128, book: &str, lang: &str) -> String {
    let tag: String = format!("{TAG}{book}/{lang}")
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("0x{TRANSFER_CALL}{:0>64}{amount:064x}{tag}", SINKS[1])
}

/// The edition a burn names, when the site's burn button made it.
pub fn tag(input: &str) -> Option<(String, String)> {
    let hex = input.strip_prefix("0x")?;
    if !hex.get(..8)?.eq_ignore_ascii_case(TRANSFER_CALL) {
        return None;
    }
    let rest = hex.get(8 + 128..)?;
    let bytes: Option<Vec<u8>> = (0..rest.len() / 2)
        .map(|i| u8::from_str_radix(rest.get(2 * i..2 * i + 2)?, 16).ok())
        .collect();
    let text = String::from_utf8(bytes?).ok()?;
    let (book, lang) = text.strip_prefix(TAG)?.split_once('/')?;
    Some((book.to_owned(), lang.to_owned()))
}

/// Whole tokens from the smallest units.
fn to_whole(raw: u128, decimals: u32) -> Option<u128> {
    raw.checked_div(10u128.checked_pow(decimals)?)
}

/// One JSON-RPC call to the chain.
async fn rpc(url: &str, method: &str, params: Value) -> Res<Value> {
    let headers = Headers::new();
    headers.set("content-type", "application/json")?;
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(JsValue::from_str(&body.to_string())));
    let mut res = Fetch::Request(Request::new_with_init(url, &init)?)
        .send()
        .await?;
    let answer: Value = res.json().await?;
    match answer.get("error") {
        Some(e) if !e.is_null() => Err(Fail::Broken(format!("{method}: {e}"))),
        _ => Ok(answer.get("result").cloned().unwrap_or(Value::Null)),
    }
}

async fn decimals(chain: &Chain) -> Res<u32> {
    let call = json!([{ "to": chain.token, "data": format!("0x{DECIMALS_CALL}") }, "latest"]);
    let d = rpc(&chain.rpc, "eth_call", call).await?;
    word(d.as_str().unwrap_or_default())
        .filter(|d| *d <= 36)
        .map(|d| d as u32)
        .ok_or_else(|| Fail::Broken(format!("decimals() answered {d}")))
}

/// Why an edition cannot be sponsored, if it cannot: it does not exist, or it has flown.
async fn closed(db: &D1Database, book: &str, lang: &str) -> Res<Option<Response>> {
    let stage = db::first_text(
        sql!(
            db,
            "SELECT stage FROM editions WHERE book_id = ? AND lang = ?",
            book,
            lang
        )?,
        "stage",
    )
    .await?;
    match stage.as_deref() {
        None => Ok(Some(respond(
            &json!({ "error": "no such book or language" }),
            404,
        )?)),
        Some("imago") => refuse("that edition has flown already. sponsor one still on its way."),
        Some(_) => Ok(None),
    }
}

/// What a wallet sends to sponsor an edition with `amount` whole tokens: the burn, tagged with the edition.
pub async fn call(
    db: &D1Database,
    chain: &Chain,
    book: &str,
    lang: &str,
    amount: &str,
) -> Res<Response> {
    if let Some(no) = closed(db, book, lang).await? {
        return Ok(no);
    }
    let Some(whole) = amount
        .trim()
        .parse::<u128>()
        .ok()
        .filter(|a| *a >= chain.min)
    else {
        return refuse(format!(
            "a sponsorship burns a whole number of tokens, at least {}.",
            chain.min
        ));
    };
    let Some(raw) = 10u128
        .checked_pow(decimals(chain).await?)
        .and_then(|unit| whole.checked_mul(unit))
    else {
        return refuse("that is more tokens than there can be.");
    };
    respond(
        &json!({ "to": chain.token, "data": burn_call(raw, book, lang), "chain": format!("0x{:x}", chain.id) }),
        200,
    )
}

/// A burn counted for an edition, once the chain shows it.
pub async fn claim(db: &D1Database, chain: &Chain, body: &Value) -> Res<Response> {
    let (book, lang) = (text_of(&body["book"]), text_of(&body["lang"]));
    let tx = text_of(&body["tx"]).trim().to_ascii_lowercase();
    if tx.len() != 66 || !tx.starts_with("0x") || !tx[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return refuse("a transaction hash is 0x and 64 hex digits.");
    }
    if let Some(no) = closed(db, &book, &lang).await? {
        return Ok(no);
    }
    let counted = db::first_text(
        sql!(
            db,
            "SELECT book_id || ' in ' || lang AS e FROM sponsorships WHERE tx = ?",
            &tx
        )?,
        "e",
    )
    .await?;
    if let Some(e) = counted {
        return refuse(format!("that burn sponsors {e} already."));
    }
    let receipt = rpc(&chain.rpc, "eth_getTransactionReceipt", json!([tx])).await?;
    let (sponsor, raw) = burned(&receipt, &chain.token).or_else(refuse)?;
    let sent = rpc(&chain.rpc, "eth_getTransactionByHash", json!([tx])).await?;
    if let Some((b, l)) = tag(sent["input"].as_str().unwrap_or_default())
        && (b != book || l != lang)
    {
        let clip = |s: &str| s.chars().take(40).collect::<String>();
        return refuse(format!(
            "that burn was made for {} in {}, not for this edition.",
            clip(&b),
            clip(&l)
        ));
    }
    let whole = to_whole(raw, decimals(chain).await?).unwrap_or(0);
    if whole < chain.min {
        return refuse(format!(
            "that burn was {whole} tokens; a sponsorship burns at least {}.",
            chain.min
        ));
    }
    let boost = i64::try_from(whole / chain.min)
        .unwrap_or(i64::MAX)
        .saturating_mul(BOOST)
        .min(1_000_000_000);
    let amount = i64::try_from(whole).unwrap_or(i64::MAX);
    let now = now_ms();
    let made = db::changes(sql!(
        db,
        "INSERT OR IGNORE INTO sponsorships (tx, book_id, lang, sponsor, amount, at) VALUES (?, ?, ?, ?, ?, ?)",
        &tx,
        &book,
        &lang,
        &sponsor,
        amount,
        now
    )?)
    .await?;
    if made == 0 {
        return refuse("that burn sponsors an edition already.");
    }
    db.batch(vec![
        sql!(
            db,
            "UPDATE editions SET priority = priority + ? WHERE book_id = ? AND lang = ?",
            boost,
            &book,
            &lang
        )?,
        sql!(
            db,
            "INSERT INTO events (at, kind, book_id, lang) VALUES (?, 'sponsored', ?, ?)",
            now,
            &book,
            &lang
        )?,
    ])
    .await?;
    respond(
        &json!({ "sponsored": true, "sponsor": sponsor, "amount": amount, "tx": tx }),
        200,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha3::{Digest, Keccak256};

    fn keccak(s: &str) -> String {
        Keccak256::digest(s.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    const TOKEN: &str = "0x5fbdb2315678afecb367f032d93f642f64180aa3";

    fn log(address: &str, to: &str, amount: u128) -> Value {
        json!({
            "address": address,
            "topics": [format!("0x{TRANSFER}"), format!("0x{:0>64}", "f39fd6e51aad88f6f4ce6ab8827279cfffb92266"), format!("0x{to:0>64}")],
            "data": format!("0x{amount:064x}"),
        })
    }

    fn receipt(logs: Vec<Value>) -> Value {
        json!({ "status": "0x1", "from": "0xF39Fd6e51aad88F6F4ce6aB8827279cffFb92266", "logs": logs })
    }

    #[test]
    fn the_constants_are_keccak() {
        assert_eq!(keccak("Transfer(address,address,uint256)"), TRANSFER);
        assert_eq!(keccak("transfer(address,uint256)")[..8], *TRANSFER_CALL);
        assert_eq!(keccak("decimals()")[..8], *DECIMALS_CALL);
    }

    #[test]
    fn a_burn_counts_what_reached_a_sink() {
        let r = receipt(vec![
            log(TOKEN, "dead", 7),
            log(&TOKEN.to_uppercase().replace("0X", "0x"), SINKS[0], 5),
            log(TOKEN, "1234", 1000), // a plain transfer
            log("0x0000000000000000000000000000000000000001", "dead", 1000), // another token
        ]);
        assert_eq!(
            burned(&r, TOKEN),
            Ok(("0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266".to_owned(), 12))
        );
    }

    #[test]
    fn what_is_not_a_burn_is_refused() {
        assert!(
            burned(&Value::Null, TOKEN)
                .unwrap_err()
                .contains("not on the chain")
        );
        let mut failed = receipt(vec![log(TOKEN, "dead", 7)]);
        failed["status"] = json!("0x0");
        assert!(burned(&failed, TOKEN).unwrap_err().contains("failed"));
        assert!(
            burned(&receipt(vec![log(TOKEN, "1234", 7)]), TOKEN)
                .unwrap_err()
                .contains("none")
        );
        let mut approval = log(TOKEN, "dead", 7);
        approval["topics"][0] = json!(format!("0x{}", keccak("Approval(address,address,uint256)")));
        assert!(burned(&receipt(vec![approval]), TOKEN).is_err());
        // a topic that only ends like the dead address is not it
        let mut dirty = log(TOKEN, "dead", 7);
        dirty["topics"][2] = json!(format!("0x1{:0>63}", "dead"));
        assert!(burned(&receipt(vec![dirty]), TOKEN).is_err());
        let huge = receipt(vec![log(TOKEN, "dead", u128::MAX), log(TOKEN, "dead", 1)]);
        assert!(burned(&huge, TOKEN).unwrap_err().contains("too large"));
    }

    #[test]
    fn the_burn_call_carries_its_edition() {
        let data = burn_call(1_000_000_000_000_000_000, "metamorphosis", "id");
        assert!(data.starts_with(&format!("0x{TRANSFER_CALL}{:0>64}", "dead")));
        assert_eq!(
            &data[74..138],
            format!("{:064x}", 1_000_000_000_000_000_000u128)
        );
        assert_eq!(
            tag(&data),
            Some(("metamorphosis".to_owned(), "id".to_owned()))
        );
        // a transfer without a tag, or with someone else's bytes after it, names nothing
        assert_eq!(tag(&data[..138]), None);
        assert_eq!(tag(&format!("{}{}", &data[..138], "00ff")), None);
        assert_eq!(tag(&data.replace("a9059cbb", "23b872dd")), None);
    }

    #[test]
    fn words_and_whole_tokens() {
        assert_eq!(word("0x"), None);
        assert_eq!(word("0x00"), Some(0));
        assert_eq!(word(&format!("0x{:064x}", 18)), Some(18));
        assert_eq!(word("0x+f"), None);
        assert_eq!(word(&format!("0x1{}", "0".repeat(32))), None);
        assert_eq!(to_whole(2_500_000_000_000_000_000, 18), Some(2));
        assert_eq!(to_whole(5, 0), Some(5));
        assert_eq!(to_whole(5, 39), None);
    }
}
