//! [`Block`] → canonical lines, in one form, never a mix.
//!
//! Canonical: a header each time the header changes; a header with a single line carries it
//! after three spaces, otherwise its lines follow, indented by ten; one space between words;
//! a name at its first appearance only; the fields in the grammar's order.

use crate::syntax::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The display form: Ⓣ Ⓨ ▽ △ ⇆ ⇅ ⊐ ⊏ → ⇢ «…» ¶ ✓ ≤.
    Glyph,
    /// The keyboard form, ASCII: (T) (Y) \/ /\ <> ^v -] [- -> ~> "…" ## + <=.
    Keyboard,
}

/// Which names a block's headers use: the machines (internal) or `vous`/`service`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Register {
    Internal,
    Public,
}

const INDENT: usize = 10;

pub fn write(block: &Block, form: Form) -> String {
    let w = Writer { form, block };
    let mut out = String::new();
    let mut seen: BTreeSet<(Kind, String)> = BTreeSet::new();
    let lines: Vec<(usize, &Header)> = block
        .items
        .iter()
        .enumerate()
        .filter_map(|(i, it)| match it {
            Item::Line { header, .. } => Some((i, header)),
            _ => None,
        })
        .collect();
    let mut prev: Option<&Header> = None;
    // the group of bodies running (C.2): its scope is the block, which a blank line closes
    let mut group: Option<&Decl> = None;
    for (i, it) in block.items.iter().enumerate() {
        match it {
            Item::Vocabulary(v) => {
                let sep = if form == Form::Glyph { " · " } else { " | " };
                let parts: Vec<String> = v.iter().map(|(k, l)| format!("{} {l}", w.sym(*k))).collect();
                out.push_str(&format!("[vocabulaire]  {}\n", parts.join(sep)));
            }
            Item::Header(h) => {
                if group.is_some() && h.within.as_ref() != group {
                    if !out.ends_with("\n\n") {
                        out.push('\n');
                    }
                    group = None;
                }
                out.push_str(&w.header(&h.shared()));
                let mut tail = String::new();
                if let Some(a) = &h.asks {
                    tail.push_str(&format!("!{}", w.free(a)));
                }
                if let Some(s) = &h.status {
                    tail.push(' ');
                    tail.push_str(&w.free(s));
                }
                if let Some(r) = &h.reference {
                    tail.push_str(&format!(" {}{r}", if form == Form::Glyph { "n°" } else { "no" }));
                }
                if !tail.is_empty() {
                    out.push_str("   ");
                    out.push_str(tail.trim_start());
                }
                out.push('\n');
                prev = None;
            }
            Item::Cartouche(c) => {
                out.push_str(c);
                out.push_str("\n\n");
                prev = None;
            }
            Item::Break => {
                if !out.is_empty() && !out.ends_with("\n\n") {
                    out.push('\n');
                }
                group = None;
                prev = None;
            }
            Item::Gate(g) => {
                let (arrow, sym, contact) = if form == Form::Glyph { ("→", g.sign.glyph(), g.contact.glyph()) } else { ("->", g.sign.keyboard(), g.contact.keyboard()) };
                out.push_str(&format!("{arrow}{} {sym} {} {contact}\n", g.from, g.to));
                prev = None;
            }
            Item::Decl(ds) => {
                // a group of bodies opens a block of its own
                if let [d] = ds.as_slice() {
                    if d.is_body_group() {
                        if group.is_some() && !out.ends_with("\n\n") {
                            out.push('\n');
                        }
                        group = Some(d);
                    }
                }
                let groups: Vec<String> = ds.iter().map(|d| format!("[{}]", w.free(&d.text()))).collect();
                out.push_str(&groups.join(" "));
                out.push('\n');
                prev = None;
            }
            Item::Facing { id, text } => {
                let mark = format!("{}{}", if form == Form::Glyph { "¶" } else { "##" }, w.id(id));
                out.push_str(&pad(&mark));
                out.push_str(text);
                out.push('\n');
            }
            Item::Line { header, body } => {
                // a line out of the group running: the group's block closes before it
                if group.is_some() && header.within.as_ref() != group {
                    if !out.ends_with("\n\n") {
                        out.push('\n');
                    }
                    group = None;
                    prev = None;
                }
                let mut body = w.line(header, body, &mut seen);
                // the line's own head and end (4.3.d, C.6)
                if let Some(a) = &header.asks {
                    body = format!("!{} {body}", w.free(a));
                }
                if let Some(s) = &header.status {
                    body.push(' ');
                    body.push_str(&w.free(s));
                }
                if let Some(r) = &header.reference {
                    body.push_str(&format!(" {}{r}", if form == Form::Glyph { "n°" } else { "no" }));
                }
                // a voiced line (4.2.j) opens with its voice, where a retreated line has its blank
                let lead = match &header.voice {
                    Some(v) => pad(&w.id(v)),
                    None => " ".repeat(INDENT),
                };
                let shared = header.shared();
                if prev.map(Header::shared) != Some(shared.clone()) {
                    // how many lines share this header, from here on
                    let run = lines.iter().skip_while(|(j, _)| *j < i).take_while(|(_, h)| h.shared() == shared).count();
                    let head = w.header(&shared);
                    if run == 1 && header.voice.is_none() {
                        out.push_str(&format!("{head}   {body}\n"));
                    } else {
                        out.push_str(&format!("{head}\n{lead}{body}\n"));
                    }
                } else {
                    out.push_str(&format!("{lead}{body}\n"));
                }
                prev = Some(header);
            }
        }
    }
    out
}

