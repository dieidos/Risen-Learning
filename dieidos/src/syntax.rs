//! The signs and the structure a block of lines parses into.
//!
//! One table holds every sign in its two forms (glyph / keyboard). Parsing and writing both
//! read it, so the two forms cannot drift apart.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ─── The eight symbols ──────────────────────────────────────────────────────────────

/// One of the eight symbols, i.e. one of the eight collections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    /// Ⓣ — Idea (node).
    Idea,
    /// Ⓨ — Agent (node).
    Agent,
    /// ▽ — Modality (junction).
    Modality,
    /// △ — Friction (junction).
    Friction,
    /// ⇆ — Trace (edge).
    Trace,
    /// ⇅ — Threshold (edge).
    Threshold,
    /// ⊐ — Skill (edge).
    Skill,
    /// ⊏ — Perspective (open edge).
    Perspective,
}

/// `(kind, glyph, keyboard, collection name)`.
pub const SYMBOLS: [(Kind, &str, &str, &str); 8] = [
    (Kind::Idea, "Ⓣ", "(T)", "Idea"),
    (Kind::Agent, "Ⓨ", "(Y)", "Agent"),
    (Kind::Modality, "▽", "\\/", "Modality"),
    (Kind::Friction, "△", "/\\", "Friction"),
    (Kind::Trace, "⇆", "<>", "Trace"),
    (Kind::Threshold, "⇅", "^v", "Threshold"),
    (Kind::Skill, "⊐", "-]", "Skill"),
    (Kind::Perspective, "⊏", "[-", "Perspective"),
];

impl Kind {
    fn row(self) -> &'static (Kind, &'static str, &'static str, &'static str) {
        SYMBOLS.iter().find(|r| r.0 == self).expect("every kind is in the table")
    }
    pub fn glyph(self) -> &'static str {
        self.row().1
    }
    pub fn keyboard(self) -> &'static str {
        self.row().2
    }
    /// The collection's name. A French drawing writes its French name when no trade label is declared.
    pub fn collection(self) -> &'static str {
        self.row().3
    }
    pub fn is_node(self) -> bool {
        matches!(self, Kind::Idea | Kind::Agent)
    }
    pub fn is_junction(self) -> bool {
        matches!(self, Kind::Modality | Kind::Friction)
    }
    pub fn is_edge(self) -> bool {
        !self.is_node() && !self.is_junction()
    }
    /// The stable name used in drawings' attributes and in JSON.
    pub fn code(self) -> &'static str {
        match self {
            Kind::Idea => "idea",
            Kind::Agent => "agent",
            Kind::Modality => "modality",
            Kind::Friction => "friction",
            Kind::Trace => "trace",
            Kind::Threshold => "threshold",
            Kind::Skill => "skill",
            Kind::Perspective => "perspective",
        }
    }
    pub fn from_code(s: &str) -> Option<Kind> {
        SYMBOLS.iter().map(|r| r.0).find(|k| k.code() == s)
    }
}

// ─── The accompanying signs ─────────────────────────────────────────────────────────

/// `(glyph, keyboard)` of every sign that is not one of the eight symbols.
pub const SIGNS: [(&str, &str); 9] = [
    ("→", "->"),
    ("⇢", "~>"),
    ("«", "\""),
    ("»", "\""),
    ("¶", "##"),
    ("✓", "+"),
    ("≤", "<="),
    ("·", "|"),
    ("œ", "oe"),
];

/// Greek lower-case letters and their keyboard code: `'` + two letters. Every code has two
/// letters, so none is the prefix of another and the round trip is exact (CDC § 15 point 2).
pub const GREEK: [(char, &str); 24] = [
    ('α', "al"),
    ('β', "be"),
    ('γ', "ga"),
    ('δ', "de"),
    ('ε', "ep"),
    ('ζ', "ze"),
    ('η', "et"),
    ('θ', "th"),
    ('ι', "io"),
    ('κ', "ka"),
    ('λ', "la"),
    ('μ', "mu"),
    ('ν', "nu"),
    ('ξ', "xi"),
    ('ο', "om"),
    ('π', "pi"),
    ('ρ', "rh"),
    ('σ', "si"),
    ('τ', "ta"),
    ('υ', "up"),
    ('φ', "ph"),
    ('χ', "ch"),
    ('ψ', "ps"),
    ('ω', "oo"),
];

