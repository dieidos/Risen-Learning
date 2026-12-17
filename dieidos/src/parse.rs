//! Lines → [`Block`]. Both forms are read, even mixed in one line (CDC § 15 point 3);
//! anything outside the grammar is refused by its name, with its line and column.

use crate::rules::{check_block, check_body, check_header, Refused, MACHINES, PUBLIC_SPEAKERS};
use crate::syntax::*;
use std::collections::BTreeMap;

/// Parse a block of lines.
pub fn parse(text: &str) -> Result<Block, Refused> {
    parse_with(text, false)
}

/// Parse the lines of a named request (Rule 4.3.d): each is a request by construction — it carried a
/// hole or a `$param` before its parameters were set — so its landmarks (Rule 4.3.f) stand.
pub(crate) fn parse_requests(text: &str) -> Result<Block, Refused> {
    parse_with(text, true)
}

/// A landmark (Rule 4.3.f) rides a request only.
fn landmark_refused(n: usize) -> Refused {
    Refused::new("LINE_REFUSED", n, 1, "a landmark (`au point`, `avant`, `≤nlignes`, `après`) rides a request only")
}

fn parse_with(text: &str, requests: bool) -> Result<Block, Refused> {
    let mut block = Block::default();
    let mut names: BTreeMap<(Kind, String), String> = BTreeMap::new();
    let mut current: Option<Header> = None;
    // a header without a line yet: kept as a lone header unless a line comes under it (its index, its line)
    let mut lone: Option<(usize, usize)> = None;
    // a lone header that carries landmarks is not a request: refused
    let lone_marked = |block: &Block, lone: Option<(usize, usize)>| match lone {
        Some((at, ln)) if matches!(&block.items[at], Item::Header(h) if h.marks.in_header()) => Err(landmark_refused(ln)),
        _ => Ok(()),
    };
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        let mut cur = Cursor::new(line, n);
        if let Some(rest) = strip_any(line, &["¶", "##"]) {
            let id_end = rest
                .char_indices()
                .find(|(_, c)| c.is_whitespace())
                .map_or(rest.len(), |(j, _)| j);
            let id = ident(&rest[..id_end], n, 2)?;
            let text = rest[id_end..].trim_start().to_string();
            block.items.push(Item::Facing { id, text });
            continue;
        }
        if line.starts_with("[vocabulaire]") {
            block.items.push(vocabulary(&line["[vocabulaire]".len()..], n)?);
            continue;
        }
        let body_text: &str;
        if line.starts_with('[') && !line.starts_with("[-") {
            let (header, rest) = header(line, n)?;
            check_header(&header, n)?;
            lone_marked(&block, lone)?;
            lone = Some((block.items.len(), n));
            block.items.push(Item::Header(header.clone()));
            current = Some(header);
            body_text = rest;
        } else if line.starts_with(char::is_whitespace) {
            body_text = line;
        } else {
            return Err(Refused::new(
                "LINE_REFUSED",
                n,
                1,
                "a line opens with a header, an indent, `¶` or `[vocabulaire]`",
            ));
        }
        if body_text.trim().is_empty() {
            continue;
        }
        let Some(h) = current.clone() else {
            return Err(Refused::new("LINE_REFUSED", n, 1, "a line before any header"));
        };
        cur.pos = line.len() - body_text.len();
        let toks = cur.tokens()?;
        for t in &toks {
            if let Some((k, id, nm)) = t.named() {
                match names.get(&(k, id.clone())) {
                    Some(prev) if prev != nm => {
                        return Err(Refused::new(
                            "NAME_CONFLICT",
                            n,
                            t.col,
                            format!("{}{id} is already «{prev}»", k.glyph()),
                        ))
                    }
                    _ => {
                        names.insert((k, id.clone()), nm.clone());
                    }
                }
            }
        }
        let (toks, after) = split_after(toks);
        let body = body(&h, toks, n)?;
        let mut h = h;
        h.marks.after = after;
        // (4.3.f [Decided]): a listening has its bound only; `après ⇆t` is a request's
        if h.marks.after.is_some() && matches!(h.to, Some((Arrow::Listen, _, _))) {
            return Err(Refused::new("LINE_REFUSED", n, 1, "a listening (`⇢`) has its bound only: `après ⇆t` rides a request (`→`)"));
        }
        if !h.marks.is_empty() && !requests && !body_has_hole(&body) {
            return Err(landmark_refused(n));
        }
        check_body(&h, &body, n)?;
        if let Some((at, _)) = lone.take() {
            block.items.remove(at);
        }
        block.items.push(Item::Line { header: h, body });
    }
    lone_marked(&block, lone)?;
    block.names = names;
    check_block(&block)?;
    Ok(block)
}

pub(crate) fn strip_any<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| s.strip_prefix(p))
}

// ─── Identifiers ────────────────────────────────────────────────────────────────────

/// `( lettre | chiffre ) { lettre | chiffre | "-" }`, letters Latin or Greek lower-case; `'th` = θ. A digit may
/// lead: the keeper's identifier travels as it is (`(T)13`, a token, a UUID) — an identifier always follows its
/// symbol, so it is never read as a number.
pub fn ident(s: &str, line: usize, col: usize) -> Result<String, Refused> {
    // a qualified identifier, `cabinet/name` (C.3: IDENT = (NAME/)?NAME): each side a name
    if let Some((a, b)) = s.split_once('/') {
        return Ok(format!("{}/{}", ident(a, line, col)?, ident(b, line, col)?));
    }
    let bad = |m: &str| Err(Refused::new("LINE_REFUSED", line, col, format!("identifier `{s}`: {m}")));
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\'' {
            let code: String = it.by_ref().take(2).collect();
            match GREEK.iter().find(|(_, k)| *k == code) {
                Some((g, _)) => out.push(*g),
                None => return bad("unknown Greek code"),
            }
        } else if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || is_greek(c) {
            out.push(c);
        } else {
            return bad("letters, digits and `-` only");
        }
    }
    let first = out.chars().next();
    if !first.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || is_greek(c)) {
        return bad("starts with a letter or a digit");
    }
    if out.ends_with('-') {
        return bad("ends with a letter or a digit");
    }
    Ok(out)
}

pub fn is_greek(c: char) -> bool {
    GREEK.iter().any(|(g, _)| *g == c)
}

