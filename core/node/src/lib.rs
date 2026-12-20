//! The JavaScript face of the core (Node-API): text in, text out. A refusal is an `Error` whose message is its name.

mod language;
use napi::bindgen_prelude::Buffer;
use napi::Error as JsError;
use napi_derive::napi;
use rl_core::map::Facts;
use rl_core::{Context, Refused, Salt, State, Tree};

fn refused(r: Refused) -> JsError {
    JsError::from_reason(r.name())
}

/// seal a held lane at rest: a 32-byte key, a 12-byte random nonce, the lane's local place.
#[napi(js_name = "sealAtRest")]
pub fn seal_at_rest(
    key: &[u8],
    nonce: &[u8],
    place: String,
    plain: &[u8],
) -> Result<napi::bindgen_prelude::Uint8Array, JsError> {
    let place = place.as_str();
    rl_core::rest::seal_at_rest(key, nonce, place, plain)
        .map(Into::into)
        .map_err(refused)
}

/// open a held lane at rest; refused `REST_UNOPENED` for another key, place or byte.
#[napi(js_name = "openAtRest")]
pub fn open_at_rest(
    key: &[u8],
    place: String,
    sealed: &[u8],
) -> Result<napi::bindgen_prelude::Uint8Array, JsError> {
    let place = place.as_str();
    rl_core::rest::open_at_rest(key, place, sealed)
        .map(Into::into)
        .map_err(refused)
}

/// a held path's file name (32 hex), under the name's sub-key.
#[napi(js_name = "laneName")]
pub fn lane_name(
    key: &[u8],
    url: String,
    session: String,
    token: String,
    idea: String,
) -> Result<String, JsError> {
    let url = url.as_str();
    let session = session.as_str();
    let token = token.as_str();
    let idea = idea.as_str();
    rl_core::rest::lane_name(key, url, session, token, idea).map_err(refused)
}

/// The salted fingerprint of a value tree (JSON): 32 hex digits.
#[napi]
pub fn fingerprint(salt_hex: String, tree_json: String) -> Result<String, JsError> {
    let salt_hex = salt_hex.as_str();
    let tree_json = tree_json.as_str();
    rl_core::fingerprint_json(salt_hex, tree_json).map_err(refused)
}

/// The shape of a value tree (JSON).
#[napi]
pub fn shape(tree_json: String) -> Result<String, JsError> {
    let tree_json = tree_json.as_str();
    rl_core::shape_json(tree_json).map_err(refused)
}

fn selection_of(selection_json: Option<&str>) -> Result<rl_core::map::Selection, Refused> {
    selection_json
        .map(rl_core::map::Selection::from_json)
        .transpose()
        .map(Option::unwrap_or_default)
}

fn known_facts(known_json: Option<&str>) -> Result<Facts, Refused> {
    known_json
        .map(Facts::from_json)
        .transpose()
        .map(Option::unwrap_or_default)
}

/// The Map's structure in Dieidos lines, judged by the Language's analyser; refused (`MAP_MALFORMED`) if any is refused.
#[napi]
pub fn lines(facts_json: String) -> Result<String, JsError> {
    let facts_json = facts_json.as_str();
    rl_core::judged_lines(&Facts::from_json(facts_json).map_err(refused)?).map_err(refused)
}

/// The committed Map's lines in their file, `.risen-learning/map.aimer`.
#[napi(js_name = "mapFile")]
pub fn map_file(facts_json: String) -> Result<napi::bindgen_prelude::Uint8Array, JsError> {
    let facts = Facts::from_json(&facts_json).map_err(refused)?;
    rl_core::map_file(&facts).map(Into::into).map_err(refused)
}

/// why a committed Map's file is refused, or `null`.
#[napi(js_name = "mapFileRefusal")]
pub fn map_file_refusal(facts_json: String, file: &[u8]) -> Result<Option<String>, JsError> {
    Ok(rl_core::map_file_refusal(&Facts::from_json(&facts_json).map_err(refused)?, file))
}