/// The four named acts the drawing reads in French (`drawn` in the vocabulary below).
pub const NAMED_ACTS: [(&str, &str); 4] = [
    ("entrust", "confié"),
    ("settled", "réglé"),
    ("taken_back", "repris"),
    ("published", "publié"),
];

/// **The closed list of named acts is the code's inventory**: the core's contract
/// `contracts/action-vocabulary.json` (Fil 1), vendored here — its codes, its four drawn names, and
/// its declared prefixes for the dynamic ones (`flow_`, `dispatch:`, `mastery_`, `gesture_`).
pub const ACTION_VOCABULARY: &str = include_str!("../vectors/action-vocabulary-v1.json");

struct Vocabulary {
    codes: std::collections::BTreeSet<String>,
    prefixes: Vec<String>,
    /// code → the name the language writes it by (`skill_entrusted` → `entrust`).
    drawn: std::collections::BTreeMap<String, String>,
}

fn vocabulary() -> &'static Vocabulary {
    static V: std::sync::OnceLock<Vocabulary> = std::sync::OnceLock::new();
    V.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(ACTION_VOCABULARY).expect("the vendored vocabulary is JSON");
        let strings = |k: &str| -> Vec<String> {
            v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let mut codes: std::collections::BTreeSet<String> = strings("codes").into_iter().collect();
        let mut drawn = std::collections::BTreeMap::new();
        for (name, code) in v["drawn"].as_object().into_iter().flatten() {
            codes.insert(name.clone());
            if let Some(code) = code.as_str() {
                codes.insert(code.to_string());
                drawn.insert(code.to_string(), name.clone());
            }
        }
        Vocabulary { codes, prefixes: strings("prefixes"), drawn }
    })
}

/// Is `code` a named act of the inventory — one of its codes, or a declared prefix followed by a
/// non-empty rest?
pub fn act_known(code: &str) -> bool {
    let v = vocabulary();
    v.codes.contains(code)
        || v.prefixes.iter().any(|p| code.len() > p.len() && code.starts_with(p.as_str()) && !code.contains(char::is_whitespace))
}

/// The name a named act is written by: its drawn name when it has one, else its code.
pub fn act_name(code: &str) -> String {
    vocabulary().drawn.get(code).cloned().unwrap_or_else(|| code.to_string())
}

/// The code a named act's written name stands for — the inverse of [`act_name`]: `entrust` →
/// `skill_entrusted`; a code written as itself stays itself.
pub fn act_code(name: &str) -> String {
    vocabulary().drawn.iter().find(|(_, n)| n.as_str() == name).map(|(c, _)| c.clone()).unwrap_or_else(|| name.to_string())
}

/// A field's identifier left open in a request (`⊐?`, `⇆?`, `Ⓣ?` after the arrival).
pub const HOLE: &str = "?";

/// Highest Action number (the ontology's closed list).
pub const ACTIONS: u8 = 12;
/// Highest degree of an act.
pub const MAX_DEGREE: u8 = 4;

// ─── The structure ──────────────────────────────────────────────────────────────────

/// A slot that a request may leave empty (`?`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot<T> {
    Given(T),
    Hole,
}

impl<T> Slot<T> {
    pub fn is_hole(&self) -> bool {
        matches!(self, Slot::Hole)
    }
    pub fn given(&self) -> Option<&T> {
        match self {
            Slot::Given(t) => Some(t),
            Slot::Hole => None,
        }
    }
}

/// A node or a junction written in a line: its symbol, and its identifier (or a hole).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ref {
    pub kind: Kind,
    pub id: Slot<String>,
}

/// One end of an edge line: a whole-node hole (`?`) or a node / junction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    Hole,
    Ref(Ref),
}

impl End {
    pub fn kind(&self) -> Option<Kind> {
        match self {
            End::Hole => None,
            End::Ref(r) => Some(r.kind),
        }
    }
    pub fn has_hole(&self) -> bool {
        match self {
            End::Hole => true,
            End::Ref(r) => r.id.is_hole(),
        }
    }
}

/// An edge as written: `⇆t4:7!entrust`. No identifier = a proposed edge, not yet written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub kind: Kind,
    pub id: Option<Slot<String>>,
    pub action: Option<Slot<u8>>,
    pub act: Option<String>,
}