// ─── Tokens ─────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
enum T {
    Hole,
    Equals,
    Refusal,
    Withdrawal,
    Degree(u8),
    /// `=?` (v33).
    DegreeHole,
    Valid(Option<String>),
    /// `✗h` (keyboard `-h`) — a refusal by name.
    Refuse(String),
    /// `∅h` (keyboard `0h`) — a withdrawal by name.
    Withdraw(String),
    Frame(String),
    Word(Word),
    /// `après` (keyboard `apres`) — a landmark: resume after an act (Rule 4.3.f).
    After,
    /// `≤3sauts` (keyboard `<=3sauts`) — the provenance's bound (Rule 4.3.f).
    Hops(u32),
    /// A symbol: kind, identifier (None = absent, Some(Hole) = `?`), name, `:` part, `!` act; a
    /// Threshold's bound glued to it (`⇅e1≤2026-12-01`).
    Sym {
        kind: Kind,
        id: Option<Slot<String>>,
        name: Option<String>,
        colon: Option<Colon>,
        act: Option<String>,
        bound: Option<(bool, String)>,
    },
    /// `issue:won` — the outcome of a folder (Rule 4.1.i).
    Outcome(String),
    Count(String, u64, Option<String>),
    WithdrawWithin(String, String),
    NamedAct(String),
    /// `120€`, `2j`, `2026-10-16T15:00` — a magnitude or a date (C.7).
    Amount(String),
    /// `palindrome:humain-agent` — the Reversibility between two parties (6.4), the pair as written.
    Palindrome(String),
}

#[derive(Debug, Clone)]
enum Colon {
    Action(Slot<u8>),
    Word(Word),
    /// A word that carries its « si » (`à-voir(1,3)/si:yes`).
    WordCondition(Word, String),
    /// `=3` — a level on a Modality.
    Level(u8),
    /// `:7=2` — an Action and its degree, glued.
    ActionDegree(Slot<u8>, u8),
}

#[derive(Debug, Clone)]
pub(crate) struct Tok {
    t: T,
    col: usize,
}

impl Tok {
    pub(crate) fn col(&self) -> usize {
        self.col
    }
    pub(crate) fn named(&self) -> Option<(Kind, &String, &String)> {
        match &self.t {
            T::Sym {
                kind,
                id: Some(Slot::Given(id)),
                name: Some(n),
                ..
            } => Some((*kind, id, n)),
            _ => None,
        }
    }
}

