//! A thin layer over D1: values to bind, and rows read back either as JSON objects (passed through to the API as
//! they are) or as typed records (where the code reasons about them).

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use worker::wasm_bindgen::JsValue;
use worker::{D1PreparedStatement, D1Result};

/// A row as D1 returns it, column order kept.
pub type Row = Map<String, Value>;

/// One value bound into a statement. Integers travel as JavaScript numbers: a BigInt would not compare equal to the
/// numbers SQLite stores.
pub enum Arg {
    Text(String),
    Num(f64),
    Null,
}

impl From<&str> for Arg {
    fn from(s: &str) -> Self {
        Arg::Text(s.to_owned())
    }
}

impl From<&String> for Arg {
    fn from(s: &String) -> Self {
        Arg::Text(s.clone())
    }
}

impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Text(s)
    }
}

impl From<i64> for Arg {
    fn from(n: i64) -> Self {
        Arg::Num(n as f64)
    }
}

impl From<f64> for Arg {
    fn from(n: f64) -> Self {
        Arg::Num(n)
    }
}

impl From<Option<&str>> for Arg {
    fn from(s: Option<&str>) -> Self {
        s.map_or(Arg::Null, Arg::from)
    }
}

impl From<Option<i64>> for Arg {
    fn from(n: Option<i64>) -> Self {
        n.map_or(Arg::Null, Arg::from)
    }
}

/// A value straight from a request body, bound the way the JavaScript client library would bind it.
impl From<&Value> for Arg {
    fn from(v: &Value) -> Self {
        match v {
            Value::Null => Arg::Null,
            Value::String(s) => Arg::Text(s.clone()),
            Value::Number(n) => n.as_f64().map_or(Arg::Null, Arg::Num),
            Value::Bool(b) => Arg::Num(if *b { 1.0 } else { 0.0 }),
            other => Arg::Text(other.to_string()),
        }
    }
}

pub fn js(arg: Arg) -> JsValue {
    match arg {
        Arg::Text(s) => JsValue::from_str(&s),
        Arg::Num(n) => JsValue::from_f64(n),
        Arg::Null => JsValue::NULL,
    }
}

/// `sql!(db, "SELECT ... WHERE id = ?", id)`: a prepared statement with its values bound.
macro_rules! sql {
    ($db:expr, $query:expr $(, $arg:expr)* $(,)?) => {
        $db.prepare($query).bind(&[$($crate::db::js($crate::db::Arg::from($arg))),*])
    };
}
pub(crate) use sql;

pub async fn first<T: DeserializeOwned>(
    statement: D1PreparedStatement,
) -> worker::Result<Option<T>> {
    statement.first(None).await
}

/// One column of the first row; `None` when there is no row or the value is NULL.
pub async fn first_text(
    statement: D1PreparedStatement,
    column: &str,
) -> worker::Result<Option<String>> {
    statement.first(Some(column)).await
}

pub async fn first_num(
    statement: D1PreparedStatement,
    column: &str,
) -> worker::Result<Option<f64>> {
    statement.first(Some(column)).await
}

pub async fn all<T: DeserializeOwned>(statement: D1PreparedStatement) -> worker::Result<Vec<T>> {
    statement.all().await?.results()
}

/// How many rows a write changed.
pub async fn changes(statement: D1PreparedStatement) -> worker::Result<usize> {
    Ok(statement
        .run()
        .await?
        .meta()?
        .and_then(|m| m.changes)
        .unwrap_or(0))
}

/// The first row of one result in a batch.
pub fn one<T: DeserializeOwned>(result: &D1Result) -> worker::Result<Option<T>> {
    Ok(result.results()?.into_iter().next())
}

pub fn now_ms() -> i64 {
    worker::Date::now().as_millis() as i64
}