/// What follows the arrival, in this order (the closed list of permitted fields).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Qual {
    /// `Ⓣi` — the reference Idea (an expected level).
    IdeaRef(String),
    /// A Skill's modality (4.2.j), its counter, and the time allowed for a withdrawal.
    Modality(String),
    Partner(String),
    /// `[compte x=n]`, and an inherited count's source (4.2.j [Proposed]): `empreinte:hex` (another receipt) or
    /// `marqueur:nom` (a marker of the cartouche), kept as written; absent, not serialized.
    Count {
        name: String,
        value: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    WithdrawWithin { by: String, duration: String },
    /// `⊐s` — the Skill exercised.
    Skill(String),
    /// `⇆t1` — the act of origin.
    Origin(String),
    /// `=2` — the degree, 0 to 4.
    Degree(u8),
    /// `=?` — a request's hole on the degree (4.3.a [Proposed]).
    DegreeHole,
    /// `✓h` — who validated it.
    ValidatedBy(String),
    /// `✗h` — who refused it: the line stays possible, dashed, with the refusal kept (6.1.b).
    RefusedBy(String),
    /// `⇅e1≤2026-12-01` · `⇅θ2≥4questions` — a Threshold's bound, glued to its edge (Rule 4.1.h,
    /// 4.1.i): `ge` for `≥` (a low bound), else `≤`; the value as written (a date is an
    /// deadline). Written with the edge, never among the fields.
    Bound { ge: bool, value: String },
    /// `issue:won` · `issue:lost` · `issue:abandoned` — the outcome of a folder, on the act that
    /// closes it (Rule 4.1.i); after the fields, before the measure.
    Outcome(String),
    /// `120€` · `7,50€` · `2j` · `2026-10-16T15:00` — a magnitude or a date, a bare word after
    /// the last reference (C.7, 4.1.h–i): the unit starts at the first character that is
    /// neither a digit nor the decimal comma. Kept as written.
    Amount(String),
    /// `∅h` — who withdrew it: the line stays in the journal, and no longer counts (4.1.c).
    WithdrawnBy(String),
    /// `?` — a hole where a qualifier would stand.
    Hole,
    /// `palindrome:humain-agent` — the palindrome, the Reversibility between two parties (6.4):
    /// `agent-agent`, `humain-agent` (`human-agent`), `humain-humain` (`human-human`), kept as written
    /// ([`crate::palindrome::Pair`]). Carried by an engine's proposal only, its last word after the decision; the
    /// drawing shows the two parties and their round trip.
    Palindrome(String),
}

impl Qual {
    /// The position the grammar gives this qualifier; holes go anywhere.
    pub fn rank(&self) -> Option<u8> {
        match self {
            Qual::IdeaRef(_) | Qual::Modality(_) | Qual::Partner(_) => Some(0),
            Qual::Count { .. } => Some(5),
            Qual::Skill(_) => Some(1),
            Qual::Origin(_) => Some(2),
            Qual::Degree(_) | Qual::DegreeHole => Some(3),
            Qual::Outcome(_) => Some(4),
            Qual::Amount(_) => Some(5),
            Qual::ValidatedBy(_) | Qual::RefusedBy(_) | Qual::WithdrawnBy(_) | Qual::WithdrawWithin { .. } => Some(6),
            Qual::Hole | Qual::Bound { .. } | Qual::Palindrome(_) => None,
        }
    }
}

/// Why a path says « Peut-être, si… » (an alert), Silence, or « Indisponible » — `because.source` (CONTRAT-FIL 7.0.0
/// §§ 2–3, § 10 D4–D5), and the cause of an unavailable reading. The wire codes, the same in both forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    // an alert's sources (a `to_see`)
    Refused,
    RefusedP,
    RefusedC,
    LanesE,
    Ceiling,
    DelegationConfront,
    // a silence's sources
    NothingElected,
    TooShort,
    // an unavailable reading's causes
    Outage,
    Quota,
    Reading,
    OutOfBound,
}

/// Which word a source belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Alert,
    Silence,
    Unavailable,
}