/// What reaches `token` and what it reaches in a Map, through the graph run, as JSON:
/// `{"upstream": [...], "downstream": [...], "cycles": [[...]]}`, each in the Map's order.
#[napi]
pub fn around(facts_json: String, token: String) -> Result<String, JsError> {
    let facts_json = facts_json.as_str();
    let token = token.as_str();
    let facts = Facts::from_json(facts_json).map_err(refused)?;
    let (up, down) = facts.around(token);
    Ok(
        serde_json::json!({"upstream": up, "downstream": down, "cycles": facts.ordered().cycles})
            .to_string(),
    )
}

/// The verdicts of the Language's analyser on some lines, as JSON: `[[line, level, [codes]], …]`.
#[napi]
pub fn judge(text: String) -> String {
    let text = text.as_str();
    let verdicts: Vec<_> = rl_core::judge(text)
        .into_iter()
        .map(|(l, v, c)| (l, v.to_string(), c))
        .collect();
    serde_json::to_string(&verdicts).expect("verdicts serialise")
}

/// Held while the Map is written; the system releases it with the process.
#[napi]
pub struct SaveLock(Option<rl_core::lock::SaveLock>);

#[napi]
impl SaveLock {
    /// False on a disk without locks: nothing keeps another save away.
    #[napi(getter)]
    pub fn held(&self) -> bool {
        self.0.as_ref().is_some_and(rl_core::lock::SaveLock::held)
    }

    #[napi]
    pub fn release(&mut self) {
        self.0 = None;
    }
}

/// The lock at `path`, or null when another process still holds it after `waitMs`; the system releases it with the process.
#[napi(js_name = "takeLock")]
pub fn take_lock(path: String, wait_ms: u32) -> Result<Option<SaveLock>, JsError> {
    let taken = rl_core::lock::take(path.as_ref(), std::time::Duration::from_millis(wait_ms.into()));
    Ok(taken.map_err(|e| JsError::from_reason(e.to_string()))?.map(|lock| SaveLock(Some(lock))))
}

/// The committed Map's facts joined with a run's: what the next committed Map holds.
#[napi]
pub fn merged(known_json: String, newer_json: String) -> Result<String, JsError> {
    let known_json = known_json.as_str();
    let newer_json = newer_json.as_str();
    let known = Facts::from_json(known_json).map_err(refused)?;
    Ok(known
        .merged(&Facts::from_json(newer_json).map_err(refused)?)
        .to_json())
}

/// The files a SCIP index speaks of, as JSON: what to read before `Ledger.readCode`.
#[napi(js_name = "codeFiles")]
pub fn code_files(index: &[u8]) -> Result<String, JsError> {
    Ok(
        serde_json::to_string(&rl_core::code::files(index).map_err(refused)?)
            .expect("paths serialise"),
    )
}

/// The doors a SCIP index proposes, as JSON `[[key, why], …]`; `source_json` is its texts and spans.
#[napi(js_name = "proposedDoors")]
pub fn proposed_doors(index: &[u8], source_json: String) -> Result<String, JsError> {
    let source_json = source_json.as_str();
    let source = rl_core::code::Source::from_json(source_json).map_err(refused)?;
    Ok(
        serde_json::to_string(&rl_core::code::proposed(index, &source).map_err(refused)?)
            .expect("keys serialise"),
    )
}

/// A held trail's table, read here from its `.aimer` bytes, as JSON `[{"rank", "outcome", "confidence"}]` (question 19).
#[napi(js_name = "trailTable")]
pub fn trail_table(aimer: &[u8]) -> Result<String, JsError> {
    rl_core::trace::table_json(aimer).map_err(|e| JsError::from_reason(&e))
}

/// The ledger of passages of one run.
#[napi]
pub struct Ledger(rl_core::Ledger);

#[napi]
impl Ledger {
    #[napi(constructor)]
    pub fn new(salt_hex: String) -> Result<Ledger, JsError> {
        let salt_hex = salt_hex.as_str();
        Ok(Ledger(rl_core::Ledger::new(
            Salt::from_hex(salt_hex).map_err(refused)?,
        )))
    }

    /// A ledger written by `toJson`, read back under the same salt: the last run's trials.
    #[napi(factory, js_name = "fromJson")]
    pub fn from_json(salt_hex: String, text: String) -> Result<Ledger, JsError> {
        let salt = Salt::from_hex(&salt_hex).map_err(refused)?;
        Ok(Ledger(rl_core::Ledger::from_json(salt, &text).map_err(refused)?))
    }