pub(crate) struct Cursor<'a> {
    s: &'a str,
    pub(crate) pos: usize,
    line: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(s: &'a str, line: usize) -> Self {
        Cursor { s, pos: 0, line }
    }
    fn col(&self, byte: usize) -> usize {
        self.s[..byte].chars().count() + 1
    }
    /// Split the body into words, a name in quotes counting as part of its word.
    pub(crate) fn tokens(&mut self) -> Result<Vec<Tok>, Refused> {
        let mut out = Vec::new();
        let b = self.s;
        loop {
            while self.pos < b.len() && b[self.pos..].starts_with(char::is_whitespace) {
                self.pos += b[self.pos..].chars().next().unwrap().len_utf8();
            }
            if self.pos >= b.len() {
                break;
            }
            let start = self.pos;
            if b[start..].starts_with("[compte ") {
                self.pos = start + b[start..].find(']').ok_or_else(|| Refused::new("LINE_REFUSED", self.line, self.col(start), "unclosed counter"))? + 1;
            }
            let mut quote: Option<char> = None;
            while self.pos < b.len() {
                let c = b[self.pos..].chars().next().unwrap();
                match quote {
                    Some(q) if c == q => quote = None,
                    Some(_) => {}
                    None if c == '«' => quote = Some('»'),
                    None if c == '"' => quote = Some('"'),
                    None if c.is_whitespace() => break,
                    None => {}
                }
                self.pos += c.len_utf8();
            }
            if quote.is_some() {
                return Err(Refused::new("NAME_INVALID", self.line, self.col(start), "an unclosed name"));
            }
            let word = &b[start..self.pos];
            out.push(Tok {
                t: self.token(word, self.col(start))?,
                col: self.col(start),
            });
        }
        Ok(out)
    }

    fn token(&self, w: &str, col: usize) -> Result<T, Refused> {
        let n = self.line;
        let refuse = |code: &str, m: String| Err(Refused::new(code, n, col, m));
        if let Some(field) = w.strip_prefix("[compte ").and_then(|s| s.strip_suffix(']')) {
            let (name, count) = field.split_once('=').ok_or_else(|| Refused::new("LINE_REFUSED", n, col, "a counter names its count"))?;
            // v26 (4.2.j [Proposed]): an inherited count carries its source after `@`
            let (count, source) = match count.split_once('@') {
                Some((c, s)) => (c, Some(s.to_string())),
                None => (count, None),
            };
            let count = count.parse::<u64>().map_err(|_| Refused::new("LINE_REFUSED", n, col, "a count is a natural number"))?;
            return Ok(T::Count(ident(name, n, col)?, count, source));
        }
        if let Some(act) = w.strip_prefix('!') {
            if !act_known(act) { return refuse("ZDR_FIELD_REFUSED", format!("unknown named act {act}")); }
            return Ok(T::NamedAct(act_name(act).to_string()));
        }
        if w == "?" {
            return Ok(T::Hole);
        }
        if w == "✗" || w == "-" { return Ok(T::Refusal); }
        if w == "∅" || w == "0" { return Ok(T::Withdrawal); }
        if w == "=" {
            return Ok(T::Equals);
        }
        if w == "après" || w == "apres" {
            return Ok(T::After);
        }
        if let Some(k) = strip_any(w, &["≤", "<="]).and_then(|r| r.strip_suffix("sauts")) {
            return match k.parse::<u32>() {
                Ok(v) if !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()) => Ok(T::Hops(v)),
                _ => refuse("LINE_REFUSED", format!("`{w}`: `≤3sauts`")),
            };
        }
        if w == "=?" {
            return Ok(T::DegreeHole);
        }
        if let Some(d) = w.strip_prefix('=') {
            return match d.parse::<u8>() {
                Ok(v) if v <= MAX_DEGREE => Ok(T::Degree(v)),
                Ok(_) => refuse("DEGREE_OUT_OF_RANGE", format!("degree `{d}`: 0 to {MAX_DEGREE}")),
                Err(_) => refuse("LINE_REFUSED", format!("`{w}`")),
            };
        }
        if let Some(r) = strip_any(w, &["✓", "+"]) {
            // `✓?` asks who validates (a voice's request)
            return Ok(T::Valid(if r.is_empty() { None } else if r == "?" { Some("?".into()) } else { Some(ident(r, n, col)?) }));
        }
        // ✗h and ∅h (4.1.c, 6.1.b); at the keyboard `-h` and `0h`, a name right after the mark
        let named = |r: &str| r.starts_with(|c: char| c.is_ascii_lowercase());
        if let Some(r) = w.strip_prefix('✗').or_else(|| w.strip_prefix('-').filter(|r| named(r))) {
            return Ok(T::Refuse(ident(r, n, col)?));
        }
        if let Some(r) = w.strip_prefix('∅').or_else(|| w.strip_prefix('0').filter(|r| named(r))) {
            if let Some((by, duration)) = r.split_once('≤').or_else(|| r.split_once("<=")) {
                let digits = duration.trim_end_matches(char::is_alphabetic);
                let unit = &duration[digits.len()..];
                if digits.parse::<u64>().is_err() || !matches!(unit, "s" | "min" | "h") {
                    return refuse("LINE_REFUSED", "invalid withdrawal window".into());
                }
                return Ok(T::WithdrawWithin(ident(by, n, col)?, duration.to_string()));
            }
            return Ok(T::Withdraw(ident(r, n, col)?));
        }
        // a magnitude or a date: digits first, then the decimal comma, then a free unit (C.7) —
        // after the measures, since `0h` is always ∅h (4.1.h bis)
        if w.starts_with(|c: char| c.is_ascii_digit()) && is_amount(w) {
            return Ok(T::Amount(w.to_string()));
        }
        if let Some(m) = w.strip_prefix(crate::palindrome::PREFIX).filter(|m| crate::palindrome::Pair::from_name(m).is_some()) {
            return Ok(T::Palindrome(m.to_string()));
        }
        if let Some(o) = w.strip_prefix("issue:") {
            return match o {
                "won" | "lost" | "abandoned" | "?" => Ok(T::Outcome(o.to_string())),
                _ => refuse("LINE_REFUSED", format!("`{w}`: issue:won, issue:lost or issue:abandoned")),
            };
        }
        if w.len() > 2 && w.starts_with('|') && w.ends_with('|') {
            return Ok(T::Frame(ident(&w[1..w.len() - 1], n, col)?));
        }
        if let Some(word) = word(w, n, col)? {
            return Ok(T::Word(word));
        }
        // the longest symbol first: `(T)` before nothing, `[-` before `[`
        for (kind, g, k, _) in SYMBOLS {
            if let Some(rest) = strip_any(w, &[g, k]) {
                return self.symbol(kind, rest, col);
            }
        }
        refuse("LINE_REFUSED", format!("`{w}` is not in the grammar"))
    }

    fn symbol(&self, kind: Kind, rest: &str, col: usize) -> Result<T, Refused> {
        let n = self.line;
        // a Threshold's bound, glued after its identifier: `⇅e1≤2026-12-01`, `⇅θ2≥4questions`
        let mut bound = None;
        let mut rest = rest;
        if kind == Kind::Threshold {
            if let Some((i, m)) = ["≤", "≥", "<=", ">="].iter().filter_map(|m| rest.find(m).map(|i| (i, *m))).min() {
                let v = &rest[i + m.len()..];
                if v.is_empty() || v.chars().any(char::is_whitespace) {
                    return Err(Refused::new("LINE_REFUSED", n, col, "a bound carries its value: `⇅e≤2026-12-01`"));
                }
                bound = Some((m == "≥" || m == ">=", v.to_string()));
                rest = &rest[..i];
            }
        }
        // identifier, up to a name, `:` or `!`
        let end = rest.find(['«', '"', ':', '!']).unwrap_or(rest.len());
        let (id_s, mut rest) = rest.split_at(end);
        let id = match id_s {
            "" => None,
            "?" => Some(Slot::Hole),
            // `▽*` — every Modality, on a path (4.3.e)
            "*" if kind == Kind::Modality => Some(Slot::Given("*".into())),
            s => Some(Slot::Given(ident(s, n, col)?)),
        };
        let mut name = None;
        if let Some(open) = rest.chars().next().filter(|c| *c == '«' || *c == '"') {
            let close = if open == '«' { '»' } else { '"' };
            let inner = &rest[open.len_utf8()..];
            let Some(j) = inner.find(close) else {
                return Err(Refused::new("NAME_INVALID", n, col, "an unclosed name"));
            };
            let nm = &inner[..j];
            let len = nm.chars().count();
            if len == 0 || len > 80 || nm.contains(['«', '»', '"']) {
                return Err(Refused::new("NAME_INVALID", n, col, "a name has 1 to 80 characters, no quotes"));
            }
            if id.is_none() {
                return Err(Refused::new("NAME_INVALID", n, col, "a name follows an identifier"));
            }
            name = Some(nm.to_string());
            rest = &inner[j + close.len_utf8()..];
        }
        let mut colon = None;
        let mut act = None;
        if let Some(after) = rest.strip_prefix(':') {
            let (c, tail) = after.split_at(after.find('!').unwrap_or(after.len()));
            colon = Some(if kind.is_junction() {
                let (c, conditions) = match c.split_once("/si:") {
                    // `yes:7×2`, at the keyboard `yes:7x2` (× between two digits, annexe B): kept in glyphs
                    Some((w, s)) if !s.is_empty() => (w, Some(match s.strip_prefix("yes:").and_then(|r| r.split_once('x')) {
                        Some((a, b)) if !a.is_empty() && !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit()) => format!("yes:{a}×{b}"),
                        _ => s.to_string(),
                    })),
                    _ => (c, None),
                };
                match (word(c, n, col)?, conditions) {
                    (Some(w), None) => Colon::Word(w),
                    (Some(w), Some(s)) => Colon::WordCondition(w, s),
                    (None, None) if c.len() == 2 && c.starts_with('=') && (b'0'..=b'4').contains(&c.as_bytes()[1]) => Colon::Level(c.as_bytes()[1] - b'0'),
                    _ => return Err(Refused::new("LINE_REFUSED", n, col, format!("`{c}` is not a word"))),
                }
            } else if c == "?" {
                Colon::Action(Slot::Hole)
            } else if let Some((a, d)) = c.split_once('=').filter(|(a, d)| !a.is_empty() && d.len() == 1 && d.bytes().all(|b| (b'0'..=b'4').contains(&b))) {
                // `⇅θ:7=2` — an Action and its degree, glued (4.1.d): the degree goes with the fields
                match a.parse::<u8>() {
                    Ok(k) if (1..=ACTIONS).contains(&k) => Colon::ActionDegree(Slot::Given(k), d.as_bytes()[0] - b'0'),
                    _ => return Err(Refused::new("ACTION_OUT_OF_RANGE", n, col, format!("Action `{a}`: 1 to {ACTIONS}"))),
                }
            } else {
                match c.parse::<u8>() {
                    Ok(a) if (1..=ACTIONS).contains(&a) => Colon::Action(Slot::Given(a)),
                    Ok(_) => return Err(Refused::new("ACTION_OUT_OF_RANGE", n, col, format!("Action `{c}`: 1 to {ACTIONS}"))),
                    Err(_) => return Err(Refused::new("ACTION_OUT_OF_RANGE", n, col, format!("Action `{c}`: a number, never a name"))),
                }
            });
            rest = tail;
        }
        if let Some(a) = rest.strip_prefix('!') {
            if !act_known(a) {
                return Err(Refused::new("ZDR_FIELD_REFUSED", n, col, format!("`!{a}` is not a named act")));
            }
            act = Some(a.to_string());
            rest = "";
        }
        if !rest.is_empty() {
            return Err(Refused::new("LINE_REFUSED", n, col, format!("`{rest}` after a symbol")));
        }
        Ok(T::Sym { kind, id, name, colon, act, bound })
    }
}