impl Source {
    pub const ALL: [Source; 12] = [
        Source::Refused,
        Source::RefusedP,
        Source::RefusedC,
        Source::LanesE,
        Source::Ceiling,
        Source::DelegationConfront,
        Source::NothingElected,
        Source::TooShort,
        Source::Outage,
        Source::Quota,
        Source::Reading,
        Source::OutOfBound,
    ];
    pub fn code(&self) -> &'static str {
        match self {
            Source::Refused => "refused",
            Source::RefusedP => "refused_p",
            Source::RefusedC => "refused_c",
            Source::LanesE => "lanes_e",
            Source::Ceiling => "ceiling",
            Source::DelegationConfront => "delegation_confront",
            Source::NothingElected => "nothing_elected",
            Source::TooShort => "too_short",
            Source::Outage => "outage",
            Source::Quota => "quota",
            Source::Reading => "reading",
            Source::OutOfBound => "out_of_bound",
        }
    }
    pub fn from_code(c: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|s| s.code() == c)
    }
    /// The wire order of an alert's sources (Langage § 6.19): P, C, E, then ceiling, confrontation. `refused` (a
    /// lane's source, and the sas alias) has no rank: it only ever stands alone.
    pub const WIRE_ORDER: [Source; 5] = [Source::RefusedP, Source::RefusedC, Source::LanesE, Source::Ceiling, Source::DelegationConfront];
    pub fn wire_rank(&self) -> Option<usize> {
        Source::WIRE_ORDER.iter().position(|s| s == self)
    }
    pub fn kind(&self) -> SourceKind {
        match self {
            Source::NothingElected | Source::TooShort => SourceKind::Silence,
            Source::Outage | Source::Quota | Source::Reading | Source::OutOfBound => SourceKind::Unavailable,
            _ => SourceKind::Alert,
        }
    }
}

/// D6 (Langage § 6.19, § 2.1): the sources are written glued to the word, after this mark, in their wire order (P, C,
/// E, then ceiling, confrontation), separated by [`SOURCE_SEP`], no spaces — `à-voir(2,4)@refused_p,ceiling` ·
/// `silence@nothing_elected` · `indisponible@outage`. The same in both forms.
pub const SOURCE_MARK: &str = "@";
pub const SOURCE_SEP: &str = ",";

/// The word of a path (7.0.0, « Mains levées »): `sûr(a,b)` · `à-voir` or `à-voir(a,b)` (« Peut-être, si… », with its
/// reason when it has one; an alert carries its sources) · `silence@…` (no precedent, its source mandatory: it draws
/// no stroke) · `indisponible@…` (an unavailable reading, its cause mandatory; never a Silence). The reason is two row
/// numbers, the second further on; the sources (D4) are written after [`SOURCE_MARK`] (D6).
/// « Main levée » is the gesture of asking, never a word: an old `main-levée(a,b)` is read as `à-voir(a,b)@refused`,
/// and never written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Word {
    Sure(u32, u32),
    ToSee(Option<(u32, u32)>, Vec<Source>),
    Silence(Vec<Source>),
    Unreadable(Vec<Source>),
    /// v35 (6.1, 13 c; [Decided] at v37): the bare word of a path with a hole, a filter (`Ⓨa Ⓣi ▽?:sûr`), by the code of the
    /// word it filters on (`sure`, `silence`, `unreadable`); it carries neither reason nor source.
    Filter(String),
}

impl Word {
    pub fn code(&self) -> &'static str {
        match self {
            Word::Sure(..) => "sure",
            Word::ToSee(..) => "to_see",
            Word::Silence(..) => "silence",
            Word::Unreadable(..) => "unreadable",
            Word::Filter(c) => match c.as_str() {
                "sure" => "sure",
                "silence" => "silence",
                "unreadable" => "unreadable",
                _ => "to_see",
            },
        }
    }
    pub fn glyph(&self) -> &'static str {
        match self {
            Word::Sure(..) => "sûr",
            Word::ToSee(..) => "à-voir",
            Word::Silence(..) => "silence",
            Word::Unreadable(..) => "indisponible",
            Word::Filter(c) => match c.as_str() {
                "sure" => "sûr",
                "silence" => "silence",
                "unreadable" => "indisponible",
                _ => "à-voir",
            },
        }
    }
    pub fn reason(&self) -> Option<(u32, u32)> {
        match *self {
            Word::Sure(a, b) => Some((a, b)),
            Word::ToSee(r, _) => r,
            Word::Silence(..) | Word::Unreadable(..) | Word::Filter(_) => None,
        }
    }
    /// Its sources, in their order (D4): an alert's for a `to_see`, a silence's for a `silence`, the causes of an
    /// `unreadable`; none for `sûr`.
    pub fn sources(&self) -> &[Source] {
        match self {
            Word::ToSee(_, s) | Word::Silence(s) | Word::Unreadable(s) => s,
            Word::Sure(..) | Word::Filter(_) => &[],
        }
    }
    /// Which sources this word may carry.
    pub fn source_kind(&self) -> Option<SourceKind> {
        match self {
            Word::Sure(..) | Word::Filter(_) => None,
            Word::ToSee(..) => Some(SourceKind::Alert),
            Word::Silence(..) => Some(SourceKind::Silence),
            Word::Unreadable(..) => Some(SourceKind::Unavailable),
        }
    }
    /// The suffix that carries the sources (D6), empty when there are none.
    pub fn source_suffix(&self) -> String {
        let s = self.sources();
        if s.is_empty() {
            return String::new();
        }
        let codes: Vec<&str> = s.iter().map(Source::code).collect();
        format!("{SOURCE_MARK}{}", codes.join(SOURCE_SEP))
    }
}

