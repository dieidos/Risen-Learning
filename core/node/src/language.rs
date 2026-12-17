//! The JavaScript face of the one analyser for the Node SDK. Text in,
//! text out, as in Python: the structure crosses as JSON, a refusal as an `Error` whose message
//! is the refusal as JSON (`code`, `line`, `column`, `message`).

use lang::{parse, rules, write, Block, Form, Refused};
use napi::Error as JsError;
use napi_derive::napi;

fn refused(r: Refused) -> JsError {
    JsError::from_reason(&serde_json::to_string(&r).unwrap_or_else(|_| r.to_string()))
}

fn block(json: &str) -> Result<Block, JsError> {
    serde_json::from_str(json).map_err(|e| JsError::from_reason(&format!("not a block: {e}")))
}

fn json(b: &Block) -> String {
    serde_json::to_string(b).expect("a block serialises")
}

#[napi(js_name = "parse_json")]
pub fn parse_json(text: String) -> Result<String, JsError> {
    let text = text.as_str();
    parse(text).map(|b| json(&b)).map_err(refused)
}

#[napi(js_name = "write_lines")]
pub fn write_lines(block_json: String, form: String) -> Result<String, JsError> {
    let block_json = block_json.as_str();
    let form = form.as_str();
    let f = match form {
        "keyboard" => Form::Keyboard,
        "glyph" => Form::Glyph,
        _ => return Err(JsError::from_reason("form is \"glyph\" or \"keyboard\"")),
    };
    Ok(write(&block(block_json)?, f))
}

#[napi(js_name = "to_public")]
pub fn to_public(block_json: String) -> Result<String, JsError> {
    let block_json = block_json.as_str();
    Ok(json(&rules::to_public(&block(block_json)?)))
}

/// A receipt's facts (contract `receipt-facts.schema.json`) → `{"block", "verified"}`.
#[napi(js_name = "facts_json")]
pub fn facts_json(facts: String, keeper: String) -> Result<String, JsError> {
    let facts = facts.as_str();
    let keeper = keeper.as_str();
    let doc =
        serde_json::from_str(facts).map_err(|e| JsError::from_reason(&format!("facts: {e}")))?;
    let ctx = lang::facts::Context {
        keeper: keeper.to_string(),
        cabinet: None,
    };
    let d = lang::facts::from_json(&doc, &ctx).map_err(refused)?;
    Ok(serde_json::json!({"block": d.block, "verified": d.verified}).to_string())
}