/// `sûr(1,3)` · `à-voir` or `à-voir(2,4)` · `silence@…` · `indisponible@…` — or their codes `sure`, `to_see`,
/// `silence`, `unreadable` (7.0.0). The sources are glued after [`SOURCE_MARK`] (D6): an alert's on `à-voir(2,4)@refused_p,ceiling`,
/// a silence's (mandatory) on `silence@nothing_elected`, a cause (mandatory) on `indisponible@outage`; `sûr` carries
/// none. An old `main-levée(2,4)` / `raised_hand(2,4)` is READ as `à-voir(2,4)@refused`; it is never written again.
pub(crate) fn word(w: &str, n: usize, col: usize) -> Result<Option<Word>, Refused> {
    let Some((head, tail)) = w.split_once(SOURCE_MARK) else {
        let word = bare_word(w, n, col)?;
        if let Some(Word::Silence(s) | Word::Unreadable(s)) = &word {
            if s.is_empty() {
                // v35 (13 c): a bare word is a filter; the analysis, which judges first, refuses it anywhere else
                return Ok(Some(Word::Filter(if matches!(word, Some(Word::Silence(_))) { "silence" } else { "unreadable" }.into())));
            }
        }
        return Ok(word);
    };
    let Some(word) = bare_word(head, n, col)? else {
        return Ok(None);
    };
    let bad = |m: String| Err(Refused::new("LINE_REFUSED", n, col, m));
    let mut sources = Vec::new();
    for c in tail.split(SOURCE_SEP) {
        let Some(s) = Source::from_code(c) else {
            return bad(format!("`{c}` is not a source"));
        };
        if sources.contains(&s) {
            return bad(format!("the source `{c}` twice"));
        }
        sources.push(s);
    }
    if tail.is_empty() {
        return bad(format!("`{w}`: a source after `{SOURCE_MARK}`"));
    }
    let wrong = |k: SourceKind, what: &str| sources.iter().find(|s| s.kind() != k).map(|s| format!("`{}` is not {what}", s.code()));
    match word {
        Word::ToSee(r, legacy) if legacy.is_empty() => {
            if let Some(m) = wrong(SourceKind::Alert, "an alert's source") {
                return bad(m);
            }
            // `refused` (a lane's source) only ever stands alone (§ 6.19)
            if sources.len() > 1 && sources.contains(&Source::Refused) {
                return bad("`refused` stands alone, never with another source".into());
            }
            // the alert's sources follow the wire order: P, C, E, ceiling, confrontation (§ 6.19)
            if sources.windows(2).any(|p| p[0].wire_rank() >= p[1].wire_rank()) {
                return bad("sources hors de l'ordre du fil (refused_p, refused_c, lanes_e, ceiling, delegation_confront)".into());
            }
            // an alert carries its reason; a plain « Peut-être, si… » without a reason never carries a source
            if r.is_none() {
                return Err(Refused::new("REASON_MISSING", n, col, format!("`{head}`: an alert carries its reason")));
            }
            Ok(Some(Word::ToSee(r, sources)))
        }
        Word::Silence(_) => match wrong(SourceKind::Silence, "a silence's source") {
            Some(m) => bad(m),
            None => Ok(Some(Word::Silence(sources))),
        },
        Word::Unreadable(_) => match wrong(SourceKind::Unavailable, "a cause of an unavailable reading") {
            Some(m) => bad(m),
            None => Ok(Some(Word::Unreadable(sources))),
        },
        _ => bad(format!("`{head}` carries no source")),
    }
}

fn bare_word(w: &str, n: usize, col: usize) -> Result<Option<Word>, Refused> {
    if w == "à-voir" || w == "to_see" {
        return Ok(Some(Word::ToSee(None, vec![])));
    }
    if w == "silence" {
        return Ok(Some(Word::Silence(vec![])));
    }
    if w == "indisponible" || w == "unreadable" {
        return Ok(Some(Word::Unreadable(vec![])));
    }
    for nm in ["silence", "indisponible", "unreadable"] {
        if w.strip_prefix(nm).is_some_and(|r| r.starts_with('(')) {
            return Err(Refused::new("LINE_REFUSED", n, col, format!("`{nm}` carries no reason")));
        }
    }
    // (names, its reason is required, the word it makes)
    type Make = fn(u32, u32) -> Word;
    let kinds: [([&str; 2], bool, Make); 3] = [
        (["sûr", "sure"], true, |a, b| Word::Sure(a, b)),
        (["à-voir", "to_see"], false, |a, b| Word::ToSee(Some((a, b)), vec![])),
        (["main-levée", "raised_hand"], true, |a, b| Word::ToSee(Some((a, b)), vec![Source::Refused])),
    ];
    for (names, required, make) in kinds {
        for nm in names {
            if w == nm && required {
                // v35 (13 c): `sûr` bare is a filter of a path with a hole; the analysis refuses it anywhere else
                if names[0] == "sûr" {
                    return Ok(Some(Word::Filter("sure".into())));
                }
                return Err(Refused::new("REASON_MISSING", n, col, format!("`{nm}` carries its reason")));
            }
            if let Some(r) = w.strip_prefix(nm).and_then(|r| r.strip_prefix('(')) {
                let Some(inner) = r.strip_suffix(')') else {
                    return Err(Refused::new("LINE_REFUSED", n, col, format!("`{w}`")));
                };
                let mut it = inner.split(',').map(|x| x.trim().parse::<u32>());
                let (Some(Ok(a)), Some(Ok(b)), None) = (it.next(), it.next(), it.next()) else {
                    return Err(Refused::new("LINE_REFUSED", n, col, format!("the reason `{inner}`")));
                };
                return Ok(Some(make(a, b)));
            }
        }
    }
    Ok(None)
}