/// The body of a line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// `<departure> <edge> <arrival> <qualifiers…>` — or, with a word and no identifier,
    /// a decision (`Ⓨa ⇆:3 Ⓣi sûr(1,3)`). A Perspective has no arrival.
    Edge {
        from: End,
        edge: Edge,
        to: Option<End>,
        quals: Vec<Qual>,
        word: Option<Word>,
    },
    /// `▽m Ⓣi Ⓣi2` · `△f Ⓨa Ⓨb Ⓣi ⊐s`. A Skill branch is a [`Ref`] of kind Skill.
    Junction {
        head: Ref,
        branches: Vec<Ref>,
        /// `▽m Ⓣi ✓h` · `✗h` · `∅h` — a measure on the branch (4.1.c): ✓h confirms it, ✗h refuses
        /// it and the line stays possible, ∅h withdraws it. Absent from the JSON when there is none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        measure: Option<Qual>,
    },
    /// What a path says: `Ⓨa Ⓣi ▽m:sûr(1,3) …` — not an edge. `ask` = `Ⓨa Ⓣi ?`.
    Prediction {
        agent: End,
        idea: End,
        words: Vec<(String, Word)>,
        ask: bool,
        /// `/si:yes` · `/si:master` · `/si:yes:7×2`… — the « si » of an alert (2.6.c, 4.3.e),
        /// by the Modality whose word carries it. Empty, not serialized.
        #[serde(rename = "si", default, skip_serializing_if = "Vec::is_empty")]
        conditions: Vec<(String, String)>,
        /// `▽m:=3` — a level on a Modality, 0 to 4 (4.1.d), where a path says no word. Empty,
        /// not serialized.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        levels: Vec<(String, u8)>,
    },
    /// A node alone, a request: `Ⓨ?`.
    Single(End),
    /// A human's validation, `✓`, under `[humain h → …]`.
    Validation,
    Refusal,
    Withdrawal,
    /// `|d| = ⇅θd` — a frame read by what it yields.
    Intensification { frame: String, threshold: String },
    /// The Pocket's turn, drawn locally and never written: `▽goals ⇆:3 ✓`.
    Turn {
        modality: String,
        action: u8,
        kept: bool,
        /// `tour:+1` · `tour:-1` — the turn kept or left, in the place of the reason (2.6.c,
        /// today's form; `✓` is the old one). Absent, not serialized.
        #[serde(rename = "tour", default, skip_serializing_if = "Option::is_none")]
        turn: Option<i8>,
    },
    /// Following the provenance (Rule 4.3.f), a request: `? ⇆? ⇆t1 ≤3sauts` — the acts `t1` derives
    /// from, over `hops` hops at most. The bound is mandatory: `? ⇆? ⇆t1` alone is refused.
    Provenance { trace: String, hops: u32 },
    /// `|⇆|=12` · `|Ⓣ|=127` · `|dons-n|=23` · `|topi|` — a fold (2.3.c): a frame read by what it
    /// yields, its count of lines when the line gives it.
    Fold { of: String, count: Option<u64> },
    /// `▽da:sûr(1,3)` — a voice's word on a Modality, under the Main (4.2.j, 5.c).
    Vote { modality: String, word: Word },
    CollectiveLevel { modality: String, level: u8 },
    Unfold { frame: String },
    NodeAct { node: Ref, act: String },
    /// A requested Friction with two witnesses and the Idea they concern.
    FrictionQuery { head: Ref, witnesses: [End; 2], idea: Ref },
}

