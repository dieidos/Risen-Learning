//! The Python face of the core: text in, text out. A refusal is a `ValueError` whose message is the refusal's name.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use rl_core::map::Facts;
use rl_core::{Context, Refused, Salt, State, Tree};

fn refused(r: Refused) -> PyErr {
    PyValueError::new_err(r.name())
}

/// The salted fingerprint of a value tree (JSON): 32 hex digits.
#[pyfunction]
fn fingerprint(salt_hex: &str, tree_json: &str) -> PyResult<String> {
    rl_core::fingerprint_json(salt_hex, tree_json).map_err(refused)
}

/// The shape of a value tree (JSON).
#[pyfunction]
fn shape(tree_json: &str) -> PyResult<String> {
    rl_core::shape_json(tree_json).map_err(refused)
}

fn selection_of(selection_json: Option<&str>) -> Result<rl_core::map::Selection, Refused> {
    selection_json.map(rl_core::map::Selection::from_json).transpose().map(Option::unwrap_or_default)
}

fn known_facts(known_json: Option<&str>) -> Result<Facts, Refused> {
    known_json.map(Facts::from_json).transpose().map(Option::unwrap_or_default)
}

/// The Map's structure in Dieidos lines, judged by the Language's analyser; refused (`MAP_MALFORMED`) if any is refused.
#[pyfunction]
fn lines(facts_json: &str) -> PyResult<String> {
    rl_core::judged_lines(&Facts::from_json(facts_json).map_err(refused)?).map_err(refused)
}

/// The committed Map's lines in their file, `.risen-learning/map.aimer`.
#[pyfunction]
fn map_file<'py>(py: Python<'py>, facts_json: &str) -> PyResult<Bound<'py, PyBytes>> {
    let facts = Facts::from_json(facts_json).map_err(refused)?;
    Ok(PyBytes::new(py, &rl_core::map_file(&facts).map_err(refused)?))
}

/// why a committed Map's file is refused, or `None`.
#[pyfunction]
fn map_file_refusal(facts_json: &str, file: &[u8]) -> PyResult<Option<String>> {
    Ok(rl_core::map_file_refusal(&Facts::from_json(facts_json).map_err(refused)?, file))
}

/// What reaches `token` and what it reaches in a Map, through the graph run, as JSON:
/// `{"upstream": [...], "downstream": [...], "cycles": [[...]]}`, each in the Map's order.
#[pyfunction]
fn around(facts_json: &str, token: &str) -> PyResult<String> {
    let facts = Facts::from_json(facts_json).map_err(refused)?;
    let (up, down) = facts.around(token);
    Ok(serde_json::json!({"upstream": up, "downstream": down, "cycles": facts.ordered().cycles}).to_string())
}

/// The verdicts of the Language's analyser on some lines, as JSON: `[[line, level, [codes]], …]`.
#[pyfunction]
fn judge(text: &str) -> String {
    let verdicts: Vec<_> = rl_core::judge(text).into_iter().map(|(l, v, c)| (l, v.to_string(), c)).collect();
    serde_json::to_string(&verdicts).expect("verdicts serialise")
}

/// seal a held lane at rest: `key_hex` (32 bytes), `nonce` (12 random bytes), the lane's local place.
#[pyfunction]
fn seal_at_rest<'py>(py: Python<'py>, key_hex: &str, nonce: &[u8], place: &str, plain: &[u8]) -> PyResult<Bound<'py, PyBytes>> {
    let key = hex_key(key_hex)?;
    Ok(PyBytes::new(py, &rl_core::rest::seal_at_rest(&key, nonce, place, plain).map_err(refused)?))
}

/// open a held lane at rest; refused `REST_UNOPENED` for another key, place or byte.
#[pyfunction]
fn open_at_rest<'py>(py: Python<'py>, key_hex: &str, place: &str, sealed: &[u8]) -> PyResult<Bound<'py, PyBytes>> {
    let key = hex_key(key_hex)?;
    Ok(PyBytes::new(py, &rl_core::rest::open_at_rest(&key, place, sealed).map_err(refused)?))
}

/// a held path's file name (32 hex), under the name's sub-key of `key_hex`.
#[pyfunction]
fn lane_name(key_hex: &str, url: &str, session: &str, token: &str, idea: &str) -> PyResult<String> {
    rl_core::rest::lane_name(&hex_key(key_hex)?, url, session, token, idea).map_err(refused)
}