// ─── The body ───────────────────────────────────────────────────────────────────────

fn end(t: &Tok, n: usize) -> Result<End, Refused> {
    match &t.t {
        T::Hole => Ok(End::Hole),
        T::Sym { kind, id: Some(id), colon: None, act: None, .. } if !kind.is_edge() => {
            Ok(End::Ref(Ref { kind: *kind, id: id.clone() }))
        }
        _ => Err(Refused::new("LINE_REFUSED", n, t.col, "a node or a junction stands here")),
    }
}

fn plain_ref(t: &Tok, n: usize) -> Result<Ref, Refused> {
    match &t.t {
        T::Sym { kind, id: Some(id), colon: None, act: None, .. } => Ok(Ref { kind: *kind, id: id.clone() }),
        _ => Err(Refused::new("LINE_REFUSED", n, t.col, "a symbol and its identifier stand here")),
    }
}

fn given_id(t: &Tok, n: usize) -> Result<String, Refused> {
    match plain_ref(t, n)?.id {
        Slot::Given(s) => Ok(s),
        Slot::Hole => Err(Refused::new("LINE_REFUSED", n, t.col, "no hole here")),
    }
}

/// A field's identifier, or `?` — a hole where the field stands (`⇆?`: which act of origin?).
fn field_id(t: &Tok, n: usize) -> Result<String, Refused> {
    match plain_ref(t, n)?.id {
        Slot::Given(s) => Ok(s),
        Slot::Hole => Ok(HOLE.to_string()),
    }
}

/// `… après ⇆t9` (Rule 4.3.f): the landmark at the end of a body, taken off it — its trace's identifier.
/// Anywhere else, `après` is refused where it stands.
pub(crate) fn split_after(mut toks: Vec<Tok>) -> (Vec<Tok>, Option<String>) {
    let k = toks.len();
    if k >= 3 && matches!(toks[k - 2].t, T::After) {
        if let T::Sym { kind: Kind::Trace, id: Some(Slot::Given(id)), name: None, colon: None, act: None, bound: None } = &toks[k - 1].t {
            let id = id.clone();
            toks.truncate(k - 2);
            return (toks, Some(id));
        }
    }
    (toks, None)
}