    /// The opaque token of an Idea, from its key.
    #[napi]
    pub fn idea(&self, key: String) -> String {
        let key = key.as_str();
        self.0.idea(key)
    }

    /// A call starts. `context_json`: an object with any of who, trial, revision, change, parent. Returns the id.
    #[napi]
    pub fn enter(
        &mut self,
        key: String,
        input_json: String,
        context_json: String,
    ) -> Result<u32, JsError> {
        let key = key.as_str();
        let input_json = input_json.as_str();
        let context_json = context_json.as_str();
        let input = Tree::from_json(input_json).map_err(refused)?;
        let context = Context::from_json(context_json).map_err(refused)?;
        Ok(self.0.enter(key, &input, context).map_err(refused)? as u32)
    }

    /// A call ends: `state` is done, failed or cancelled; `output_json` what it returned or raised, if anything.
    #[napi]
    pub fn leave(
        &mut self,
        id: u32,
        state: String,
        output_json: Option<String>,
    ) -> Result<(), JsError> {
        let state = state.as_str();
        let state = State::from_name(state).ok_or_else(|| refused(Refused::PassageState))?;
        let output = output_json
            .as_deref()
            .map(Tree::from_json)
            .transpose()
            .map_err(refused)?;
        self.0
            .leave(u64::from(id), state, output.as_ref())
            .map_err(refused)
    }

    /// A function without a probe ran while this passage was the innermost probe running.
    #[napi]
    pub fn observe(&mut self, id: u32, key: String) -> Result<(), JsError> {
        let key = key.as_str();
        self.0.observe(u64::from(id), key).map_err(refused)
    }

    /// A call observed under this passage: `caller` (none: the probed function itself) called `callee`.
    #[napi]
    pub fn observe_call(
        &mut self,
        id: u32,
        caller: Option<String>,
        callee: String,
    ) -> Result<(), JsError> {
        let callee = callee.as_str();
        self.0
            .observe_call(u64::from(id), caller.as_deref(), callee)
            .map_err(refused)
    }

    /// The real call stack above a passage that has just started: its callers, the nearest first.
    #[napi]
    pub fn climb(&mut self, id: u32, keys: Vec<String>) -> Result<(), JsError> {
        self.0.climb(u64::from(id), &keys).map_err(refused)
    }

    /// The function makes the sign, from the inside of a passage still running: it asks to be run again.
    #[napi]
    pub fn signal(&mut self, id: u32) -> Result<(), JsError> {
        self.0.signal(u64::from(id)).map_err(refused)
    }

    /// Marks a passage still running with `raised_hand`,
    /// about what `key` names.
    #[napi]
    pub fn mark(&mut self, id: u32, mark: String, key: String) -> Result<(), JsError> {
        let mark = mark.as_str();
        let key = key.as_str();
        self.0.mark(u64::from(id), mark, key).map_err(refused)
    }

    /// The point of the Choice a mark opens: what the door is read at.
    #[napi(js_name = "markPoint")]
    pub fn mark_point(&self, key: String, about: String) -> String {
        let key = key.as_str();
        let about = about.as_str();
        self.0.mark_point(key, about)
    }

    /// The points of the raised hands a committed Map knows, as JSON: where their precedents are read.
    #[napi(js_name = "handPoints")]
    pub fn hand_points(&self, known_json: Option<String>) -> Result<String, JsError> {
        let known = known_facts(known_json.as_deref()).map_err(refused)?;
        Ok(serde_json::to_string(&self.0.hand_points(&known)).expect("points serialise"))
    }

    /// Where the function of an Idea lies in the code.
    #[napi]
    pub fn place(&mut self, key: String, place: String) {
        let key = key.as_str();
        let place = place.as_str();
        self.0.place(key, place);
    }

    /// A door named from the code, read without running anything; whether the code read knows it.
    #[napi]
    pub fn door(&mut self, key: String) -> bool {
        let key = key.as_str();
        self.0.door(key)
    }