/// -, C2 (P3) — a school's signed lesson checked before it is kept, by the core's one implementation:
/// its shape, its rank, its Ed25519 signature under `keys` (`[(kid, 64 hex)]`); its binding back (32 bytes). Internal:
/// `held_lanes` passes the pinned list ([`school_lesson_keys`]), a test its own, in the process only.
#[pyfunction]
fn verified_lesson<'py>(py: Python<'py>, lesson: &[u8], rank: u64, keys: Vec<(u8, String)>) -> PyResult<Bound<'py, PyBytes>> {
    let keys = keys
        .iter()
        .map(|(kid, key)| Ok((*kid, hex_key(key)?.try_into().expect("32 bytes"))))
        .collect::<PyResult<Vec<(u8, [u8; 32])>>>()
        .map_err(|_| refused(Refused::SchoolKeyUnknown))?;
    Ok(PyBytes::new(py, &rl_core::rest::verified_lesson(lesson, rank, &keys).map_err(refused)?))
}

/// The public keys the core pins for a school's lessons (`[(kid, 64 hex)]`): the only list `held_lanes` reads.
#[pyfunction]
fn school_lesson_keys() -> Vec<(u8, String)> {
    rl_core::rest::SCHOOL_LESSON_KEYS
        .iter()
        .map(|(kid, key)| (*kid, key.iter().map(|b| format!("{b:02x}")).collect()))
        .collect()
}

fn hex_key(key_hex: &str) -> PyResult<Vec<u8>> {
    if key_hex.len() != 64 || !key_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(refused(Refused::RestKeyMalformed));
    }
    Ok((0..32).map(|i| u8::from_str_radix(&key_hex[2 * i..2 * i + 2], 16).expect("hex checked")).collect())
}

/// Held while the Map is written, in the three languages; the system releases it with the process.
#[pyclass(unsendable)]
struct SaveLock(Option<rl_core::lock::SaveLock>);

#[pymethods]
impl SaveLock {
    /// False on a disk without locks: nothing keeps another save away.
    #[getter]
    fn held(&self) -> bool {
        self.0.as_ref().is_some_and(rl_core::lock::SaveLock::held)
    }

    fn release(&mut self) {
        self.0 = None;
    }
}

/// The lock at `path`, or `None` when another process still holds it after `wait_ms`.
#[pyfunction]
fn take_lock(py: Python<'_>, path: std::path::PathBuf, wait_ms: u64) -> PyResult<Option<SaveLock>> {
    let taken = py.detach(|| rl_core::lock::take(&path, std::time::Duration::from_millis(wait_ms)))?;
    Ok(taken.map(|lock| SaveLock(Some(lock))))
}

/// The committed Map's facts joined with a run's: what the next committed Map holds.
#[pyfunction]
fn merged(known_json: &str, newer_json: &str) -> PyResult<String> {
    let known = Facts::from_json(known_json).map_err(refused)?;
    Ok(known.merged(&Facts::from_json(newer_json).map_err(refused)?).to_json())
}

/// The files a SCIP index speaks of, as JSON: what to read before `Ledger.read_code`.
#[pyfunction]
fn code_files(index: &[u8]) -> PyResult<String> {
    Ok(serde_json::to_string(&rl_core::code::files(index).map_err(refused)?).expect("paths serialise"))
}

/// The doors a SCIP index proposes, as JSON `[[key, why], …]`; `source_json` is its texts and spans.
#[pyfunction]
fn proposed_doors(index: &[u8], source_json: &str) -> PyResult<String> {
    let source = rl_core::code::Source::from_json(source_json).map_err(refused)?;
    Ok(serde_json::to_string(&rl_core::code::proposed(index, &source).map_err(refused)?).expect("keys serialise"))
}

/// A held trail's table, read here from its `.aimer` bytes, as JSON `[{"rank", "outcome", "confidence"}]` (question 19).
#[pyfunction]
fn trail_table(aimer: &[u8]) -> PyResult<String> {
    rl_core::trace::table_json(aimer).map_err(PyValueError::new_err)
}

/// The ledger of passages of one run.
#[pyclass]
struct Ledger(rl_core::Ledger);

#[pymethods]
impl Ledger {
    #[new]
    fn new(salt_hex: &str) -> PyResult<Ledger> {
        Ok(Ledger(rl_core::Ledger::new(Salt::from_hex(salt_hex).map_err(refused)?)))
    }