pub(crate) fn body(h: &Header, toks: Vec<Tok>, n: usize) -> Result<Body, Refused> {
    let first = &toks[0];
    let refuse = |col: usize, m: &str| Err(Refused::new("LINE_REFUSED", n, col, m.to_string()));
    let is_kind = |t: &Tok, f: fn(Kind) -> bool| matches!(&t.t, T::Sym { kind, .. } if f(*kind));
    match &first.t {
        T::Refusal if toks.len() == 1 => Ok(Body::Refusal),
        T::Withdrawal if toks.len() == 1 => Ok(Body::Withdrawal),
        T::Valid(None) if toks.len() == 1 => {
            let _ = h;
            Ok(Body::Validation)
        }
        T::Frame(frame) => {
            if toks.len() != 3 || !matches!(toks[1].t, T::Equals) {
                return refuse(first.col, "`|d| = ⇅θd`");
            }
            match &toks[2].t {
                T::Sym { kind: Kind::Threshold, id: Some(Slot::Given(id)), colon: None, .. } => {
                    Ok(Body::Intensification { frame: frame.clone(), threshold: id.clone() })
                }
                _ => refuse(toks[2].col, "a frame is read as a Threshold"),
            }
        }
        T::Sym { kind, .. } if kind.is_junction() => {
            // the Pocket's turn: `▽goals ⇆:3 [✓]`
            if *kind == Kind::Modality
                && toks.len() >= 2
                && matches!(&toks[1].t, T::Sym { kind: Kind::Trace, id: None, .. })
            {
                let modality = given_id(first, n)?;
                let T::Sym { colon: Some(Colon::Action(Slot::Given(a))), act: None, .. } = &toks[1].t else {
                    return refuse(toks[1].col, "a turn proposes one Action");
                };
                let kept = match toks.get(2).map(|t| &t.t) {
                    None => false,
                    Some(T::Valid(None)) if toks.len() == 3 => true,
                    _ => return refuse(toks[2].col, "a turn ends with its Action, or `✓`"),
                };
                return Ok(Body::Turn { modality, action: *a, kept, turn: None });
            }
            let head = plain_ref(first, n)?;
            if head.kind == Kind::Friction && h.asks.is_some() && toks.len() == 4
                && toks[1..3].iter().any(|t| matches!(t.t, T::Hole))
            {
                let witnesses = [end(&toks[1], n)?, end(&toks[2], n)?];
                let idea = plain_ref(&toks[3], n)?;
                if idea.kind != Kind::Idea || witnesses.iter().any(|w| w.kind().is_some_and(|k| k != Kind::Agent)) {
                    return refuse(first.col, "a Friction asks for two witnesses and an Idea");
                }
                return Ok(Body::FrictionQuery { head, witnesses, idea });
            }
            // a measure on the branch ends the line (4.1.c): ✓h, ✗h, ∅h
            let (rest, measure) = match toks.last().map(|t| &t.t) {
                Some(T::Valid(Some(v))) if toks.len() > 1 => (&toks[1..toks.len() - 1], Some(Qual::ValidatedBy(v.clone()))),
                Some(T::Refuse(v)) if toks.len() > 1 => (&toks[1..toks.len() - 1], Some(Qual::RefusedBy(v.clone()))),
                Some(T::Withdraw(v)) if toks.len() > 1 => (&toks[1..toks.len() - 1], Some(Qual::WithdrawnBy(v.clone()))),
                // `▽m ?` — what a Modality gathers, asked (4.3.d): the hole ends the line, as a measure would
                Some(T::Hole) if toks.len() > 1 => (&toks[1..toks.len() - 1], Some(Qual::Hole)),
                _ => (&toks[1..], None),
            };
            let branches = rest.iter().map(|t| plain_ref(t, n)).collect::<Result<Vec<_>, _>>()?;
            Ok(Body::Junction { head, branches, measure })
        }
        // the provenance (Rule 4.3.f): `? ⇆? ⇆t1 ≤3sauts`, its bound mandatory
        T::Hole
            if toks.len() >= 3
                && matches!(&toks[1].t, T::Sym { kind: Kind::Trace, id: Some(Slot::Hole), name: None, colon: None, act: None, bound: None })
                && matches!(&toks[2].t, T::Sym { kind: Kind::Trace, id: Some(Slot::Given(_)), name: None, colon: None, act: None, bound: None }) =>
        {
            let T::Sym { id: Some(Slot::Given(trace)), .. } = &toks[2].t else { unreachable!() };
            match toks.get(3).map(|t| &t.t) {
                Some(T::Hops(k)) if toks.len() == 4 => Ok(Body::Provenance { trace: trace.clone(), hops: *k }),
                None => refuse(toks[2].col, "the provenance carries its bound: `? ⇆? ⇆t1 ≤3sauts`"),
                Some(_) => refuse(toks[3].col, "the provenance ends with its bound: `? ⇆? ⇆t1 ≤3sauts`"),
            }
        }
        T::Hole | T::Sym { .. } => {
            let from = end(first, n)?;
            if toks.len() == 1 {
                if !from.has_hole() {
                    return refuse(first.col, "a node alone is a request: `Ⓨ?`");
                }
                return Ok(Body::Single(from));
            }
            let second = &toks[1];
            if let (End::Ref(node), T::NamedAct(act)) = (&from, &second.t) {
                if node.kind == Kind::Agent && toks.len() == 2 {
                    return Ok(Body::NodeAct { node: node.clone(), act: act.clone() });
                }
            }
            // a Skill at the start of a path (`Ⓨso ⊐suivi ▽stha:sûr(2,5)`): what the path says of
            // the Skill, not an edge (4.3.e)
            let path_of_skill = matches!(&second.t, T::Sym { kind: Kind::Skill, id: Some(Slot::Given(_)), colon: None, act: None, .. })
                && toks.len() >= 3
                && toks[2..].iter().all(|t| matches!(&t.t, T::Sym { kind: Kind::Modality, colon: Some(Colon::Word(_) | Colon::WordCondition(..) | Colon::Level(_)), .. }));
            if is_kind(second, Kind::is_edge) && !path_of_skill {
                let T::Sym { kind, id, colon, act, bound, .. } = &second.t else { unreachable!() };
                let mut glued_degree = None;
                let action = match colon {
                    None => None,
                    Some(Colon::Action(a)) => Some(a.clone()),
                    Some(Colon::ActionDegree(a, d)) => {
                        glued_degree = Some(*d);
                        Some(a.clone())
                    }
                    Some(Colon::Word(_) | Colon::WordCondition(..) | Colon::Level(_)) => return refuse(second.col, "an edge carries an Action"),
                };
                let edge = Edge { kind: *kind, id: id.clone(), action, act: act.clone() };
                if *kind == Kind::Perspective {
                    if toks.len() != 2 {
                        return refuse(toks[2].col, "a Perspective arrives on nothing");
                    }
                    return Ok(Body::Edge { from, edge, to: None, quals: vec![], word: None });
                }
                let Some(third) = toks.get(2) else {
                    return Err(Refused::new("EDGE_PAIR_REFUSED", n, second.col, "an edge arrives somewhere"));
                };
                let to = end(third, n)?;
                let mut quals = Vec::new();
                if let Some((ge, v)) = bound {
                    quals.push(Qual::Bound { ge: *ge, value: v.clone() });
                }
                // the glued degree stands with the fields, at its rank
                let glued = glued_degree.map(Qual::Degree);
                let mut word_ = None;
                let mut last: Option<u8> = None;
                for (j, t) in toks[3..].iter().enumerate() {
                    let q = match &t.t {
                        T::Hole => Qual::Hole,
                        T::Degree(d) => Qual::Degree(*d),
                        T::DegreeHole => Qual::DegreeHole,
                        T::Valid(Some(v)) => Qual::ValidatedBy(v.clone()),
                        T::Refuse(v) => Qual::RefusedBy(v.clone()),
                        T::Withdraw(v) => Qual::WithdrawnBy(v.clone()),
                        T::Count(name, value, source) if *kind == Kind::Skill => Qual::Count { name: name.clone(), value: *value, source: source.clone() },
                        T::WithdrawWithin(by, duration) if *kind == Kind::Skill => Qual::WithdrawWithin { by: by.clone(), duration: duration.clone() },
                        T::Outcome(o) => Qual::Outcome(o.clone()),
                        T::Amount(a) => Qual::Amount(a.clone()),
                        T::Palindrome(m) => Qual::Palindrome(m.clone()),
                        // the decision word ends the line — or stands before the palindrome (6.4)
                        T::Word(w) if j + 3 == toks.len() - 1 || (j + 3 == toks.len() - 2 && matches!(toks.last().map(|t| &t.t), Some(T::Palindrome(_)))) => {
                            word_ = Some(w.clone());
                            continue;
                        }
                        T::After | T::Hops(_) => {
                        return refuse(t.col, "`après ⇆t` ends a request; `≤ksauts` ends a provenance")
                    }
                    T::Sym { name: Some(_), .. } => {
                            return Err(Refused::new("NAME_INVALID", n, t.col, "a field refers to an instance; its name goes where it first appears"))
                        }
                        T::Sym { kind: Kind::Agent, .. } if *kind == Kind::Skill => Qual::Partner(field_id(t, n)?),
                        T::Sym { kind: Kind::Modality, .. } if *kind == Kind::Skill => Qual::Modality(field_id(t, n)?),
                        T::Sym { kind: Kind::Idea, .. } => Qual::IdeaRef(field_id(t, n)?),
                        T::Sym { kind: Kind::Skill, .. } => Qual::Skill(field_id(t, n)?),
                        T::Sym { kind: Kind::Trace, .. } => Qual::Origin(field_id(t, n)?),
                        _ => return Err(Refused::new("ZDR_FIELD_REFUSED", n, t.col, "a field outside the closed list")),
                    };
                    if let Some(r) = q.rank() {
                        if last.is_some_and(|l| r <= l) {
                            return refuse(t.col, "the fields follow the grammar's order: Ⓣ ⊐ ⇆ = ✓");
                        }
                        last = Some(r);
                    }
                    quals.push(q);
                }
                if let Some(g) = glued {
                    let at = quals.iter().position(|q| q.rank().is_some_and(|r| r > 3)).unwrap_or(quals.len());
                    quals.insert(at, g);
                }
                return Ok(Body::Edge { from, edge, to: Some(to), quals, word: word_ });
            }
            // what a path says (of an Idea, or of a Skill)
            let idea = match &second.t {
                T::Sym { kind: Kind::Skill, id: Some(Slot::Given(s)), .. } if path_of_skill => End::Ref(Ref { kind: Kind::Skill, id: Slot::Given(s.clone()) }),
                _ => end(second, n)?,
            };
            if toks.len() == 3 && matches!(toks[2].t, T::Hole) {
                return Ok(Body::Prediction { agent: from, idea, words: vec![], ask: true, conditions: vec![], levels: vec![] });
            }
            let (mut words, mut conditions, mut levels) = (Vec::new(), Vec::new(), Vec::new());
            for t in &toks[2..] {
                match &t.t {
                    T::Sym { kind: Kind::Modality, id: Some(Slot::Given(m)), colon: Some(Colon::Word(w)), .. } => {
                        words.push((m.clone(), w.clone()))
                    }
                    T::Sym { kind: Kind::Modality, id: Some(Slot::Given(m)), colon: Some(Colon::WordCondition(w, s)), .. } => {
                        words.push((m.clone(), w.clone()));
                        conditions.push((m.clone(), s.clone()));
                    }
                    T::Sym { kind: Kind::Modality, id: Some(Slot::Given(m)), colon: Some(Colon::Level(k)), .. } => levels.push((m.clone(), *k)),
                    // v35 (13 c): the Modality asked of a path, its word a filter (`▽?:sûr`) — named « ? », as a hole
                    T::Sym { kind: Kind::Modality, id: Some(Slot::Hole), colon: Some(Colon::Word(w)), .. } if matches!(w, Word::Filter(_)) => {
                        words.push(("?".into(), w.clone()))
                    }
                    _ => return refuse(t.col, "a path says one word per Modality: `▽m:sûr(1,3)`"),
                }
            }
            // v35 (13 c): a bare word is a filter only on a path with a hole; anywhere else it lacks its reason (or its
            // source), refused by name as before
            let holed = matches!(from, End::Hole) || matches!(&from, End::Ref(r) if r.id.is_hole())
                || matches!(idea, End::Hole) || matches!(&idea, End::Ref(r) if r.id.is_hole())
                || words.iter().any(|(m, _)| m == "?");
            if !holed {
                if let Some((_, Word::Filter(c))) = words.iter().find(|(_, w)| matches!(w, Word::Filter(_))) {
                    let msg = match c.as_str() {
                        "sure" => "`sûr` carries its reason".to_string(),
                        "silence" => "`silence` carries its source".to_string(),
                        _ => "`indisponible` carries its source".to_string(),
                    };
                    return Err(Refused::new("REASON_MISSING", n, second.col, msg));
                }
            }
            if words.is_empty() && levels.is_empty() {
                return refuse(second.col, "a line without an edge says what a path says");
            }
            Ok(Body::Prediction { agent: from, idea, words, ask: false, conditions, levels })
        }
        _ => refuse(first.col, "a line opens with a node, a junction, `?`, `✓` or `|frame|`"),
    }
}

