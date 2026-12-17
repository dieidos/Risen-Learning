//! The Python face of the one analyser. Text in, text out: the structure crosses as JSON,
//! a refusal as `ValueError` whose argument is the refusal as JSON (`code`, `line`, `column`,
//! `message`). `risen_learning.dieidos` turns it into `dd.Refused`.

use lang::{parse, rules, write, Block, Form, Refused};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn refused(r: Refused) -> PyErr {
    PyValueError::new_err(serde_json::to_string(&r).unwrap_or_else(|_| r.to_string()))
}

fn form(f: &str) -> PyResult<Form> {
    match f {
        "glyph" => Ok(Form::Glyph),
        "keyboard" => Ok(Form::Keyboard),
        _ => Err(PyValueError::new_err("form is \"glyph\" or \"keyboard\"")),
    }
}

fn block(json: &str) -> PyResult<Block> {
    serde_json::from_str(json).map_err(|e| PyValueError::new_err(format!("not a block: {e}")))
}

/// Lines → the block, as JSON.
#[pyfunction]
fn parse_json(text: &str) -> PyResult<String> {
    let b = parse(text).map_err(refused)?;
    Ok(serde_json::to_string(&b).expect("a block serialises"))
}

/// Lines, judged as a guardian judges them (nothing local).
#[pyfunction]
fn judge_json(text: &str) -> PyResult<String> {
    let b = rules::judge(text).map_err(refused)?;
    Ok(serde_json::to_string(&b).expect("a block serialises"))
}

/// The block (JSON) → canonical lines.
#[pyfunction]
#[pyo3(signature = (block_json, form_ = "glyph"))]
fn write_lines(block_json: &str, form_: &str) -> PyResult<String> {
    Ok(write(&block(block_json)?, form(form_)?))
}

/// The block (JSON) in the public register.
#[pyfunction]
fn to_public(block_json: &str) -> PyResult<String> {
    Ok(serde_json::to_string(&rules::to_public(&block(block_json)?)).expect("a block serialises"))
}

/// A named request's lines (`$param` where an identifier stands), judged: `{"params", "acts"}`.
#[pyfunction]
fn template_json(text: &str) -> PyResult<String> {
    let t = lang::template::template(text).map_err(refused)?;
    Ok(serde_json::json!({"params": t.params, "acts": t.acts}).to_string())
}

/// A call of a named request: its lines with the arguments set, judged — the block, as JSON.
#[pyfunction]
fn instantiate_json(text: &str, args_json: &str) -> PyResult<String> {
    let t = lang::template::template(text).map_err(refused)?;
    let args = serde_json::from_str(args_json).map_err(|e| PyValueError::new_err(format!("arguments: {e}")))?;
    let b = lang::template::instantiate(&t, &args).map_err(refused)?;
    Ok(json_of(&b))
}

/// A receipt's facts (contract `receipt-facts.schema.json`) → `{"block", "verified"}`.
#[pyfunction]
#[pyo3(signature = (facts_json, keeper = "cœur", cabinet = None))]
fn facts_json(facts_json: &str, keeper: &str, cabinet: Option<String>) -> PyResult<String> {
    let doc = serde_json::from_str(facts_json).map_err(|e| PyValueError::new_err(format!("facts: {e}")))?;
    let ctx = lang::facts::Context { keeper: keeper.to_string(), cabinet };
    let d = lang::facts::from_json(&doc, &ctx).map_err(refused)?;
    Ok(serde_json::json!({"block": d.block, "verified": d.verified}).to_string())
}

/// Lot 3 — each line's verdict (D / P / R / A, the named refusals), as JSON.
#[pyfunction]
fn check_json(text: &str) -> String {
    lang::api::check(text).to_string()
}

/// Lot 3 — the 144 constructions of D.6 a text employs, and those it does not.
#[pyfunction]
fn coverage_json(text: &str) -> String {
    lang::api::coverage(text).to_string()
}

/// Lot 6 — the block (JSON) → the rows' fields remitted to the guardian (never written here).
#[pyfunction]
fn remit_json(block_json: &str) -> PyResult<String> {
    Ok(lang::api::remit(&block(block_json)?).to_string())
}

/// Lot 8 — a request's first line → the guardian's question (`relation()`, `"v": 1`).
#[pyfunction]
fn question_json(text: &str) -> PyResult<String> {
    Ok(lang::api::question(text).map_err(refused)?.to_string())
}

/// Lot 4 — a request answered offline on a journal's lines, at point `at` (all when None).
#[pyfunction]
#[pyo3(signature = (journal, request, at = None))]
fn ask_json(journal: &str, request: &str, at: Option<usize>) -> PyResult<String> {
    Ok(json_of(&lang::api::ask(journal, request, at).map_err(refused)?))
}

fn json_of(b: &Block) -> String {
    serde_json::to_string(b).expect("a block serialises")
}

#[pymodule]
fn dieidos(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(template_json, m)?)?;
    m.add_function(wrap_pyfunction!(instantiate_json, m)?)?;
    m.add_function(wrap_pyfunction!(facts_json, m)?)?;
    m.add_function(wrap_pyfunction!(parse_json, m)?)?;
    m.add_function(wrap_pyfunction!(judge_json, m)?)?;
    m.add_function(wrap_pyfunction!(write_lines, m)?)?;
    m.add_function(wrap_pyfunction!(to_public, m)?)?;
    m.add_function(wrap_pyfunction!(check_json, m)?)?;
    m.add_function(wrap_pyfunction!(coverage_json, m)?)?;
    m.add_function(wrap_pyfunction!(remit_json, m)?)?;
    m.add_function(wrap_pyfunction!(question_json, m)?)?;
    m.add_function(wrap_pyfunction!(ask_json, m)?)?;
    m.add("REFUSALS", rules::REFUSALS.to_vec())?;
    Ok(())
}