    /// A ledger written by `to_json`, read back under the same salt: the last run's trials.
    #[staticmethod]
    fn from_json(salt_hex: &str, text: &str) -> PyResult<Ledger> {
        Ok(Ledger(rl_core::Ledger::from_json(Salt::from_hex(salt_hex).map_err(refused)?, text).map_err(refused)?))
    }

    /// The opaque token of an Idea, from its key.
    fn idea(&self, key: &str) -> String {
        self.0.idea(key)
    }

    /// A call starts. `context_json`: an object with any of who, trial, revision, change, parent. Returns the id.
    fn enter(&mut self, key: &str, input_json: &str, context_json: &str) -> PyResult<u64> {
        let input = Tree::from_json(input_json).map_err(refused)?;
        let context = Context::from_json(context_json).map_err(refused)?;
        self.0.enter(key, &input, context).map_err(refused)
    }

    /// A call ends: `state` is done, failed or cancelled; `output_json` what it returned or raised, if anything.
    #[pyo3(signature = (id, state, output_json = None))]
    fn leave(&mut self, id: u64, state: &str, output_json: Option<&str>) -> PyResult<()> {
        let state = State::from_name(state).ok_or_else(|| refused(Refused::PassageState))?;
        let output = output_json.map(Tree::from_json).transpose().map_err(refused)?;
        self.0.leave(id, state, output.as_ref()).map_err(refused)
    }

    /// A function without a probe ran while this passage was the innermost probe running.
    fn observe(&mut self, id: u64, key: &str) -> PyResult<()> {
        self.0.observe(id, key).map_err(refused)
    }

    /// A call observed under this passage: `caller` (none: the probed function itself) called `callee`.
    #[pyo3(signature = (id, caller, callee))]
    fn observe_call(&mut self, id: u64, caller: Option<&str>, callee: &str) -> PyResult<()> {
        self.0.observe_call(id, caller, callee).map_err(refused)
    }

    /// The real call stack above a passage that has just started: its callers, the nearest first.
    fn climb(&mut self, id: u64, keys: Vec<String>) -> PyResult<()> {
        self.0.climb(id, &keys).map_err(refused)
    }

    /// The function makes the sign, from the inside of a passage still running: it asks to be run again.
    fn signal(&mut self, id: u64) -> PyResult<()> {
        self.0.signal(id).map_err(refused)
    }

    /// Marks a passage still running: `raised_hand` (and 's `trigger`, `effect`, `effect_permission`),
    /// about what `key` names.
    fn mark(&mut self, id: u64, mark: &str, key: &str) -> PyResult<()> {
        self.0.mark(id, mark, key).map_err(refused)
    }

    /// The point of the Choice a mark opens: what the door is read at.
    fn mark_point(&self, key: &str, about: &str) -> String {
        self.0.mark_point(key, about)
    }

    /// The points of the raised hands a committed Map knows, as JSON: where their precedents are read.
    #[pyo3(signature = (known_json = None))]
    fn hand_points(&self, known_json: Option<&str>) -> PyResult<String> {
        let known = known_facts(known_json).map_err(refused)?;
        Ok(serde_json::to_string(&self.0.hand_points(&known)).expect("points serialise"))
    }

    /// Where the function of an Idea lies in the code.
    fn place(&mut self, key: &str, place: &str) {
        self.0.place(key, place);
    }

    /// A door named from the code, read without running anything; whether the code read knows it.
    fn door(&mut self, key: &str) -> bool {
        self.0.door(key)
    }

    /// Reads a repository's SCIP index; `source_json` is its texts and spans. Returns each function's token and key, as
    /// JSON: for this screen only.
    fn read_code(&mut self, index: &[u8], source_json: &str) -> PyResult<String> {
        let source = rl_core::code::Source::from_json(source_json).map_err(refused)?;
        Ok(serde_json::to_string(&self.0.read_code(index, &source).map_err(refused)?).expect("names serialise"))
    }

    /// The next committed Map: the known facts joined with this run's, renamed Ideas under their new name.
    #[pyo3(signature = (known_json = None, revision = None))]
    fn committed_json(&self, known_json: Option<&str>, revision: Option<&str>) -> PyResult<String> {
        Ok(self.0.committed(&known_facts(known_json).map_err(refused)?, revision).map_err(refused)?.to_json())
    }