// ─── The header ─────────────────────────────────────────────────────────────────────

pub(crate) fn header(line: &str, n: usize) -> Result<(Header, &str), Refused> {
    let mut groups: Vec<(&str, usize)> = Vec::new();
    let mut rest = line;
    loop {
        let trimmed = rest.trim_start();
        // a body never opens with `[` (it opens with a node, a junction, `?`, `✓` or `|`),
        // so `[-` here is a Perspective only after a node: the header ends at the first non-`[`
        if !trimmed.starts_with('[') || trimmed.starts_with("[-") {
            break;
        }
        let Some(close) = trimmed.find(']') else {
            return Err(Refused::new("LINE_REFUSED", n, line.len() - trimmed.len() + 1, "an unclosed header"));
        };
        let col = line[..line.len() - trimmed.len()].chars().count() + 1;
        groups.push((&trimmed[1..close], col));
        rest = &trimmed[close + 1..];
    }
    let (first, col0) = groups[0];
    let (from, to, marks) = speaker_group(first, n, col0)?;
    let mut places = Vec::new();
    let mut seal = Seal::default();
    for &(g, col) in &groups[1..] {
        let mut it = g.splitn(2, ' ');
        let (k, v) = (it.next().unwrap_or(""), it.next().map(str::trim));
        let id = |v: Option<&str>| match v {
            Some(v) => ident(v, n, col),
            None => Err(Refused::new("LINE_REFUSED", n, col, format!("`[{g}]` names its place"))),
        };
        match k {
            "plateforme" if v.is_none() => places.push(Place::Platform),
            "cabinet" => places.push(Place::Cabinet(id(v)?)),
            "équipe" | "equipe" => places.push(Place::Team(id(v)?)),
            "dossier" => places.push(Place::Folder(id(v)?)),
            "tour" => places.push(Place::Turn(id(v)?)),
            "conversation" => places.push(Place::Conversation(id(v)?)),
            "intérieur" | "interieur" => places.push(Place::Inner(id(v)?)),
            "rang" => {
                seal.rank = Some(v.and_then(|v| v.parse().ok()).ok_or_else(|| {
                    Refused::new("LINE_REFUSED", n, col, "`[rang n]`")
                })?)
            }
            "point" => {
                seal.point = Some(v.and_then(|v| v.parse().ok()).ok_or_else(|| Refused::new("LINE_REFUSED", n, col, "`[point n]`"))?)
            }
            "empreinte" => {
                let v = v.filter(|v| *v == "?" || (!v.is_empty() && v.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())));
                seal.print = Some(v.ok_or_else(|| Refused::new("LINE_REFUSED", n, col, "`[empreinte <hex>]`"))?.to_string());
            }
            "clé" | "cle" => seal.key = Some(id(v)?),
            "rejoué" | "rejoue" => seal.replayed = Some(id(v)?),
            "scellé" | "scelle" => {
                seal.sealed = Some(v.filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())).and_then(|v| v.parse().ok()).ok_or_else(|| {
                    Refused::new("LINE_REFUSED", n, col, "`[scellé <ms>]`")
                })?)
            }
            _ => return Err(Refused::new("LINE_REFUSED", n, col, format!("`[{g}]` is not a place"))),
        }
    }
    Ok((Header::of(from, to, places, seal, marks), rest))
}