/// Who speaks.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Speaker {
    /// A machine, by its canonical name (`cœur`, `trinity`, … ; `vous`, `service` in public;
    /// `local` for what is only drawn).
    Machine(String),
    /// `humain h`.
    Human(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arrow {
    /// `→` — a request, or its answer.
    Call,
    /// `⇢` — a listening, bounded.
    Listen,
    /// `⇒` — an authenticated exchange, with its protocol (`par mtls`, 4.2.e).
    Auth,
    /// `↛` — a forbidden path (4.2.d), drawn barred.
    Forbidden,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bound {
    pub lines: u32,
    pub every: u32,
    /// `s`, `min` or `h`.
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Platform,
    Cabinet(String),
    /// The public register's name for a cabinet.
    Team(String),
    Folder(String),
    /// A Pocket's turn (local only).
    Turn(String),
    /// The inside of an act (`[intérieur x]`): its resonance, its pipeline, its
    /// categorial diagram, its topos — local only, kept at the bench and in internal documents
    /// never served unless the flag says so.
    Inner(String),
    /// `[conversation c1]` — the innermost place (1.2.5).
    Conversation(String),
}

/// What a receipt adds to its header.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seal {
    pub rank: Option<u64>,
    pub print: Option<String>,
    pub key: Option<String>,
    /// `[scellé ms]` — the guardian's sealing time (C.2 n° 7): set by the guardian
    /// alone, `SEAL_BY_AUTHOR` when an author writes it ([`crate::judge`]). Absent, it is not
    /// serialized: a seal without it reads and writes exactly as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sealed: Option<u64>,
    /// `[point n]` — the line's point in the journal (Langage § 1.2.10, [Proposed]), set by the guardian
    /// alone, in the fixed order `[rang] [point] [empreinte] [clé] [scellé]`; read in the guardian's reading
    /// (`lower::parse_journal`). Absent, it is not serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<u64>,
    /// `[rejoué k]` — the key of whoever replayed the lines offline and found the same print again (Langage § 1.2.10,
    /// [Proposed]), last of the seal. Set by the guardian alone, on the faith of the offline verifier; never the
    /// seal's own key. Absent, it is not serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replayed: Option<String>,
}

impl Seal {
    pub fn is_empty(&self) -> bool {
        self.rank.is_none() && self.print.is_none() && self.key.is_none() && self.sealed.is_none() && self.point.is_none() && self.replayed.is_none()
    }
}

/// The landmarks of a request (Rule 4.3.f), on a request only — a landmark on a line that is not a
/// request is refused (`LINE_REFUSED`). Inside the header, after `→ B` (never with `⇢`): `≤500lignes`,
/// `au point 812`, `avant 1794048642254`; at the end of the body: `après ⇆t9`. Empty, it is not
/// serialized: a header without landmarks reads and writes exactly as before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    /// `au point n` — read the journal at its point n.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_point: Option<u64>,
    /// `avant t` — read the journal before a sealing time (ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    /// `≤nlignes` — the answer bounded to n lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lines: Option<u32>,
    /// `après ⇆t9` — resume after that act (the trace's identifier); written at the end of its body,
    /// so it belongs to its line, not to the header's other lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.at_point.is_none() && self.before.is_none() && self.max_lines.is_none() && self.after.is_none()
    }
    /// The landmarks the header itself writes (all but `après`).
    pub fn in_header(&self) -> bool {
        self.at_point.is_some() || self.before.is_some() || self.max_lines.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub from: Speaker,
    /// `→ B` or `⇢ B ≤n/d` — absent for a single speaker.
    pub to: Option<(Arrow, Speaker, Option<Bound>)>,
    pub places: Vec<Place>,
    pub seal: Seal,
    /// The landmarks of a request (Rule 4.3.f); empty, not serialized.
    #[serde(default, skip_serializing_if = "Marks::is_empty")]
    pub marks: Marks,
    /// The visible name and subtitle of the speaker's staff (`[mur«le Mur»«un miroir»]`, 4.2.i);
    /// empty, not serialized.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// The header's other groups, by their opening word (`[magasin aimer]`, `[vue Ⓨu]`,
    /// `[voix village]`, `[compte outils=18]`… C.2, C.9): kept as written, judged by the
    /// analysis; empty, not serialized.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Decl>,
    /// The group of bodies the line stands in (`[supposé]`, `[cible]`, `[à-blanc]`, `[retiré x]`,
    /// `[issue a]`, C.2): its scope is the block. Never written in the header: the group's own
    /// line ([`Item::Decl`]) says it. Absent, not serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<Decl>,
    /// The voice a line speaks in (`u         Ⓨu ⇆? Ⓣm1`, under `[voix u o1 b1]`, 4.2.j): the
    /// line's own, written at its head. Absent, not serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// `par mtls+certificat` — the protocol of an exchange (4.2.e, D.1 quater). Absent, not
    /// serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The speaker group's other words, as written: the bounds with a free unit (`≤30tours`,
    /// `≤1commande`, `≤600s≤1usage`), the intervals (`2..4agents`), the Main's Modality and its
    /// voices (`[main ▽da ≤3voix]`), the qualifier of a forbidden path (`|Ⓨ|`). Judged by the
    /// analysis; empty, not serialized.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<String>,
    /// The request or the named act a line opens with (`!«ma-voie@1»`, `!blackboard.read`,
    /// `!entrust`, 4.3.d): the line's own, without its `!`. Absent, not serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// The end of a line, its own (C.6): its status (`≡ ≅ ≈`, 4.1.e bis) and its reference
    /// (`n°8a`, 4.1.e). Absent, not serialized.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(rename = "renvoi", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    /// The visible names of the line's places (`[dossier d«Factures impayées»«…»]`, 4.2.i), by
    /// the place's identifier. Empty, not serialized.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub place_labels: Vec<(String, Vec<String>)>,
}