fn pad(s: &str) -> String {
    let n = s.chars().count();
    format!("{s}{}", " ".repeat(if n < INDENT { INDENT - n } else { 1 }))
}

struct Writer<'a> {
    form: Form,
    block: &'a Block,
}

impl Writer<'_> {
    fn g(&self) -> bool {
        self.form == Form::Glyph
    }
    fn sym(&self, k: Kind) -> &'static str {
        if self.g() {
            k.glyph()
        } else {
            k.keyboard()
        }
    }
    fn id(&self, s: &str) -> String {
        if self.g() {
            return s.to_string();
        }
        s.chars()
            .map(|c| match GREEK.iter().find(|(g, _)| *g == c) {
                Some((_, code)) => format!("'{code}"),
                None => c.to_string(),
            })
            .collect()
    }
    fn name(&self, k: Kind, id: &Slot<String>, seen: &mut BTreeSet<(Kind, String)>) -> String {
        let Slot::Given(id) = id else { return String::new() };
        if !seen.insert((k, id.clone())) {
            return String::new();
        }
        match self.block.names.get(&(k, id.clone())) {
            Some(n) if self.g() => format!("«{n}»"),
            Some(n) => format!("\"{n}\""),
            None => String::new(),
        }
    }
    fn slot(&self, s: &Slot<String>) -> String {
        match s {
            Slot::Given(id) => self.id(id),
            Slot::Hole => "?".into(),
        }
    }
    fn r(&self, r: &Ref, seen: &mut BTreeSet<(Kind, String)>) -> String {
        format!("{}{}{}", self.sym(r.kind), self.slot(&r.id), self.name(r.kind, &r.id, seen))
    }
    fn end(&self, e: &End, seen: &mut BTreeSet<(Kind, String)>) -> String {
        match e {
            End::Hole => "?".into(),
            End::Ref(r) => self.r(r, seen),
        }
    }
    fn word(&self, w: &Word) -> String {
        let nm = if self.g() { w.glyph() } else { w.code() };
        // the ordered sources, glued after the word (D6) — the same in both forms
        let src = w.source_suffix();
        match w.reason() {
            Some((a, b)) => format!("{nm}({a},{b}){src}"),
            None => format!("{nm}{src}"),
        }
    }
    fn le(&self) -> &'static str {
        if self.g() {
            "≤"
        } else {
            "<="
        }
    }
    /// `✓h` · `✗h` · `∅h` (keyboard `+h` · `-h` · `0h`).
    fn measure(&self, q: &Qual) -> String {
        let (g, k, h) = match q {
            Qual::ValidatedBy(h) => ("✓", "+", h),
            Qual::RefusedBy(h) => ("✗", "-", h),
            Qual::WithdrawnBy(h) => ("∅", "0", h),
            Qual::Hole => return "?".into(),
            _ => return String::new(),
        };
        format!("{}{}", if self.g() { g } else { k }, self.id(h))
    }
    fn valid(&self) -> &'static str {
        if self.g() {
            "✓"
        } else {
            "+"
        }
    }
    fn body(&self, b: &Body, seen: &mut BTreeSet<(Kind, String)>) -> String {
        match b {
            Body::Edge { from, edge, to, quals, word } => {
                let mut parts = vec![self.end(from, seen)];
                let mut e = self.sym(edge.kind).to_string();
                if let Some(id) = &edge.id {
                    e.push_str(&self.slot(id));
                    e.push_str(&self.name(edge.kind, id, seen));
                }
                if let Some(a) = &edge.action {
                    e.push(':');
                    e.push_str(&match a {
                        Slot::Given(n) => n.to_string(),
                        Slot::Hole => "?".into(),
                    });
                }
                // a Threshold's Action carries its degree glued (`⇅θ:7=2`, 4.1.d)
                let glued = edge.kind == Kind::Threshold && edge.action.is_some();
                if glued {
                    if let Some(Qual::Degree(d)) = quals.iter().find(|q| matches!(q, Qual::Degree(_))) {
                        e.push_str(&format!("={d}"));
                    }
                }
                if let Some(act) = &edge.act {
                    e.push('!');
                    e.push_str(act);
                }
                // a Threshold's bound, glued to its edge
                for q in quals {
                    if let Qual::Bound { ge, value } = q {
                        e.push_str(match (self.g(), *ge) {
                            (true, true) => "≥",
                            (true, false) => "≤",
                            (false, true) => ">=",
                            (false, false) => "<=",
                        });
                        e.push_str(value);
                    }
                }
                parts.push(e);
                if let Some(t) = to {
                    parts.push(self.end(t, seen));
                }
                for q in quals.iter().filter(|q| !matches!(q, Qual::Bound { .. } | Qual::Palindrome(_)) && !(glued && matches!(q, Qual::Degree(_)))) {
                    parts.push(match q {
                        Qual::IdeaRef(i) => format!("{}{}", self.sym(Kind::Idea), self.id(i)),
                        Qual::Partner(a) => format!("{}{}", self.sym(Kind::Agent), self.id(a)),
                        Qual::Modality(m) => format!("{}{}", self.sym(Kind::Modality), self.id(m)),
                        Qual::Count { name, value, source: None } => format!("[compte {name}={value}]"),
                        Qual::Count { name, value, source: Some(s) } => format!("[compte {name}={value}@{s}]"),
                        Qual::WithdrawWithin { by, duration } => self.free(&format!("∅{by}≤{duration}")),
                        Qual::Skill(s) => format!("{}{}", self.sym(Kind::Skill), self.id(s)),
                        Qual::Origin(t) => format!("{}{}", self.sym(Kind::Trace), self.id(t)),
                        Qual::Degree(d) => format!("={d}"),
                        Qual::DegreeHole => "=?".into(),
                        Qual::ValidatedBy(_) | Qual::RefusedBy(_) | Qual::WithdrawnBy(_) => self.measure(q),
                        Qual::Hole => "?".into(),
                        Qual::Outcome(o) => format!("issue:{o}"),
                        Qual::Amount(a) => self.free(a),
                        Qual::Bound { .. } | Qual::Palindrome(_) => unreachable!(),
                    });
                }
                if let Some(w) = word {
                    parts.push(self.word(w));
                }
                // the palindrome, its last word (6.4): the pair as written, the same at the keyboard
                for q in quals {
                    if let Qual::Palindrome(m) = q {
                        parts.push(format!("{}{m}", crate::palindrome::PREFIX));
                    }
                }
                parts.join(" ")
            }
            Body::FrictionQuery { head, witnesses, idea } => {
                format!("{} {} {} {}", self.r(head, seen), self.end(&witnesses[0], seen), self.end(&witnesses[1], seen), self.r(idea, seen))
            }
            Body::Junction { head, branches, measure } => {
                let mut parts = vec![self.r(head, seen)];
                parts.extend(branches.iter().map(|b| self.r(b, seen)));
                if let Some(m) = measure {
                    parts.push(self.measure(m));
                }
                parts.join(" ")
            }
            Body::Prediction { agent, idea, words, ask, conditions, levels } => {
                // a path names nothing (4.3.e): the instance's name waits for its next appearance
                let mut blind = seen.clone();
                blind.extend(self.block.names.keys().cloned());
                let mut parts = vec![self.end(agent, &mut blind), self.end(idea, &mut blind)];
                if *ask {
                    parts.push("?".into());
                }
                for (m, w) in words {
                    let id = Slot::Given(m.clone());
                    parts.push(format!(
                        "{}{}{}:{}",
                        self.sym(Kind::Modality),
                        self.id(m),
                        self.name(Kind::Modality, &id, seen),
                        self.word(w)
                    ));
                    if let Some((_, s)) = conditions.iter().find(|(x, _)| x == m) {
                        if let Some(last) = parts.last_mut() {
                            last.push_str(&format!("/si:{}", self.free(s)));
                        }
                    }
                }
                for (m, k) in levels {
                    parts.push(format!("{}{}:={k}", self.sym(Kind::Modality), self.id(m)));
                }
                parts.join(" ")
            }
            Body::Single(e) => self.end(e, seen),
            Body::Validation => self.valid().into(),
            Body::Refusal => if self.form == Form::Glyph { "✗" } else { "-" }.into(),
            Body::Withdrawal => if self.form == Form::Glyph { "∅" } else { "0" }.into(),
            Body::Intensification { frame, threshold } => {
                format!("|{}| = {}{}", self.id(frame), self.sym(Kind::Threshold), self.id(threshold))
            }
            Body::Turn { modality, action, kept, turn } => {
                let id = Slot::Given(modality.clone());
                let mut s = format!(
                    "{}{}{} {}:{action}",
                    self.sym(Kind::Modality),
                    self.id(modality),
                    self.name(Kind::Modality, &id, seen),
                    self.sym(Kind::Trace)
                );
                if let Some(t) = turn {
                    s.push_str(&format!(" tour:{}{}", if *t >= 0 { "+" } else { "-" }, t.abs()));
                } else if *kept {
                    s.push(' ');
                    s.push_str(self.valid());
                }
                s
            }
            Body::Fold { of, count } => match count {
                Some(c) => format!("|{}|={c}", self.free(of)),
                None => format!("|{}|", self.free(of)),
            },
            Body::Unfold { frame } => if self.form == Form::Glyph { format!("⟨{frame}⟩") } else { format!("<|{frame}|>") },
            Body::CollectiveLevel { modality, level } => format!("{}{}:={level}", self.sym(Kind::Modality), self.id(modality)),
            Body::NodeAct { node, act } => format!("{} !{act}", self.end(&End::Ref(node.clone()), seen)),
            Body::Vote { modality, word } => format!("{}{}:{}", self.sym(Kind::Modality), self.id(modality), self.word(word)),
            Body::Provenance { trace, hops } => {
                let t = self.sym(Kind::Trace);
                format!("? {t}? {t}{} {}{hops}sauts", self.id(trace), self.le())
            }
        }
    }
    /// A line's body, then its landmark `après ⇆t9` (Rule 4.3.f) when it has one.
    fn line(&self, h: &Header, b: &Body, seen: &mut BTreeSet<(Kind, String)>) -> String {
        let mut s = self.body(b, seen);
        if let Some(t) = &h.marks.after {
            let after_word = if self.g() { "après" } else { "apres" };
            s.push_str(&format!(" {after_word} {}{}", self.sym(Kind::Trace), self.id(t)));
        }
        s
    }

    fn speaker(&self, s: &Speaker) -> String {
        match s {
            Speaker::Human(h) => format!("humain {}", self.id(h)),
            Speaker::Machine(m) if !self.g() && m == "cœur" => "coeur".into(),
            Speaker::Machine(m) => m.clone(),
        }
    }

    /// A group's words as written, in the form asked (the keyboard form by the formateur of
    /// lot 2, which reads any text).
    fn free(&self, t: &str) -> String {
        if self.g() { crate::form::to_glyph(t) } else { crate::form::to_keyboard(t) }
    }

    /// A place's visible names, glued after its identifier (4.2.i).
    fn place_names(&self, h: &Header, id: &str) -> String {
        h.place_labels.iter().find(|(x, _)| x == id).map(|(_, ls)| ls.iter().map(|l| if self.g() { format!("«{l}»") } else { format!("\"{l}\"") }).collect()).unwrap_or_default()
    }

    pub fn header(&self, h: &Header) -> String {
        let mut s = format!("[{}", self.speaker(&h.from));
        // the staff's visible name and subtitle (4.2.i)
        for l in &h.labels {
            s.push_str(&if self.g() { format!("«{l}»") } else { format!("\"{l}\"") });
        }
        if let Some((arrow, to, bound)) = &h.to {
            let a = match (arrow, self.g()) {
                (Arrow::Call, true) => "→",
                (Arrow::Call, false) => "->",
                (Arrow::Listen, true) => "⇢",
                (Arrow::Listen, false) => "~>",
                (Arrow::Auth, true) => "⇒",
                (Arrow::Auth, false) => "=>",
                (Arrow::Forbidden, true) => "↛",
                (Arrow::Forbidden, false) => "-/>",
            };
            s.push_str(&format!(" {a} {}", self.speaker(to)));
            if let Some(b) = bound {
                let le = if self.g() { "≤" } else { "<=" };
                s.push_str(&format!(" {le}{}/{}{}", b.lines, b.every, b.unit));
            }
        }
        // the landmarks of a request (Rule 4.3.f): its bound, then where it reads
        if let Some(k) = h.marks.max_lines {
            s.push_str(&format!(" {}{k}lignes", self.le()));
        }
        if let Some(p) = h.marks.at_point {
            s.push_str(&format!(" au point {p}"));
        }
        if let Some(t) = h.marks.before {
            s.push_str(&format!(" avant {t}"));
        }
        if let Some(p) = &h.by {
            s.push_str(&format!(" par {p}"));
        }
        for w in &h.limits {
            s.push(' ');
            s.push_str(&self.free(w));
        }
        s.push(']');
        for p in &h.places {
            s.push_str(&match p {
                Place::Conversation(c) => format!(" [conversation {}{}]", self.id(c), self.place_names(h, c)),
                Place::Platform => " [plateforme]".to_string(),
                Place::Folder(d) if d.is_empty() => " [dossier]".to_string(),
                Place::Cabinet(c) => format!(" [cabinet {}{}]", self.id(c), self.place_names(h, c)),
                Place::Team(c) if self.g() => format!(" [équipe {}]", self.id(c)),
                Place::Team(c) => format!(" [equipe {}]", self.id(c)),
                Place::Folder(d) => format!(" [dossier {}{}]", self.id(d), self.place_names(h, d)),
                Place::Turn(t) => format!(" [tour {}]", self.id(t)),
                Place::Inner(x) if self.g() => format!(" [intérieur {}]", self.id(x)),
                Place::Inner(x) => format!(" [interieur {}]", self.id(x)),
            });
        }
        for g in &h.groups {
            s.push_str(&format!(" [{}]", self.free(&g.text())));
        }
        if let Some(r) = h.seal.rank {
            s.push_str(&format!(" [rang {r}]"));
        }
        if let Some(p) = h.seal.point {
            s.push_str(&format!(" [point {p}]"));
        }
        if let Some(p) = &h.seal.print {
            s.push_str(&format!(" [empreinte {p}]"));
        }
        if let Some(k) = &h.seal.key {
            let key_word = if self.g() { "clé" } else { "cle" };
            s.push_str(&format!(" [{key_word} {}]", self.id(k)));
        }
        if let Some(t) = h.seal.sealed {
            let w = if self.g() { "scellé" } else { "scelle" };
            s.push_str(&format!(" [{w} {t}]"));
        }
        if let Some(k) = &h.seal.replayed {
            let w = if self.g() { "rejoué" } else { "rejoue" };
            s.push_str(&format!(" [{w} {}]", self.id(k)));
        }
        s
    }
}