fn machine(w: &str, n: usize, col: usize) -> Result<Speaker, Refused> {
    let w = if w == "coeur" { "cœur" } else { w };
    if MACHINES.contains(&w) || PUBLIC_SPEAKERS.contains(&w) || w == "local" {
        Ok(Speaker::Machine(w.to_string()))
    } else if let Some(m) = crate::analyse::machine_canon(w) {
        // the names the analysis knows (D.1 ter: the readers, the hosts, `claude`…): read, and
        // judged by the call matrix — `check_header` refuses what it does not list
        Ok(Speaker::Machine(m.to_string()))
    } else if let Some(m) = w.strip_suffix("/public").and_then(crate::analyse::machine_canon).or_else(|| (w == "chœur" || w == "choeur").then_some("chœur")) {
        // `trinity/public` (D.1 ter), the chorus
        Ok(Speaker::Machine(if w.ends_with("/public") { format!("{m}/public") } else { m.to_string() }))
    } else {
        Err(Refused::new("CALL_PATH_REFUSED", n, col, format!("`{w}` is not a machine of the matrix")))
    }
}

type To = Option<(Arrow, Speaker, Option<Bound>)>;

fn speaker_group(g: &str, n: usize, col: usize) -> Result<(Speaker, To, Marks), Refused> {
    let words: Vec<&str> = g.split_whitespace().collect();
    let mut i = 0;
    let take_speaker = |i: &mut usize| -> Result<Speaker, Refused> {
        let w = *words.get(*i).ok_or_else(|| Refused::new("LINE_REFUSED", n, col, "a header names who speaks"))?;
        *i += 1;
        if w == "humain" {
            let h = words.get(*i).ok_or_else(|| Refused::new("LINE_REFUSED", n, col, "`humain h`"))?;
            *i += 1;
            return Ok(Speaker::Human(ident(h, n, col)?));
        }
        machine(w, n, col)
    };
    let from = take_speaker(&mut i)?;
    let mut marks = Marks::default();
    if i == words.len() {
        return Ok((from, None, marks));
    }
    let arrow = match words[i] {
        "→" | "->" => Arrow::Call,
        "⇢" | "~>" => Arrow::Listen,
        w => return Err(Refused::new("LINE_REFUSED", n, col, format!("`{w}` is not an arrow"))),
    };
    i += 1;
    let to = take_speaker(&mut i)?;
    let mut bound_ = None;
    // a request's bound (`≤500lignes`) only after `→`, and before the landmarks of reading
    if let Some(b) = words.get(i).filter(|b| strip_any(b, &["≤", "<="]).is_some()) {
        i += 1;
        match (arrow, max_lines(b)) {
            (Arrow::Call, Some(k)) => marks.max_lines = Some(k),
            _ => bound_ = Some(bound(b, n, col)?),
        }
    }
    // the landmarks of reading (Rule 4.3.f): `au point n`, `avant t` — each once, only after `→`
    let num = |w: Option<&&str>| w.filter(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())).and_then(|w| w.parse::<u64>().ok());
    while let Some(&w) = words.get(i) {
        let landmark = match w {
            "au" if words.get(i + 1) == Some(&"point") && marks.at_point.is_none() => {
                marks.at_point = num(words.get(i + 2));
                i += 3;
                marks.at_point.is_some()
            }
            "avant" if marks.before.is_none() => {
                marks.before = num(words.get(i + 1));
                i += 2;
                marks.before.is_some()
            }
            _ => break,
        };
        if !landmark {
            return Err(Refused::new("LINE_REFUSED", n, col, "a landmark: `au point 812`, `avant 1794048642254`"));
        }
    }
    if marks.in_header() && arrow != Arrow::Call {
        return Err(Refused::new("LINE_REFUSED", n, col, "a landmark rides a request: `→`, never `⇢`"));
    }
    if i != words.len() {
        return Err(Refused::new("LINE_REFUSED", n, col, "a header says who speaks to whom, then its bound, then its landmarks"));
    }
    Ok((from, Some((arrow, to, bound_)), marks))
}

/// `≤500lignes` (keyboard `<=500lignes`) — the bound of a request's answer (Rule 4.3.f).
fn max_lines(b: &str) -> Option<u32> {
    let k = strip_any(b, &["≤", "<="])?.strip_suffix("lignes")?;
    (!k.is_empty() && k.bytes().all(|c| c.is_ascii_digit())).then(|| k.parse().ok()).flatten()
}

fn bound(b: &str, n: usize, col: usize) -> Result<Bound, Refused> {
    let bad = || Refused::new("LINE_REFUSED", n, col, format!("the bound `{b}`: `≤50/10min`"));
    let r = strip_any(b, &["≤", "<="]).ok_or_else(bad)?;
    let (lines, per) = r.split_once('/').ok_or_else(bad)?;
    let digits = per.find(|c: char| !c.is_ascii_digit()).ok_or_else(bad)?;
    let (every, unit) = per.split_at(digits);
    if !["s", "min", "h"].contains(&unit) {
        return Err(bad());
    }
    Ok(Bound {
        lines: lines.parse().map_err(|_| bad())?,
        every: every.parse().map_err(|_| bad())?,
        unit: unit.to_string(),
    })
}

pub(crate) fn vocabulary(rest: &str, n: usize) -> Result<Item, Refused> {
    let mut out = Vec::new();
    let sep = if rest.contains('·') { '·' } else { '|' };
    for part in rest.split(sep) {
        let part = part.trim();
        let found = SYMBOLS.iter().find_map(|(k, g, kb, _)| {
            strip_any(part, &[g, kb]).map(|label| (*k, label.trim().to_string()))
        });
        match found {
            Some((k, label)) if !label.is_empty() && !label.contains(['·', '|', '«', '»', '"']) => out.push((k, label)),
            _ => return Err(Refused::new("LINE_REFUSED", n, 1, format!("`{part}`: a symbol, then its trade label"))),
        }
    }
    Ok(Item::Vocabulary(out))
}

/// `120€`, `7,50€`, `2j`, `27t`, `2400reputation`, `2026-10-16`, `2026-10-16T15:00` (C.7): digits,
/// a decimal comma and digits, then a unit that is neither a digit nor the comma; or a date.
pub(crate) fn is_amount(w: &str) -> bool {
    let b = w.as_bytes();
    let date = b.len() >= 10 && b[..10].iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && (b.len() == 10 || (b.len() == 16 && b[10] == b'T' && b[13] == b':'));
    if date {
        return true;
    }
    let digits = w.find(|c: char| !c.is_ascii_digit()).unwrap_or(w.len());
    let mut rest = &w[digits..];
    if let Some(r) = rest.strip_prefix(',') {
        let d = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
        if d == 0 {
            return false;
        }
        rest = &r[d..];
    }
    digits > 0 && !rest.is_empty() && !rest.starts_with(|c: char| c.is_ascii_digit() || c == ',') && !rest.contains(['[', ']', '«', '»', ':', '='])
}