impl Header {
    /// A header of the receipts: a speaker, its places and its seal, nothing else.
    pub fn of(from: Speaker, to: Option<(Arrow, Speaker, Option<Bound>)>, places: Vec<Place>, seal: Seal, marks: Marks) -> Header {
        Header { from, to, places, seal, marks, labels: Vec::new(), groups: Vec::new(), within: None, voice: None, by: None, limits: Vec::new(), asks: None, status: None, reference: None, place_labels: Vec::new() }
    }
    /// The header a run of lines shares: the same, its line's voice apart.
    pub fn shared(&self) -> Header {
        Header { voice: None, asks: None, status: None, reference: None, ..self.clone() }
    }
}

/// The contact of a door (4.4): `●n`, `●s`, `○`, `▫` (keyboard `*n`, `*s`, `o`, `_`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Contact {
    North,
    South,
    Open,
    Square,
}

impl Contact {
    pub fn glyph(self) -> &'static str {
        match self {
            Contact::North => "●n",
            Contact::South => "●s",
            Contact::Open => "○",
            Contact::Square => "▫",
        }
    }
    pub fn keyboard(self) -> &'static str {
        match self {
            Contact::North => "*n",
            Contact::South => "*s",
            Contact::Open => "o",
            Contact::Square => "_",
        }
    }
    pub fn read(w: &str) -> Option<Contact> {
        [Contact::North, Contact::South, Contact::Open, Contact::Square].into_iter().find(|c| c.glyph() == w || c.keyboard() == w)
    }
}

/// `→8 Ⓣ 5 ▫` — a door (4.4): from vignette `from`, through a sign, to vignette `to`, by its
/// contact. The vignettes are numbered 1 to 9.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    pub from: u8,
    pub sign: Kind,
    pub to: u8,
    pub contact: Contact,
}

/// A group `[…]` that `Block` keeps by its opening word and the rest of its words as written:
/// the declarations and the drawing's layer (`[mise-en-page déroulé]`, `[état au point 2 «…»]`,
/// `[place …]`, `[style …]`, `[dépôt a ⇠ dépôt b]`, C.2, C.9, 4.2.k), the groups of bodies, the
/// header's other groups. The analysis judges them (D / P / R / A); `Block` carries them, so that
/// every line the analysis accepts lowers (« Block pour les 144 »).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decl {
    pub word: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub args: String,
}

impl Decl {
    /// A group from its inner text (between the brackets).
    pub fn of(inner: &str) -> Decl {
        let inner = inner.trim();
        match inner.split_once(' ') {
            Some((w, a)) => Decl { word: w.to_string(), args: a.trim().to_string() },
            None => Decl { word: inner.to_string(), args: String::new() },
        }
    }
    /// Its inner text, as written.
    pub fn text(&self) -> String {
        if self.args.is_empty() { self.word.clone() } else { format!("{} {}", self.word, self.args) }
    }
    /// Whether it opens a group of bodies (C.2).
    pub fn is_body_group(&self) -> bool {
        matches!(self.word.as_str(), "cible" | "à-blanc" | "a-blanc" | "supposé" | "suppose" | "retiré" | "retire" | "issue")
    }
}