    /// Reads a repository's SCIP index; `source_json` is its texts and spans. Returns each function's token and key, as
    /// JSON: for this screen only.
    #[napi(js_name = "readCode")]
    pub fn read_code(&mut self, index: &[u8], source_json: String) -> Result<String, JsError> {
        let source_json = source_json.as_str();
        let source = rl_core::code::Source::from_json(source_json).map_err(refused)?;
        Ok(
            serde_json::to_string(&self.0.read_code(index, &source).map_err(refused)?)
                .expect("names serialise"),
        )
    }

    /// The next committed Map: the known facts joined with this run's, renamed Ideas under their new name.
    #[napi(js_name = "committedJson")]
    pub fn committed_json(
        &self,
        known_json: Option<String>,
        revision: Option<String>,
    ) -> Result<String, JsError> {
        Ok(self
            .0
            .committed(
                &known_facts(known_json.as_deref()).map_err(refused)?,
                revision.as_deref(),
            )
            .map_err(refused)?
            .to_json())
    }

    /// The token of a caller's code, as the Map keeps it.
    #[napi]
    pub fn who(&self, code: String) -> String {
        let code = code.as_str();
        self.0.who(code)
    }

    /// The point of a « first caller » Choice: what a held function (`use_choice(fn)`) reads at the door.
    #[napi(js_name = "callerPoint")]
    pub fn caller_point(&self, key: String, who: String) -> String {
        let key = key.as_str();
        let who = who.as_str();
        self.0.caller_point(key, who)
    }

    /// The facts of this run, as the JSON a Map is committed in; of some trials only with `selection_json`.
    #[napi(js_name = "factsJson")]
    pub fn facts_json(
        &self,
        revision: Option<String>,
        selection_json: Option<String>,
    ) -> Result<String, JsError> {
        let selection = selection_of(selection_json.as_deref()).map_err(refused)?;
        Ok(self.0.facts_of(revision.as_deref(), &selection).to_json())
    }

    /// The Choices this run opens against the committed Map (its facts' JSON; none: nothing committed yet); of some
    /// trials only with `selection_json`.
    #[napi(js_name = "choicesJson")]
    pub fn choices_json(
        &self,
        known_json: Option<String>,
        revision: Option<String>,
        selection_json: Option<String>,
    ) -> Result<String, JsError> {
        let known = known_facts(known_json.as_deref()).map_err(refused)?;
        let selection = selection_of(selection_json.as_deref()).map_err(refused)?;
        let choices: Vec<_> = self
            .0
            .choices_of(&known, revision.as_deref(), &selection)
            .iter()
            .map(|c| c.to_value())
            .collect();
        Ok(serde_json::Value::Array(choices).to_string())
    }

    /// The thread of a passage, by the fingerprints alone, as JSON.
    #[napi(js_name = "threadJson")]
    pub fn thread_json(&self, id: u32) -> Result<String, JsError> {
        Ok(self.0.thread(u64::from(id)).map_err(refused)?.to_string())
    }

    /// The passages, as JSON, in the order of entry.
    #[napi(js_name = "toJson")]
    pub fn to_json(&self) -> String {
        self.0.to_json()
    }
}

#[napi]
pub fn prepare(kind: String, data: String) -> Option<String> {
    let kind = kind.as_str();
    let data = data.as_str();
    rl_core::presentation::prepare(kind, data)
}

/// What git answers in a folder; null without git, or when it refuses.
#[napi]
pub fn git(args: Vec<String>, cwd: String) -> Option<Buffer> {
    rl_core::programs::git(&args.iter().map(String::as_str).collect::<Vec<_>>(), cwd.as_ref()).map(Into::into)
}

/// Writes `index.scip` at a code root of a project, with this Node; null once written, else why it is not.
#[napi(js_name = "indexCode")]
pub fn index_code(root: String, project: String, language: String, node: String) -> Option<String> {
    rl_core::programs::index(root.as_ref(), project.as_ref(), &language, Some(node.as_ref())).err()
}

/// The program that opens a page in the person's browser, then what comes before the address; null without one.
#[napi]
pub fn opener() -> Option<Vec<String>> {
    let (file, before) = rl_core::programs::opener()?;
    Some([file.to_string_lossy().into_owned()].into_iter().chain(before).collect())
}

#[napi]
pub fn reply(kind: String, data: String) -> Option<String> {
    let kind = kind.as_str();
    let data = data.as_str();
    rl_core::presentation::reply(kind, data)
}