    /// The token of a caller's code, as the Map keeps it.
    fn who(&self, code: &str) -> String {
        self.0.who(code)
    }

    /// The point of a « first caller » Choice: what a held function (`use_choice(fn)`) reads at the door.
    fn caller_point(&self, key: &str, who: &str) -> String {
        self.0.caller_point(key, who)
    }

    /// The facts of this run, as the JSON a Map is committed in; of some trials only with `selection_json`.
    #[pyo3(signature = (revision = None, selection_json = None))]
    fn facts_json(&self, revision: Option<&str>, selection_json: Option<&str>) -> PyResult<String> {
        let selection = selection_of(selection_json).map_err(refused)?;
        Ok(self.0.facts_of(revision, &selection).to_json())
    }

    /// The Choices this run opens against the committed Map (its facts' JSON; none: nothing committed yet); of some
    /// trials only with `selection_json`.
    #[pyo3(signature = (known_json = None, revision = None, selection_json = None))]
    fn choices_json(&self, known_json: Option<&str>, revision: Option<&str>, selection_json: Option<&str>) -> PyResult<String> {
        let known = known_facts(known_json).map_err(refused)?;
        let selection = selection_of(selection_json).map_err(refused)?;
        let choices: Vec<_> = self.0.choices_of(&known, revision, &selection).iter().map(|c| c.to_value()).collect();
        Ok(serde_json::Value::Array(choices).to_string())
    }

    /// The thread of a passage, by the fingerprints alone, as JSON.
    fn thread_json(&self, id: u64) -> PyResult<String> {
        Ok(self.0.thread(id).map_err(refused)?.to_string())
    }

    /// The passages, as JSON, in the order of entry.
    fn to_json(&self) -> String {
        self.0.to_json()
    }
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(fingerprint, m)?)?;
    m.add_function(wrap_pyfunction!(shape, m)?)?;
    m.add_function(wrap_pyfunction!(lines, m)?)?;
    m.add_function(wrap_pyfunction!(take_lock, m)?)?;
    m.add_function(wrap_pyfunction!(map_file, m)?)?;
    m.add_function(wrap_pyfunction!(map_file_refusal, m)?)?;
    m.add_function(wrap_pyfunction!(judge, m)?)?;
    m.add_function(wrap_pyfunction!(around, m)?)?;
    m.add_function(wrap_pyfunction!(merged, m)?)?;
    m.add_function(wrap_pyfunction!(seal_at_rest, m)?)?;
    m.add_function(wrap_pyfunction!(open_at_rest, m)?)?;
    m.add_function(wrap_pyfunction!(lane_name, m)?)?;
    m.add_function(wrap_pyfunction!(code_files, m)?)?;
    m.add_function(wrap_pyfunction!(proposed_doors, m)?)?;
    m.add_function(wrap_pyfunction!(trail_table, m)?)?;
    m.add_function(wrap_pyfunction!(verified_lesson, m)?)?; // -, C2
    m.add_function(wrap_pyfunction!(school_lesson_keys, m)?)?;
    m.add_function(wrap_pyfunction!(prepare, m)?)?;
    m.add_function(wrap_pyfunction!(reply, m)?)?;
    m.add_function(wrap_pyfunction!(git, m)?)?;
    m.add_function(wrap_pyfunction!(index_code, m)?)?;
    m.add_class::<Ledger>()?;
    Ok(())
}

#[pyfunction]
pub fn prepare(kind: &str, data: &str) -> Option<String> {
    rl_core::presentation::prepare(kind, data)
}

/// What git answers in a folder; None without git, or when it refuses.
#[pyfunction]
pub fn git(py: Python<'_>, args: Vec<String>, cwd: std::path::PathBuf) -> Option<Vec<u8>> {
    py.detach(|| rl_core::programs::git(&args.iter().map(String::as_str).collect::<Vec<_>>(), &cwd))
}

/// Writes `index.scip` at a code root of a project; None once written, else why it is not.
#[pyfunction]
pub fn index_code(py: Python<'_>, root: std::path::PathBuf, project: std::path::PathBuf, language: String) -> Option<String> {
    py.detach(|| rl_core::programs::index(&root, &project, &language, None)).err()
}

#[pyfunction]
pub fn reply(kind: &str, data: &str) -> Option<String> {
    rl_core::presentation::reply(kind, data)
}