/// The style a line is drawn in — derived, never written: the only meaning of the styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// Plain: written, or validated.
    Effective,
    /// Dashed: a listening.
    InProgress,
    /// Dotted: a request, a proposed line.
    Possible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    /// `[vocabulaire]  Ⓨ robot · Ⓣ tâche` — trade labels, which add no symbol, relation or field.
    Vocabulary(Vec<(Kind, String)>),
    /// A line, under its header.
    Line { header: Header, body: Body },
    /// A header with no line under it: the receipt of an act that carries neither Idea nor
    /// Action — what is not carried is not drawn, the seal alone is (CDC § 15 point 14).
    Header(Header),
    /// `¶t1  « … »` — free text facing the lines; opaque, never read past its identifier.
    Facing { id: String, text: String },
    /// A line of groups alone (`[mise-en-page déroulé]`, `[état au point 2 «…»]`, `[issue a]`,
    /// `[supposé]`, `[place …] [style …]`…): the declarations, the drawing's layer, a group of
    /// bodies — in the order written.
    Decl(Vec<Decl>),
    /// `→8 Ⓣ 5 ▫` — a door between two vignettes (4.4).
    Gate(Gate),
    /// The `[cartouche]` of a schema (2.6.d), to the byte: its keys and its markers.
    Cartouche(String),
    /// A blank line: the block closes (C.1). A header, a group of bodies and a declaration hold
    /// within their block only.
    Break,
}

/// A block of lines. Instance names (`Ⓣi«Contrôle interne»`) are kept apart, by (kind, identifier):
/// the writer gives each one at its first appearance only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub items: Vec<Item>,
    #[serde(with = "names_as_list")]
    pub names: BTreeMap<(Kind, String), String>,
}

impl Block {
    /// The lines, with their rank (1-based, in the order written).
    pub fn lines(&self) -> impl Iterator<Item = (usize, &Header, &Body)> {
        self.items
            .iter()
            .filter_map(|i| match i {
                Item::Line { header, body } => Some((header, body)),
                _ => None,
            })
            .enumerate()
            .map(|(n, (h, b))| (n + 1, h, b))
    }
}

/// The derived style of a line (see [`State`]).
pub fn state_of(header: &Header, body: &Body) -> State {
    if matches!(header.from, Speaker::Machine(ref m) if m == "local") {
        return State::Possible;
    }
    if body_has_hole(body) {
        return State::Possible;
    }
    if matches!(header.to, Some((Arrow::Listen, ..))) {
        return State::InProgress;
    }
    match body {
        Body::Edge { edge, word, .. } if edge.id.is_none() || word.is_some() => State::Possible,
        Body::Turn { .. } => State::Possible,
        _ => State::Effective,
    }
}

pub fn body_has_hole(body: &Body) -> bool {
    match body {
        Body::Edge {
            from,
            edge,
            to,
            quals,
            ..
        } => {
            from.has_hole()
                || matches!(edge.id, Some(Slot::Hole))
                || matches!(edge.action, Some(Slot::Hole))
                || to.as_ref().is_some_and(End::has_hole)
                || quals.iter().any(|q| match q {
                    Qual::Hole | Qual::DegreeHole => true,
                    Qual::IdeaRef(s) | Qual::Skill(s) | Qual::Origin(s) => s == HOLE,
                    _ => false,
                })
        }
        Body::Junction { head, branches, .. } => {
            head.id.is_hole() || branches.iter().any(|b| b.id.is_hole())
        }
        Body::Prediction {
            agent, idea, ask, ..
        } => *ask || agent.has_hole() || idea.has_hole(),
        Body::Single(e) => e.has_hole(),
        Body::Provenance { .. } => true,
        _ => false,
    }
}

mod names_as_list {
    use super::Kind;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer>(
        m: &BTreeMap<(Kind, String), String>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        let v: Vec<(&Kind, &String, &String)> = m.iter().map(|((k, i), n)| (k, i, n)).collect();
        v.serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<(Kind, String), String>, D::Error> {
        let v: Vec<(Kind, String, String)> = Vec::deserialize(d)?;
        Ok(v.into_iter().map(|(k, i, n)| ((k, i), n)).collect())
    }
}
