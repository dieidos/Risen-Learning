//! The analysis of lot 3 (SPEC-rust-interpreter § 5.3): every line of a `.aimer` file gets
//! its level — D ([Decided]), P ([Proposed]), R (refused, with its named codes) or A (ambiguous:
//! the document does not settle it) — and its kind.
//!
//! The reference is the independent controller of « Langage Dieidos » (`oracle/valide.lot3.py`,
//! frozen on): this module follows its rules production by production, so that the
//! levels and the codes agree line by line on the two corpora (lot 3's acceptance). It reads the
//! glyph form; a keyboard text goes through `form::to_glyph` first. No regular expression: each
//! pattern of the controller is a small function below.

use std::collections::{BTreeMap, BTreeSet};

// ─────────────────────────────── the result ───────────────────────────────

/// The verdict on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// 1-based; 0 for a verdict on the file, a block's verdict carries its first line.
    pub line: usize,
    /// `D`, `P`, `R` or `A`.
    pub level: char,
    /// The named refusals, in the order raised.
    pub codes: Vec<&'static str>,
    pub kind: &'static str,
    /// The line itself; `(bloc)` and `(cartouche)` for the block and cartouche verdicts.
    pub text: String,
}

#[derive(Default)]
struct R {
    proposed: bool,
    err: Vec<&'static str>,
    amb: bool,
}

impl R {
    fn p(&mut self) {
        self.proposed = true;
    }
    fn e(&mut self, code: &'static str) {
        self.err.push(code);
    }
    fn a(&mut self) {
        self.amb = true;
    }
    fn level(&self) -> char {
        if !self.err.is_empty() {
            'R'
        } else if self.amb {
            'A'
        } else if self.proposed {
            'P'
        } else {
            'D'
        }
    }
}

// ─────────────────────────────── the patterns ───────────────────────────────

fn is_greek(c: char) -> bool {
    ('\u{3b1}'..='\u{3c9}').contains(&c)
}
fn is_name_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || is_greek(c) || c == '-'
}
/// NAME: a lower-case Latin or Greek letter or a digit, then letters, digits and `-`, not
/// ending with `-`.
fn is_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_name_char) && !s.starts_with('-') && !s.ends_with('-')
}
/// IDENT: `[name "/"] name`.
fn is_ident(s: &str) -> bool {
    match s.split_once('/') {
        Some((a, b)) => is_name(a) && is_name(b),
        None => is_name(s),
    }
}
fn is_ref(s: &str) -> bool {
    s == "?" || is_ident(s)
}
fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
/// DEC: `\d+(,\d+)?` — the length of the longest decimal at the start of `s`.
fn dec_len(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return 0;
    }
    if i < b.len() && b[i] == b',' {
        let mut j = i + 1;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > i + 1 {
            return j;
        }
    }
    i
}
fn is_dec(s: &str) -> bool {
    let n = dec_len(s);
    n > 0 && n == s.len()
}
fn is_unit_char(c: char) -> bool {
    !(c.is_whitespace() || c.is_ascii_digit() || matches!(c, ',' | '«' | '»' | '[' | ']'))
}
/// UNIT: one or more chars that are no space, digit, comma, guillemet or bracket.
fn is_unit(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_unit_char)
}
fn is_tunit(s: &str) -> bool {
    matches!(s, "ms" | "min" | "s" | "h" | "j")
}
/// `DEC UNIT`, the whole word.
fn is_dec_unit(s: &str) -> bool {
    // the decimal may stop short so that the unit starts (`1,5h`); a unit never holds a digit
    let n = dec_len(s);
    n > 0 && is_unit(&s[n..])
}
/// DATE: `\d{4}-\d\d-\d\d(T\d\d:\d\d)?`.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    let d = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let base = b.len() >= 10 && (0..4).all(d) && b[4] == b'-' && d(5) && d(6) && b[7] == b'-' && d(8) && d(9);
    if !base {
        return false;
    }
    if b.len() == 10 {
        return true;
    }
    b.len() == 16 && b[10] == b'T' && d(11) && d(12) && b[13] == b':' && d(14) && d(15)
}
/// (4.1.h bis [Decided]) — a date of the right form that names a real day and hour, UTC:
/// month 1..=12, the day within its month (29 February in a leap year), hour 0..=23, minute 0..=59.
fn is_real_date(s: &str) -> bool {
    let n = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<u32>().ok()).unwrap_or(99);
    let (y, m, d) = (n(0..4), n(5..7), n(8..10));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d) && (s.len() == 10 || (n(11..13) <= 23 && n(14..16) <= 59))
}
/// ACTION: `1` to `12`, or α β γ.
fn is_action(s: &str) -> bool {
    matches!(s, "α" | "β" | "γ") || matches!(s.parse::<u8>(), Ok(1..=12)) && !s.starts_with('0') && s.len() <= 2
}
/// ACTE: `[a-z][a-z0-9_]*` or `dispatch:[a-z0-9_.:-]+`.
fn is_act_word(s: &str) -> bool {
    if let Some(r) = s.strip_prefix("dispatch:") {
        return !r.is_empty() && r.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | ':' | '-'));
    }
    let mut cs = s.chars();
    cs.next().is_some_and(|c| c.is_ascii_lowercase()) && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
fn is_inst(s: &str) -> bool {
    s.len() >= 4 && s.starts_with('«') && s.ends_with('»') && !s[2..s.len() - 2].contains('»')
}
const SYMBOL_CHARS: [char; 8] = ['Ⓣ', 'Ⓨ', '▽', '△', '⇆', '⇅', '⊐', '⊏'];
fn first_char(s: &str) -> Option<char> {
    s.chars().next()
}
fn after_first(s: &str) -> &str {
    let mut it = s.char_indices();
    it.next();
    it.next().map_or("", |(i, _)| &s[i..])
}
/// `^sym REF INST?$` for one of `syms`: `(sym, ref, inst)`.
fn sym_ref_inst<'a>(t: &'a str, syms: &[char]) -> Option<(char, &'a str, Option<&'a str>)> {
    let c = first_char(t)?;
    if !syms.contains(&c) {
        return None;
    }
    let rest = after_first(t);
    let (r, inst) = match rest.find('«') {
        Some(k) => (&rest[..k], Some(&rest[k..])),
        None => (rest, None),
    };
    if !is_ref(r) {
        return None;
    }
    if let Some(i) = inst {
        if !is_inst(i) {
            return None;
        }
    }
    Some((c, r, inst))
}
fn node(t: &str) -> Option<(char, &str, Option<&str>)> {
    sym_ref_inst(t, &['Ⓣ', 'Ⓨ'])
}
fn junc(t: &str) -> Option<(char, &str, Option<&str>)> {
    sym_ref_inst(t, &['▽', '△'])
}
/// `sym REF` with no instance name.
fn is_sym_ref(t: &str, sym: char) -> bool {
    first_char(t) == Some(sym) && is_ref(after_first(t))
}

/// EDGE: `[⇆⇅⊐⊏] REF? INST? (":" (ACTION|?|\d+) ("=" \d+)? ("!" \S+)?)? ([≥≤]\S+)?`.
struct Edge<'a> {
    sym: char,
    eref: Option<&'a str>,
    inst: Option<&'a str>,
    act: Option<&'a str>,
    notch: Option<&'a str>,
    named_act: Option<&'a str>,
    mm: Option<&'a str>,
}
fn edge(t: &str) -> Option<Edge<'_>> {
    let sym = first_char(t)?;
    if !['⇆', '⇅', '⊐', '⊏'].contains(&sym) {
        return None;
    }
    let mut rest = after_first(t);
    // REF?: a run of ident chars, or `?`
    let rlen = if rest.starts_with('?') {
        1
    } else {
        rest.char_indices().find(|(_, c)| !(is_name_char(*c) || *c == '/')).map_or(rest.len(), |(i, _)| i)
    };
    let mut eref = None;
    if rlen > 0 {
        let r = &rest[..rlen];
        if !is_ref(r) {
            return None;
        }
        eref = Some(r);
        rest = &rest[rlen..];
    }
    let mut inst = None;
    if rest.starts_with('«') {
        let k = rest.find('»')? + '»'.len_utf8();
        inst = Some(&rest[..k]);
        rest = &rest[k..];
    }
    let (mut act, mut notch, mut named_act, mut mm) = (None, None, None, None);
    if let Some(r) = rest.strip_prefix(':') {
        // (ACTION | ? | \d+)
        let alen = if r.starts_with('?') {
            1
        } else if r.starts_with(['α', 'β', 'γ']) {
            'α'.len_utf8()
        } else {
            r.bytes().take_while(u8::is_ascii_digit).count()
        };
        if alen == 0 {
            return None;
        }
        act = Some(&r[..alen]);
        rest = &r[alen..];
        if let Some(r2) = rest.strip_prefix('=') {
            let n = r2.bytes().take_while(u8::is_ascii_digit).count();
            if n == 0 {
                return None;
            }
            notch = Some(&r2[..n]);
            rest = &r2[n..];
        }
        if let Some(r3) = rest.strip_prefix('!') {
            if r3.is_empty() || r3.contains(char::is_whitespace) {
                return None;
            }
            named_act = Some(r3);
            rest = "";
        }
    }
    if !rest.is_empty() {
        if !(rest.starts_with('≥') || rest.starts_with('≤')) || after_first(rest).is_empty() {
            return None;
        }
        mm = Some(rest);
    }
    Some(Edge { sym, eref, inst, act, notch, named_act, mm })
}

/// MESURE: `[✓✗∅] REF (@[^\s≤]+)? (≤\d+TUNIT)?`.
struct MeasureWord<'a> {
    mark: char,
    who: &'a str,
    at: bool,
    delay: bool,
}
fn measure(t: &str) -> Option<MeasureWord<'_>> {
    let mark = first_char(t)?;
    if !['✓', '✗', '∅'].contains(&mark) {
        return None;
    }
    let mut rest = after_first(t);
    let rlen = if rest.starts_with('?') {
        1
    } else {
        rest.char_indices().find(|(_, c)| !(is_name_char(*c) || *c == '/')).map_or(rest.len(), |(i, _)| i)
    };
    if rlen == 0 {
        return None;
    }
    let who = &rest[..rlen];
    if !is_ref(who) {
        return None;
    }
    rest = &rest[rlen..];
    let mut at = false;
    if let Some(r) = rest.strip_prefix('@') {
        let n = r.char_indices().find(|(_, c)| c.is_whitespace() || *c == '≤').map_or(r.len(), |(i, _)| i);
        if n == 0 {
            return None;
        }
        at = true;
        rest = &r[n..];
    }
    let mut delay = false;
    if let Some(r) = rest.strip_prefix('≤') {
        let n = r.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 || !is_tunit(&r[n..]) {
            return None;
        }
        delay = true;
        rest = "";
    }
    if !rest.is_empty() {
        return None;
    }
    Some(MeasureWord { mark, who, at, delay })
}

/// MOTVOIE: `▽(REF|*):(.+)` → (ref, verdict).
fn path_word(t: &str) -> Option<(&str, &str)> {
    let r = t.strip_prefix('▽')?;
    let (a, v) = r.split_once(':')?;
    if v.is_empty() || !(a == "*" || is_ref(a)) {
        return None;
    }
    Some((a, v))
}

/// The words of a line: `«…»` and `[…]` stay whole.
fn toks(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut q, mut b) = (0i32, 0i32);
    for ch in s.chars() {
        match ch {
            '«' => q += 1,
            '»' => q = (q - 1).max(0),
            '[' if q == 0 => b += 1,
            ']' if q == 0 => b = (b - 1).max(0),
            _ => {}
        }
        if ch == ' ' && q == 0 && b == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn check_ident(x: &str, r: &mut R) {
    if x == "?" {
        return;
    }
    if x.chars().count() > 256 || x.contains("://") || x.contains('@') || x.starts_with('~') || !is_ident(x) {
        r.e("NAME_INVALID");
    }
}

fn reg_name(sym: char, id: &str, inst: Option<&str>, r: &mut R, names: &mut BTreeMap<(char, String), String>) {
    let Some(inst) = inst else { return };
    let k = (sym, id.to_string());
    match names.get(&k) {
        Some(prev) if prev != inst => r.e("NAME_CONFLICT"),
        Some(_) => {}
        None => {
            names.insert(k, inst.to_string());
        }
    }
}

fn parse_node(t: &str, r: &mut R, names: &mut BTreeMap<(char, String), String>) -> Option<(char, String)> {
    if t == "?" {
        return Some(('?', "?".into()));
    }
    let (s, id, inst) = node(t)?;
    check_ident(id, r);
    reg_name(s, id, inst, r, names);
    Some((s, id.to_string()))
}

// ─────────────────────────────── the path ───────────────────────────────

fn parse_bound_word(m: &str, r: &mut R) {
    let body = after_first(m);
    if is_date(body) {
        // the date as a Threshold's value, a deadline, is [Decided] (4.1.h bis); a day that does not exist is refused
        if !is_real_date(body) {
            r.e("LINE_REFUSED");
        }
        return;
    }
    if let Some((num_unit, src)) = body.split_once('@') {
        let n = dec_len(num_unit);
        let unit = &num_unit[n..];
        let herited = src.starts_with("empreinte:") || src.starts_with("marqueur:") || src.starts_with("règle:") || src.starts_with("regle:");
        let ok = n > 0
            && unit.chars().all(|c| is_unit_char(c) && c != '@')
            && !src.is_empty()
            && (herited && !src.contains(char::is_whitespace) || src.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
        if !ok {
            r.e("LINE_REFUSED");
            return;
        }
        r.p();
        if herited {
            inherited_source(src, r, false); // v26 (4.2.j [Proposed])
        }
        return;
    }
    let n = dec_len(body);
    if n == 0 || !(n == body.len() || is_unit(&body[n..])) {
        r.e("LINE_REFUSED");
    }
}

/// v26 (4.2.j [Proposed]): the source of an inherited number — `empreinte:hex`, another receipt by its print, or
/// `marqueur:nom`, a marker of the file's cartouche. `compte` is false for a budget, where the marker is A.
fn inherited_source(src: &str, r: &mut R, count_group: bool) {
    // v27 (4.2.j [Proposed]): the named, versioned rule that produced the
    // number, outside the Langage — `règle:nom@entier`, `regle:` at the keyboard. The rule is not read, nor looked up.
    if let Some(rule) = src.strip_prefix("règle:").or_else(|| src.strip_prefix("regle:")) {
        let ok = rule.split_once('@').is_some_and(|(nm, v)| {
            !nm.is_empty()
                && nm.split('-').all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
                && !v.is_empty()
                && v.bytes().all(|b| b.is_ascii_digit())
        });
        // v32 (4.2.j [Decided]): the source is no longer read as P
        if !ok {
            r.e("LINE_REFUSED");
        }
        return;
    }
    if let Some(nm) = src.strip_prefix("marqueur:") {
        if !nm.is_empty() && nm.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            // only a CONTRAT-CODE line founds it
            if !V26.with(|v| v.borrow().markers.contains(nm)) {
                r.e("REFERENCE_UNKNOWN");
            }
            if !count_group {
                r.a();
            }
            return;
        }
    }
    match src.strip_prefix("empreinte:") {
        Some(h) if !h.is_empty() && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) => {
            let refused = V26.with(|v| {
                let v = v.borrow();
                // an unknown print, or the block's own
                v.cited_prints.as_ref().is_some_and(|e| !e.contains(h)) || v.block_print.as_deref() == Some(h)
            });
            if refused {
                r.e("REFERENCE_UNKNOWN");
            }
        }
        _ => r.e("LINE_REFUSED"),
    }
}

/// `compte x=2@empreinte:9f` → (`compte x=2`, Some(`empreinte:9f`)).
fn split_count(c: &str) -> (&str, Option<&str>) {
    match c.split_once('@') {
        Some((b, s)) => (b, Some(s)),
        None => (c, None),
    }
}

/// `(a,b)` at the start of `s`: `(a, b, rest)`.
fn reason(s: &str) -> Option<(u64, u64, &str)> {
    let r = s.strip_prefix('(')?;
    let (inside, rest) = r.split_once(')')?;
    let (a, b) = inside.split_once(',')?;
    if !is_digits(a) || !is_digits(b) {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?, rest))
}

fn parse_verdict(v: &str, r: &mut R, sup: bool) -> Option<&'static str> {
    if v.starts_with("tour:") {
        if v != "tour:+1" && v != "tour:-1" {
            r.e("LINE_REFUSED");
        }
        return Some("turn");
    }
    if let Some(d) = v.strip_prefix('=') {
        if d.len() == 1 && matches!(d.as_bytes()[0], b'0'..=b'4') {
            r.p();
            return Some("level");
        }
        if is_digits(d) {
            r.e("DEGREE_OUT_OF_RANGE");
            return None;
        }
    }
    if let Some(rest) = v.strip_prefix("sûr") {
        // sûr (\(\d+,\d+\))? (@\S*)? (/si:\S*)?
        let (reas, rest2) = match reason(rest) {
            Some((a, b, x)) => (Some((a, b)), x),
            None => (None, rest),
        };
        let (at, rest3) = match rest2.strip_prefix('@') {
            Some(x) => {
                let k = x.find("/si:").unwrap_or(x.len());
                (true, &x[k..])
            }
            None => (false, rest2),
        };
        let condition = rest3.starts_with("/si:");
        if rest3.is_empty() || condition {
            if at || condition {
                r.e("SI_REFUSED");
            }
            match reas {
                None => r.e("REASON_MISSING"),
                Some((a, b)) if b <= a => r.e("REASON_ORDER"),
                _ => {}
            }
            return Some("sure");
        }
    }
    for (word, allowed) in [("silence", &["nothing_elected", "too_short"][..]), ("indisponible", &["outage", "quota", "reading", "out_of_bound"][..])] {
        if let Some(rest) = v.strip_prefix(word) {
            // (@[a-z_]+)? (/si:\S*)?
            let (src, rest2) = match rest.strip_prefix('@') {
                Some(x) => {
                    let n = x.bytes().take_while(|b| b.is_ascii_lowercase() || *b == b'_').count();
                    if n == 0 {
                        (None, rest) // `@` with nothing: not this form
                    } else {
                        (Some(&x[..n]), &x[n..])
                    }
                }
                None => (None, rest),
            };
            if rest2.is_empty() || rest2.starts_with("/si:") {
                if !rest2.is_empty() {
                    r.e("SI_REFUSED");
                }
                match src {
                    None => r.e("REASON_MISSING"),
                    Some(s) if !allowed.contains(&s) => r.e("LINE_REFUSED"),
                    _ => {}
                }
                return Some(if word == "silence" { "silence" } else { "unavailable" });
            }
        }
    }
    if let Some(rest) = v.strip_prefix("à-voir") {
        let (reas, rest2) = match reason(rest) {
            Some((a, b, x)) => (Some((a, b)), x),
            None => (None, rest),
        };
        let (src, rest3) = match rest2.strip_prefix('@') {
            Some(x) => {
                let n = x.bytes().take_while(|b| b.is_ascii_lowercase() || *b == b'_' || *b == b',').count();
                if n == 0 {
                    (None, rest2)
                } else {
                    (Some(&x[..n]), &x[n..])
                }
            }
            None => (None, rest2),
        };
        let condition = match rest3.strip_prefix("/si:") {
            Some(s) if !s.is_empty() && !s.contains(char::is_whitespace) => Some(s),
            Some(_) => return parse_verdict_fail(r),
            None if rest3.is_empty() => None,
            None => return parse_verdict_fail(r),
        };
        if src.is_some() && reas.is_none() {
            r.e("REASON_MISSING");
        }
        if let Some((a, b)) = reas {
            if b <= a {
                r.e("REASON_ORDER");
            }
        }
        if let Some(src) = src {
            let order = ["refused_p", "refused_c", "lanes_e", "ceiling", "delegation_confront"];
            let extra = ["measure", "loop", "disagree", "egress", "idea_uncertain"];
            let l: Vec<&str> = src.split(',').collect();
            if l.contains(&"refused") && l.len() > 1 {
                r.e("REASON_ORDER");
            } else if l != ["refused"] {
                let mut idx = Vec::new();
                for s in &l {
                    if let Some(k) = order.iter().position(|o| o == s) {
                        idx.push(k);
                    } else if let Some(k) = extra.iter().position(|o| o == s) {
                        r.p();
                        idx.push(10 + k);
                    } else {
                        r.e("REASON_ORDER");
                    }
                }
                let set: BTreeSet<usize> = idx.iter().copied().collect();
                let sorted: Vec<usize> = set.iter().copied().collect();
                if idx != sorted || idx.len() != set.len() {
                    r.e("REASON_ORDER");
                }
            }
        }
        match condition {
            Some(condition) => {
                if sup {
                    r.e("LINE_REFUSED");
                }
                if matches!(condition, "master" | "yes" | "person" | "unread" | "?") {
                } else if let Some(x) = condition.strip_prefix("yes:") {
                    match x.split_once('×') {
                        Some((a, n)) if is_digits(n) && is_action(a) => r.p(),
                        Some((a, n)) if is_digits(n) && is_digits(a) => r.e("ACTION_OUT_OF_RANGE"),
                        _ => r.e("LINE_REFUSED"),
                    }
                } else {
                    r.e("LINE_REFUSED");
                }
            }
            None => {
                if sup && reas.is_none() {
                    r.p();
                }
            }
        }
        return Some("to_see");
    }
    parse_verdict_fail(r)
}

fn parse_verdict_fail(r: &mut R) -> Option<&'static str> {
    r.e("LINE_REFUSED");
    None
}

fn parse_path_word(t: &str, r: &mut R, sup: bool) -> Option<Option<&'static str>> {
    let (a, v) = path_word(t)?;
    if a == "*" {
        r.p();
    } else {
        check_ident(a, r);
    }
    Some(parse_verdict(v, r, sup))
}

#[derive(Default)]
struct LineEnd {
    cross_ref: Option<String>,
    has_status: bool,
    measure: bool,
    /// The mark of the measure, when there is one: `✓`, `✗` or `∅`.
    mark: Option<char>,
    /// `✓?`: the hole of a question, not a measure carried (v29).
    hole: bool,
    count_group: Option<String>,
}

/// Take off the end: the renvoi, the status, the measure, a Skill's `[compte …]`.
fn parse_end(mut tk: Vec<String>, r: &mut R) -> (Vec<String>, LineEnd) {
    let mut info = LineEnd::default();
    if tk.last().is_some_and(|t| t.starts_with("n°")) {
        info.cross_ref = Some(tk.pop().unwrap()["n°".len()..].to_string());
    }
    if tk.last().is_some_and(|t| matches!(t.as_str(), "≡" | "≅" | "≈")) {
        r.p();
        info.has_status = true;
        tk.pop();
    }
    if let Some(last) = tk.last() {
        if let Some(m) = measure(last) {
            if !(tk.len() == 1 && matches!(last.as_str(), "✓" | "✗" | "∅")) {
                if m.who == "?" && m.mark != '✓' {
                    r.e("LINE_REFUSED");
                }
                check_ident(m.who, r);
                if m.at {
                    r.e("NAME_INVALID");
                }
                if m.delay {
                    r.p();
                }
                info.measure = true;
                info.mark = Some(m.mark);
                info.hole = m.who == "?";
                tk.pop();
            }
        }
    }
    if tk.len() >= 2 && tk.last().is_some_and(|t| t.starts_with("[compte ")) {
        let t = tk.pop().unwrap();
        info.count_group = Some(t[1..t.len() - 1].to_string());
    }
    for t in &tk {
        if t.starts_with("n°") {
            r.e("LINE_REFUSED");
        }
        if measure(t).is_some() && !matches!(t.as_str(), "✓" | "✗" | "∅") {
            r.e("LINE_REFUSED");
        }
    }
    (tk, info)
}

// ─────────────────────────────── the body ───────────────────────────────

#[derive(Default, Clone)]
struct Ctx {
    sup: bool,
    /// v35 (6.1, 13 c; [Decided] at v37): the line stands under `[cœur → moteur]`, a request to the engine.
    engine_request: bool,
    human: bool,
    turn_place: bool,
    /// Under `[local] [créature u]`: a Reaction (2.6.c [Proposed]).
    creature: bool,
    voice_line: bool,
    measure: bool,
    count_group: Option<String>,
    count_done: bool,
}

type Names = BTreeMap<(char, String), String>;

fn parse_words(mut tk: Vec<String>, r: &mut R, ctx: &mut Ctx, names: &mut Names) -> &'static str {
    let sup = ctx.sup;
    if tk.is_empty() {
        return "empty";
    }
    // (4.3.f [Decided]): the keyboard `apres` reads as the reader reads it
    if tk.len() >= 3 && matches!(tk[tk.len() - 2].as_str(), "après" | "apres") && is_sym_ref(&tk[tk.len() - 1], '⇆') {
        // 4.3.f is [Decided]: a landmark is no longer [Proposed]
        if !tk[..tk.len() - 2].iter().any(|w| w.contains('?')) {
            r.e("LINE_REFUSED");
        }
        tk.truncate(tk.len() - 2);
    }
    let t0 = tk[0].clone();
    if tk.len() == 1 && matches!(t0.as_str(), "✓" | "✗" | "∅") {
        if !ctx.human {
            r.e("LINE_REFUSED");
        }
        return "validation";
    }
    if tk.len() == 1 {
        // |ref|(=\d+)?
        if let Some(inner) = t0.strip_prefix('|') {
            if let Some((a, rest)) = inner.split_once('|') {
                if is_ref(a) && (rest.is_empty() || rest.strip_prefix('=').is_some_and(is_digits)) {
                    return "fold";
                }
                if a.chars().count() == 1 && SYMBOL_CHARS.contains(&first_char(a).unwrap()) && rest.strip_prefix('=').is_some_and(is_digits) {
                    r.p();
                    return "fold";
                }
            }
        }
        if let Some(inner) = t0.strip_prefix('⟨').and_then(|x| x.strip_suffix('⟩')) {
            if is_ref(inner) {
                r.p();
                return "fold";
            }
        }
    }
    if t0.starts_with('!') {
        let rest: Vec<String> = tk[1..].to_vec();
        // !«name@n» followed by a body: a named request
        if let Some(inner) = t0.strip_prefix("!«").and_then(|x| x.strip_suffix('»')) {
            if let Some((nm, v)) = inner.split_once('@') {
                if !rest.is_empty()
                    && !nm.is_empty()
                    && nm.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    && is_digits(v)
                {
                    r.a();
                    let mut c2 = ctx.clone();
                    parse_words(rest, r, &mut c2, names);
                    return "named-request";
                }
            }
        }
        let body = &t0[1..];
        let ok = {
            let (a, dot) = match body.split_once('.') {
                Some((a, d)) if !a.starts_with("dispatch:") => (a, Some(d)),
                _ => (body, None),
            };
            (is_act_word(a) && dot.is_none_or(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_lowercase() || c == '_')))
                || (is_act_word(body))
                || (body.starts_with('«') && body.ends_with('»') && body.chars().count() > 2 && !body[2..body.len() - 2].contains('»'))
                || body.strip_prefix("refus:").is_some_and(|c| {
                    let mut cs = c.chars();
                    cs.next().is_some_and(|x| x.is_ascii_alphabetic() || x == '_') && cs.all(|x| x.is_ascii_alphanumeric() || x == '_')
                })
        };
        if !ok {
            r.e("LINE_REFUSED");
        }
        if let Some(c) = body.strip_prefix("refus:") {
            if !c.is_empty() && !c.contains(char::is_whitespace) {
                let mut cs = c.chars();
                let up = cs.next().is_some_and(|x| x.is_ascii_uppercase()) && cs.all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == '_');
                if !up {
                    r.a();
                }
            }
        }
        if !rest.is_empty() {
            if rest.len() == 1 && rest[0].strip_prefix('△').is_some_and(is_name) {
                r.p();
            } else {
                r.e("LINE_REFUSED");
            }
        }
        return "content";
    }
    // the turn's line
    if t0.starts_with('▽') && junc(&t0).is_some() && tk.len() >= 2 && tk[1].strip_prefix("⇆:").is_some_and(is_action) {
        if !ctx.turn_place {
            r.e("LOCAL_ONLY");
        }
        // (2.6.c [Proposed]): a Reaction carries neither tour:±1 nor a measure — one does not
        // validate one's own double
        if ctx.creature {
            if tk.len() > 2 {
                r.e("LINE_REFUSED");
            }
            if ctx.measure {
                r.e("LINE_REFUSED");
            }
            r.p();
        }
        if tk.len() == 3 && tk[2] != "tour:+1" && tk[2] != "tour:-1" {
            r.e("LINE_REFUSED");
        }
        if tk.len() > 3 {
            r.e("LINE_REFUSED");
        }
        return "turn-line";
    }
    if tk.len() == 1 && path_word(&t0).is_some() {
        parse_path_word(&t0, r, sup);
        if ctx.voice_line {
            r.p();
        } else {
            r.e("LINE_REFUSED");
        }
        return "lone-word";
    }
    if tk.len() == 2 && node(&t0).is_some() && tk[1].starts_with('!') {
        parse_node(&t0, r, names);
        if !is_act_word(&tk[1][1..]) {
            r.e("LINE_REFUSED");
        }
        r.p();
        return "node-act";
    }
    if tk.len() == 1 && t0 == "Ⓨ?" {
        return "request";
    }
    if tk.len() == 3 && node(&tk[0]).is_some_and(|n| n.0 == 'Ⓨ') && tk[2] == "?" {
        if tk[1].starts_with('Ⓣ') && node(&tk[1]).is_some() {
            parse_node(&tk[0].clone(), r, names);
            parse_node(&tk[1].clone(), r, names);
            return "request";
        }
        if is_sym_ref(&tk[1], '⊐') {
            parse_node(&tk[0].clone(), r, names);
            return "request";
        }
    }
    // a path
    if node(&t0).is_some_and(|n| n.0 == 'Ⓨ')
        && tk.len() > 2
        && (is_sym_ref(&tk[1], 'Ⓣ') || is_sym_ref(&tk[1], '⊐') || node(&tk[1]).is_some())
        && tk[2..].iter().all(|x| path_word(x).is_some())
    {
        parse_node(&t0, r, names);
        // v35 (6.1): under [cœur → moteur], the bare word of a path with a
        // hole (a node or the Modality) is a filter, without its reason. v37: 6.1.a [Decided], no longer P
        let has_hole_word = t0.contains('?') || tk[1].contains('?') || tk[2..].iter().any(|x| x.starts_with("▽?"));
        for x in &tk[2..] {
            if ctx.engine_request
                && has_hole_word
                && path_word(x).is_some_and(|(a, v)| (a == "?" || is_ref(a)) && matches!(v, "sûr" | "à-voir" | "silence" | "indisponible"))
            {
                continue;
            }
            parse_path_word(x, r, sup);
        }
        return "path";
    }
    // a junction line
    if let Some((js, jid, jinst)) = junc(&t0) {
        check_ident(jid, r);
        reg_name(js, jid, jinst, r, names);
        for x in &tk[1..] {
            let n = parse_node(x, r, names);
            match n {
                None if !is_sym_ref(x, '⊐') => {
                    if is_dec(x) && !x.contains(|c: char| !(c.is_ascii_digit() || c == ',')) {
                        r.e("UNIT_MISSING");
                    } else {
                        r.e("LINE_REFUSED");
                    }
                }
                Some((c, _)) if js == '▽' && c == 'Ⓨ' => r.p(),
                None if js == '▽' && x.starts_with('⊐') => r.e("EDGE_PAIR_REFUSED"),
                _ => {}
            }
        }
        return "junction";
    }
    // the provenance
    if (tk.len() == 3 || tk.len() == 4) && tk[0] == "?" && tk[1] == "⇆?" && first_char(&tk[2]) == Some('⇆') && is_ident(after_first(&tk[2])) {
        if tk.len() == 3 {
            r.e("LINE_REFUSED");
        } else if !tk[3].strip_prefix('≤').or_else(|| tk[3].strip_prefix("<=")).and_then(|x| x.strip_suffix("sauts")).is_some_and(is_digits) {
            r.e("LINE_REFUSED");
        }
        // the provenance is 4.3.f, [Decided] since
        return "request";
    }
    // an edge line, a proposition
    let n0 = parse_node(&t0, r, names);
    if n0.is_none() || tk.len() < 2 {
        if is_dec(&t0) && t0.bytes().all(|b| b.is_ascii_digit() || b == b',') {
            r.e("UNIT_MISSING");
        } else {
            r.e("LINE_REFUSED");
        }
        return "refused";
    }
    let n0 = n0.unwrap();
    let Some(e) = edge(&tk[1]) else {
        r.e("LINE_REFUSED");
        return "refused";
    };
    let tk1 = tk[1].clone();
    let _ = &tk1;
    if let Some(er) = e.eref {
        check_ident(er, r);
        reg_name(e.sym, er, e.inst, r, names);
    }
    if let Some(act) = e.act {
        if !matches!(act, "?" | "α" | "β" | "γ") && !matches!(act.parse::<u64>(), Ok(1..=12)) {
            r.e("ACTION_OUT_OF_RANGE");
        }
    }
    if let Some(named_act) = e.named_act {
        if e.sym != '⇆' {
            r.e("ZDR_FIELD_REFUSED");
        }
        if !is_act_word(named_act) {
            r.e("LINE_REFUSED");
        }
    }
    if e.named_act.is_some() && e.act.is_none() {
        r.e("LINE_REFUSED");
    }
    if let Some(mm) = e.mm {
        if e.sym != '⇅' {
            r.e("ZDR_FIELD_REFUSED");
        }
        parse_bound_word(mm, r);
    }
    if let Some(notch) = e.notch {
        if e.sym != '⇅' {
            r.e("LINE_REFUSED");
        } else if !(notch.len() == 1 && matches!(notch.as_bytes()[0], b'0'..=b'4')) {
            r.e("DEGREE_OUT_OF_RANGE");
        } else {
            r.p();
        }
    }
    if e.sym == '⊏' {
        if !matches!(n0.0, 'Ⓣ' | '?') {
            r.e("EDGE_PAIR_REFUSED");
        }
        if tk.len() > 2 {
            r.e("LINE_REFUSED");
        }
        return "edge";
    }
    if tk.len() < 3 {
        r.e("LINE_REFUSED");
        return "refused";
    }
    let t2 = tk[2].clone();
    let n2 = match parse_node(&t2, r, names) {
        Some(n) => n,
        None => match junc(&t2) {
            Some((s, id, inst)) => {
                check_ident(id, r);
                reg_name(s, id, inst, r, names);
                (s, id.to_string())
            }
            None => {
                r.e("LINE_REFUSED");
                return "refused";
            }
        },
    };
    let (from_ok, to_ok): (&[char], &[char]) = match e.sym {
        '⇆' => (&['Ⓨ'], &['Ⓣ', '△']),
        '⊐' => (&['Ⓨ'], &['Ⓣ']),
        _ => (&['Ⓣ', 'Ⓨ'], &['▽']),
    };
    if (n0.0 != '?' && !from_ok.contains(&n0.0)) || (n2.0 != '?' && !to_ok.contains(&n2.0)) {
        r.e("EDGE_PAIR_REFUSED");
    }
    let mut rest: Vec<String> = tk[3..].to_vec();
    if e.sym == '⊐' && rest.first().is_some_and(|x| node(x).is_some_and(|n| n.0 == 'Ⓨ')) {
        parse_node(&rest[0].clone(), r, names);
        r.p();
        if ctx.measure {
            r.e("LINE_REFUSED");
        }
        rest.remove(0);
    } else if e.sym == '⊐' && rest.first().is_some_and(|x| is_sym_ref(x, '▽')) {
        if !(e.eref.is_some() && e.act.is_some() && n0.0 == 'Ⓨ' && n2.0 == 'Ⓣ' && rest.len() == 1) {
            r.e("LINE_REFUSED");
        } else {
            r.p();
        }
        if ctx.count_group.is_some() {
            ctx.count_done = true;
            r.a();
        }
        return "edge";
    }
    if let Some(c) = ctx.count_group.clone() {
        ctx.count_done = true;
        let (cbase, csrc) = split_count(&c); // v26: an inherited count carries its source (4.2.j [Proposed])
        let body = cbase.strip_prefix("compte ");
        let ok_plain = body.and_then(|b| b.split_once('=')).is_some_and(|(nm, v)| is_name(nm) && is_digits(v));
        let ok_unit = body.and_then(|b| b.split_once('=')).is_some_and(|(nm, v)| {
            let n = v.bytes().take_while(u8::is_ascii_digit).count();
            is_name(nm) && n > 0 && n < v.len() && !v[n..].contains(char::is_whitespace)
        });
        if e.sym != '⊐' {
            r.e("LINE_REFUSED");
        } else if ok_plain {
            r.p();
        } else if ok_unit {
            r.p();
            r.a();
        } else {
            r.e("LINE_REFUSED");
        }
        if let (Some(src), '⊐') = (csrc, e.sym) {
            inherited_source(src, r, true);
        }
    }
    let mut rank = 0;
    let mut prop_verdict: Option<String> = None;
    let mut has: BTreeSet<&str> = BTreeSet::new();
    for x in &rest {
        let (k, f): (u8, &str);
        if is_sym_ref(x, 'Ⓣ') {
            (k, f) = (1, "idée");
        } else if is_sym_ref(x, '⊐') {
            (k, f) = (2, "skill");
        } else if is_sym_ref(x, '⇆') {
            (k, f) = (3, "acte");
        } else if x == "=?" {
            // v33 (4.3.a): a request's hole on the degree; v34: [Decided]
            //, no longer P
            (k, f) = (4, "degré");
        } else if x.strip_prefix('=').is_some_and(is_digits) {
            (k, f) = (4, "degré");
            if !(x.len() == 2 && matches!(x.as_bytes()[1], b'0'..=b'4')) {
                r.e("DEGREE_OUT_OF_RANGE");
            }
        } else if x.starts_with("issue:") {
            (k, f) = (5, "issue");
            if x == "issue:?" {
                r.p();
            } else if !matches!(x.as_str(), "issue:won" | "issue:lost" | "issue:abandoned") {
                r.e("LINE_REFUSED");
            }
        } else if is_date(x) || is_dec_unit(x) {
            (k, f) = (6, "grandeur");
            r.p();
            if is_date(x) && !is_real_date(x) {
                r.e("LINE_REFUSED");
            }
        } else if is_dec(x) && x.bytes().all(|b| b.is_ascii_digit() || b == b',') {
            r.e("UNIT_MISSING");
            continue;
        } else if (x.starts_with("sûr") || x.starts_with("à-voir")) && {
            let rest = x.strip_prefix("sûr").or_else(|| x.strip_prefix("à-voir")).unwrap();
            rest.is_empty() || reason(rest).is_some_and(|(_, _, t)| t.is_empty())
        } {
            (k, f) = (7, "verdict");
            prop_verdict = Some(x.clone());
        } else if x == "après" {
            (k, f) = (9, "après");
        } else if is_motif(x) {
            // v24 (6.4 [Proposed];): the palindrome, the pair of parties, last word of an engine's proposal
            (k, f) = (8, "motif");
            if crate::palindrome::Pair::from_word(x).is_none() {
                r.e("MOTIF_REFUSED");
            } else {
                r.p();
            }
        } else {
            r.e("LINE_REFUSED");
            continue;
        }
        if k <= rank {
            r.e("LINE_REFUSED");
        }
        rank = k;
        has.insert(f);
    }
    if has.contains("idée") && !(e.sym == '⇅' && matches!(n0.0, 'Ⓨ' | '?')) {
        r.e("ZDR_FIELD_REFUSED");
    }
    for f in ["skill", "acte", "degré", "issue", "grandeur"] {
        if has.contains(f) && e.sym != '⇆' {
            r.e("ZDR_FIELD_REFUSED");
        }
    }
    if let Some(pv) = prop_verdict {
        let allowed: BTreeSet<&str> = ["degré", "verdict", "motif"].into_iter().collect();
        if !(e.sym == '⇆' && e.eref.is_none() && e.act.is_some() && e.named_act.is_none() && n0.0 == 'Ⓨ' && n2.0 == 'Ⓣ' && has.is_subset(&allowed)) {
            r.e("LINE_REFUSED");
        } else {
            let (w, rest) = match pv.strip_prefix("sûr") {
                Some(x) => ("sûr", x),
                None => ("à-voir", pv.strip_prefix("à-voir").unwrap_or("")),
            };
            let reas = reason(rest);
            if w == "sûr" && reas.is_none() {
                r.e("REASON_MISSING");
            }
            if let Some((a, b, _)) = reas {
                if b <= a {
                    r.e("REASON_ORDER");
                }
            }
        }
        return "proposal";
    }
    if has.contains("motif") {
        r.e("MOTIF_REFUSED");
    }
    let allowed: BTreeSet<&str> = ["degré"].into_iter().collect();
    let is_prop = e.sym == '⇆' && e.eref.is_none() && e.act.is_some_and(|a| a != "?") && e.named_act.is_none() && n0.0 == 'Ⓨ' && n2.0 == 'Ⓣ' && has.is_subset(&allowed);
    if is_prop {
        "proposal"
    } else {
        "edge"
    }
}

// ─────────────────────────────── the headers ───────────────────────────────

/// The machines and readers of D.1 ter, with their canonical name.
/// v30 (2.3.e [Proposed]): the column « Dépôt » of D.1 ter — the one depot of a machine; a machine absent
/// from it has no depot in the Langage.
/// v35 (13 d): the paths the matrix inscribes for a machine — the machines it calls (`calls`), or that call it — as the
/// table of D.1 bis holds them, in its order, each named once. Read unordered like the judge reads it, a path counts
/// for both ends only where the table says so.
pub fn paths_of(machine: &str, calls: bool) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for (a, b, _) in PAIRS {
        let other = if calls && *a == machine { Some(*b) } else if !calls && *b == machine { Some(*a) } else { None };
        if let Some(o) = other {
            if !out.contains(&o) {
                out.push(o);
            }
        }
    }
    out
}

/// Repository lookup is unavailable in the public analyser.
pub fn repo_of(_machine: &str) -> Option<&'static str> {
    None
}

pub fn machine_canon(nm: &str) -> Option<&'static str> {
    Some(match nm {
        "cœur" | "coeur" => "cœur",
        "poste" => "poste",
        "trinity" => "trinity",
        "moteur" => "moteur",
        "lanceur" => "lanceur",
        "n8n" => "n8n",
        "navigateur" => "navigateur",
        "exploitant" => "exploitant",
        "dehors" => "dehors",
        "cellule" => "cellule",
        "appareil" => "appareil",
        "mur" | "Mur" => "mur",
        "poche" | "Poche" => "poche",
        "table" | "Table" => "table",
        "telephone" | "téléphone" => "telephone",
        // v43: the plugin of the six hosts; `claude` stays readable as its retired alias (the corpus, v1–v3)
        "plugin" | "Plugin" | "claude" | "Claude" => "plugin",
        // v43 (trait 3): Caddy relays the sign-in routes of app.dieidos.io, its address proven by cle-proxy (E7)
        "caddy" | "Caddy" => "caddy",
        "local" => "local",
        "railway" => "railway",
        "openclaw" => "openclaw",
        "passerelle" => "passerelle",
        "receveur" | "Receveur" => "receveur",
        // v36 (D.1 ter; [Decided] at v37): the SDK, a caller of the contract (outside_to_trinity)
        "sdk" => "sdk",
        // v45 (trait 18): the Créatures game server, an MCP client of trinity (S8), read under [cible]
        "creatures" | "Créatures" => "creatures",
        _ => return None,
    })
}
/// The keys of the oracle's `MACHINES`, in its order.
const MACHINE_KEYS: [&str; 34] = [
    "cœur", "coeur", "poste", "trinity", "moteur", "lanceur", "n8n", "navigateur", "exploitant", "dehors", "cellule", "appareil", "mur", "Mur", "poche",
    "Poche", "table", "Table", "telephone", "téléphone", "claude", "Claude", "local", "railway", "openclaw", "passerelle", "receveur", "Receveur",
    "plugin", "Plugin", "caddy", "Caddy", "creatures", "Créatures",
];
/// One of `MACHINES.values()`.
fn is_machine_value(s: &str) -> bool {
    machine_canon(s) == Some(s)
}
const GUARDIANS: [&str; 2] = ["cœur", "poste"];
pub const READERS: [&str; 3] = ["mur", "poche", "table"];
const PROTO_AUTH: [&str; 18] = [
    "mtls", "assertion-signee", "session", "bail-appareil", "signature-appareil", "jeton-cellule", "hmac", "preuve-ed25519", "jwt-appairage", "jeton-appairage",
    "jeton-provisionnement", "t1", "jeton-lecteur", "oauth2.1", "cle-developpeur", "standard-webhooks",
    // v43 (E7): X-Dieidos-Proxy-Key proves Caddy's X-Dieidos-Client-IP, between Caddy and the core only
    "cle-proxy",
    // v44: the post's local entry key, drawn at each start; proves a local process of the same
    // person to the post's SDK entry, between the SDK and the post only (trait 11)
    "cle-entree",
];
const PROTO_NOAUTH: [&str; 4] = ["aucune", "https", "stdio", "requetes-nommees"];
const PROTO_NATURE: [&str; 4] = ["mcp", "import", "appel", "volume"];
const PROTO_OTHER: [&str; 4] = ["certificat", "pkce-s256", "device-code", "elicitation"];
const SENSE_WORDS: [&str; 8] = ["presence", "convergence", "emergence", "transversal", "ecart", "client", "neutre", "encre"];
const LAYOUT_WORDS: [&str; 6] = ["couches", "colonnes", "rangée", "centre", "étoile", "déroulé"];
const GROUPS: [&str; 4] = ["cible", "à-blanc", "supposé", "retiré"];

pub fn proto_known(p: &str) -> bool {
    PROTO_AUTH.contains(&p) || PROTO_NOAUTH.contains(&p) || PROTO_NATURE.contains(&p)
}

/// D.1 bis: one inscribed path, `(a, b, routes)`; the matrix is read unordered.
struct Pair {
    to: &'static str,
    routes: Option<&'static [&'static str]>,
}
const R_SIGN_IN: &[&str] = &["/api/auth/", "/oauth/", "/.well-known/"];
/// Every route the public crate still checks: public endpoints only.
#[cfg(test)]
const R_PUBLIC: &[&str] = &["/api/auth/", "/oauth/", "/.well-known/", "=/", "/health", "/docs", "/openapi.json", "/sdk/v1/"];
const PAIRS: &[(&str, &str, Option<&[&str]>)] = &[
    ("trinity", "cœur", None),
    ("navigateur", "cœur", None),
    ("mur", "cœur", None),
    ("poche", "cœur", None),
    ("appareil", "cœur", None),
    ("table", "cœur", None),
    ("receveur", "cœur", None),
    ("cœur", "receveur", None),
    // v45 (trait 18): the game server to trinity by mcp.dieidos.io, a target not yet in the call matrix
    ("creatures", "trinity", None),
    ("lanceur", "cœur", None),
    ("exploitant", "cœur", None),
    ("navigateur", "cœur", Some(R_SIGN_IN)),
    ("plugin", "cœur", Some(R_SIGN_IN)),
    // v43 (trait 3): Caddy relays the sign-in routes only (sign_in), under cle-proxy (E7)
    ("caddy", "cœur", Some(R_SIGN_IN)),
    // the SDK signs in like the plugin (the contract's sign_in, trait 13)
    ("sdk", "cœur", Some(R_SIGN_IN)),
    ("mur", "cœur", Some(R_SIGN_IN)),
    ("dehors", "cœur", Some(&["=/", "/health", "/docs", "/openapi.json"])),
    ("cœur", "poste", None),
    ("cœur", "trinity", None),
    ("plugin", "trinity", None),
    ("navigateur", "poste", None),
    ("mur", "poste", None),
    ("table", "poste", None),
    // the engine's only contact is the API — the core's relay calls it (core_to_engine)
    ("cœur", "moteur", None),
    ("dehors", "trinity", None),
    // v36: the SDK calls trinity (the contract's outside_to_trinity)
    ("sdk", "trinity", None),
    // v43 (trait 11): the SDK on the desktop calls the person's post at its local entry (sdk_to_poste)
    ("sdk", "poste", Some(&["/sdk/v1/"])),
    ("telephone", "poche", None),
    // `mur` → trinity left with the board stream: the Mur reads the Blackboard
    // through the core (CONNEXIONS.svg, traits 8 and 14). v43: `table` → trinity left too — the Table
    // has no client of trinity (it calls the core alone, its CSP opens api. and the post only).
    ("poche", "trinity", None),
    ("poste", "railway", None),
    ("cœur", "railway", None),
    ("trinity", "railway", None),
    ("moteur", "railway", None),
    ("mur", "railway", None),
];
/// The public crate carries a platform-neutral subset of D.1 bis: no admin route, no retired lane.
#[cfg(test)]
#[test]
fn public_pairs_are_the_platform_neutral_subset() {
    for (a, b, routes) in PAIRS {
        assert!(!["n8n", "cellule"].contains(a) && !["n8n", "cellule"].contains(b), "retired lane {a} -> {b}");
        for r in routes.unwrap_or(&[]) {
            assert!(!r.contains(concat!("/api/", "admin/")), "admin route {r} on {a} -> {b}");
        }
    }
    for m in ["trinity", "moteur", "n8n", "cellule", "cœur", "lanceur", "passerelle", "mur", "poche", "table",
              "caddy", "receveur"] {
        assert!(repo_of(m).is_none(), "the public crate names no repository ({m})");
    }
    for (a, b, routes) in PAIRS {
        for r in routes.unwrap_or(&[]) {
            assert!(R_PUBLIC.contains(r), "an internal route {r} on {a} -> {b}");
        }
    }
}
fn pairs(a: &str, b: &str) -> Vec<Pair> {
    PAIRS
        .iter()
        .filter(|(x, y, _)| (*x == a && *y == b) || (*x == b && *y == a))
        .map(|(_, y, routes)| Pair { to: y, routes: *routes })
        .collect()
}

/// The groups `[…]` that open a line (a `]` inside `«…»` does not close), and the body after them.
fn brackets(line: &str) -> (Vec<String>, String) {
    let cs: Vec<char> = line.chars().collect();
    let mut b = Vec::new();
    let mut i = 0;
    while i < cs.len() && cs[i] == '[' {
        let mut j = i + 1;
        let mut q = 0i32;
        while j < cs.len() {
            match cs[j] {
                '«' => q += 1,
                '»' => q -= 1,
                ']' if q == 0 => break,
                _ => {}
            }
            j += 1;
        }
        b.push(cs[i + 1..j].iter().collect::<String>());
        i = j + 1;
        let mut k = i;
        while k < cs.len() && cs[k] == ' ' {
            k += 1;
        }
        i = k;
        if !(k < cs.len() && cs[k] == '[') {
            break;
        }
    }
    let rest: String = cs[i.min(cs.len())..].iter().collect();
    (b, rest.trim().to_string())
}

/// `([^\s:«»]+?)(?::(\d+))?` → (canonical machine, port).
fn machine_name(x: &str) -> (Option<&'static str>, Option<String>) {
    if x.is_empty() || x.contains(char::is_whitespace) || x.contains(['«', '»']) {
        return (None, None);
    }
    let (nm, port) = match x.split_once(':') {
        Some((a, p)) if !a.is_empty() && is_digits(p) => (a, Some(p.to_string())),
        Some(_) => return (None, None),
        None => (x, None),
    };
    (machine_canon(nm), port)
}

/// `base{«…»}` → (base, insts); `None` when the word is not of that shape.
fn split_inst(x: &str) -> (String, Option<Vec<String>>) {
    let k = x.find(['«', '»']).unwrap_or(x.len());
    let base = &x[..k];
    let mut rest = &x[k..];
    let mut insts = Vec::new();
    while !rest.is_empty() {
        let Some(after) = rest.strip_prefix('«') else { return (x.to_string(), None) };
        let Some(e) = after.find('»') else { return (x.to_string(), None) };
        let end = '«'.len_utf8() + e + '»'.len_utf8();
        insts.push(rest[..end].to_string());
        rest = &rest[end..];
    }
    (base.to_string(), Some(insts))
}

/// `re.match(NAME, s)`: the longest NAME at the start of `s`.
fn name_prefix(s: &str) -> Option<&str> {
    let run: usize = s.chars().take_while(|c| is_name_char(*c)).map(char::len_utf8).sum();
    let nm = s[..run].trim_end_matches('-');
    (!nm.is_empty() && !nm.starts_with('-')).then_some(nm)
}

/// `magasin NAME(«…»){0,2}( → magasin NAME)?`, whole: (name, insts).
fn store_parts(y: &str) -> Option<(String, Vec<String>)> {
    let rest = y.strip_prefix("magasin ")?;
    let (head, tail) = match rest.split_once(" → magasin ") {
        Some((h, t)) => (h, Some(t)),
        None => (rest, None),
    };
    let (base, ins) = split_inst(head);
    let ins = ins?;
    (is_name(&base) && ins.len() <= 2 && tail.is_none_or(is_name)).then_some((base, ins))
}

/// What a file carries from line to line: instance names, the drawing's objects.
#[derive(Default)]
struct FileReg {
    line_no: usize,
    object_names: BTreeMap<(String, String), String>,
    objects: BTreeSet<String>,
    /// v31: the voices each machine declares in the file (`[m] [voix a b]`, `[m] [voix x écrivain]`), wherever.
    voices_map: BTreeMap<String, BTreeSet<String>>,
    notions_ref: Vec<(usize, String)>,
    layouts_seen: usize,
}

/// A name of instance of the drawing's layer (§ 4.2.k), at its first appearance.
fn inst_seen(kind: &str, name: &str, insts: &[String], r: &mut R, reg: &mut FileReg) {
    if insts.is_empty() {
        return;
    }
    if insts.len() > 2 {
        r.e("LINE_REFUSED");
        return;
    }
    let k = (kind.to_string(), name.to_string());
    let v = insts.concat();
    match reg.object_names.get(&k) {
        Some(prev) if *prev != v => r.e("NAME_CONFLICT"),
        Some(_) => r.a(),
        None => {
            reg.object_names.insert(k, v);
        }
    }
}

/// What an object of a header or of the drawing's layer is (§ 4.2.j, § 4.2.k).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// `?`, the hole of one side of a header.
    Hole,
    Repo,
    /// A platform, a firm, a folder, a conversation, a team, a turn.
    Place,
    Store,
    Notion,
    /// `machine.name`, and the recipient `voix` under ↛.
    Voice,
    /// `machine/name`.
    Instance,
    Reader,
    Machine,
    Human,
    All,
    You,
    Service,
}

#[derive(Default, Clone)]
struct Obj {
    obj_name: String,
    class: Option<Class>,
    /// `machine.nom` or `machine/nom`.
    sub_voice: Option<(char, String)>,
}
impl Obj {
    fn of(obj_name: impl Into<String>, class: Option<Class>) -> Obj {
        Obj { obj_name: obj_name.into(), class, sub_voice: None }
    }
}

/// Where an object stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Actor,
    Recipient,
    /// The object of `[place …]` / `[style …]`.
    Object,
}

/// An actor or an addressee at `t[i]`; gives (object, next i).
fn parse_obj(t: &[String], mut i: usize, r: &mut R, reg: &mut FileReg, role: Role) -> (Obj, usize) {
    let w = t[i].clone();
    i += 1;
    // v35 (4.3.a, 13 d; [Decided] at v37): the hole of one side of the header
    if w == "?" {
        return (Obj { obj_name: "?".into(), class: Some(Class::Hole), sub_voice: None }, i);
    }
    if matches!(w.as_str(), "dépôt" | "cabinet" | "dossier" | "conversation" | "équipe" | "tour") && i < t.len() {
        let (base, ins) = split_inst(&t[i]);
        i += 1;
        let Some(ins) = ins.filter(|_| is_name(&base)) else {
            r.e("LINE_REFUSED");
            return (Obj::of(w, None), i);
        };
        inst_seen(&w, &base, &ins, r, reg);
        let class = if w == "dépôt" { Class::Repo } else { Class::Place };
        return (Obj::of(format!("{w} {base}"), Some(class)), i);
    }
    if w == "plateforme" {
        return (Obj::of(w, Some(Class::Place)), i);
    }
    if w == "magasin" || w == "notion" {
        if i >= t.len() {
            r.e("LINE_REFUSED");
            return (Obj::of(w, None), i);
        }
        let (base, ins) = split_inst(&t[i]);
        i += 1;
        let Some(ins) = ins.filter(|_| is_name(&base)) else {
            r.e("LINE_REFUSED");
            return (Obj::of(format!("{w} {base}"), None), i);
        };
        let class = if w == "magasin" { Class::Store } else { Class::Notion };
        if !ins.is_empty() {
            // the instance names are kept by the word the view writes
            inst_seen(&w, &base, &ins, r, reg);
            r.p();
            if !(w == "magasin" && role == Role::Actor) {
                r.a();
            }
        }
        if w == "notion" {
            reg.notions_ref.push((reg.line_no, base.clone()));
        }
        return (Obj::of(format!("{w} {base}"), Some(class)), i);
    }
    let (base, ins) = split_inst(&w);
    let Some(ins) = ins else {
        r.e("LINE_REFUSED");
        return (Obj::of(w, None), i);
    };
    // ([^\s./«»]+)([./])(NAME)
    if let Some((k, sep)) = base.char_indices().find(|(_, c)| *c == '.' || *c == '/') {
        let (m, n) = (&base[..k], &base[k + 1..]);
        if !m.is_empty() && !m.contains(char::is_whitespace) && is_name(n) {
            let (mn, _) = machine_name(m);
            let Some(mn) = mn else {
                r.e("CALL_PATH_REFUSED");
                return (Obj::of(base, None), i);
            };
            let (class, kind) = if sep == '.' { (Class::Voice, "voix") } else { (Class::Instance, "instance") };
            // v32 (4.2.j [Decided]): a voice is no longer P; an instance still is
            if sep != '.' {
                r.p();
            }
            if !ins.is_empty() {
                inst_seen(kind, &base, &ins, r, reg);
                r.p();
                r.a();
            }
            return (Obj { obj_name: mn.to_string(), class: Some(class), sub_voice: Some((sep, n.to_string())) }, i);
        }
    }
    let (mn, _port) = machine_name(&base);
    let Some(mn) = mn else {
        r.e("CALL_PATH_REFUSED");
        return (Obj::of(base, None), i);
    };
    let class = if READERS.contains(&mn) { Class::Reader } else { Class::Machine };
    if !ins.is_empty() {
        inst_seen("machine", mn, &ins, r, reg);
        r.p();
        if role != Role::Actor {
            r.a();
        }
    }
    (Obj::of(mn, Some(class)), i)
}

/// A header, as the lines under it read it.
#[derive(Default, Clone)]
struct Hdr {
    actor: Option<String>,
    arrow_word: Option<String>,
    dest: Option<String>,
    actor_obj: Option<Obj>,
    dest_obj: Option<Obj>,
    sub_voice: bool,
    dest_sub: bool,
    /// v31: the voice of each end, `.voix` (or `/instance`), as written.
    sub_written: Option<(char, String)>,
    dest_sub_written: Option<(char, String)>,
    /// v31: the header carries a protocol (`par …`).
    has_protocol: bool,
    human: bool,
    turn_place: bool,
    creature: bool,
    public: bool,
    voices_map: Vec<String>,
    bound_word: Option<String>,
    has_landmark: bool,
    firm_asked: bool,
    body_group: Option<String>,
    target_protocol: bool,
    /// v43 (E7): the header carries cle-proxy, Caddy's proof to the core
    proxy_protocol: bool,
    /// v44: the header carries cle-entree, the post's local entry key
    entry_protocol: bool,
    /// The path is inscribed in D.1 bis.
    pair: bool,
    /// v26: the seal's key and print, as the header writes them (1.2.10).
    seal_key: Option<String>,
    seal_print: Option<String>,
}

enum What {
    BodyGroup(Hdr),
    Decl(Hdr),
    Header(Hdr),
    /// The oracle stops on this line (an empty `[]`): the line is A, not judged.
    Crash,
}

fn is_issue(s: &str) -> bool {
    s.strip_prefix("issue ").is_some_and(is_name)
}
fn is_decl_word(x: &str) -> bool {
    ["application ", "module ", "magasin ", "transit ", "compte ", "dépôt ", "onglet ", "rôle "].iter().any(|p| x.starts_with(p))
        || x == "privé"
        || x.strip_prefix("voix ").and_then(|y| y.strip_suffix(" écrivain")).is_some_and(|v| !v.is_empty() && !v.contains(char::is_whitespace))
}
/// `compte NAME=\d+`, and with a unit.
fn is_count_decl(y: &str, unit: bool) -> bool {
    y.strip_prefix("compte ").and_then(|z| z.split_once('=')).is_some_and(|(n, v)| {
        let d = v.bytes().take_while(u8::is_ascii_digit).count();
        is_name(n) && d > 0 && if unit { is_unit(&v[d..]) } else { d == v.len() }
    })
}
/// `(plateforme|cabinet N|dossier N|conversation N|équipe N|tour N)`.
fn is_place(x: &str) -> bool {
    x == "plateforme" || ["cabinet ", "dossier ", "conversation ", "équipe ", "tour "].iter().any(|p| x.strip_prefix(p).is_some_and(is_name))
}
/// `\d+` then a unit made of no space, digit or one of `extra`.
fn num_then(x: &str, extra: &[char]) -> Option<(usize, usize)> {
    let d = x.bytes().take_while(u8::is_ascii_digit).count();
    let u: usize = x[d..].chars().take_while(|c| !(c.is_whitespace() || c.is_ascii_digit() || extra.contains(c))).map(char::len_utf8).sum();
    (d > 0).then_some((d, u))
}

fn classify_brackets(b: &[String], has_body: bool, r: &mut R, reg: &mut FileReg) -> What {
    let b0 = b[0].as_str();
    if b.len() == 1 && (GROUPS.contains(&b0) || is_issue(b0)) {
        return What::BodyGroup(Hdr { body_group: Some(b0.to_string()), ..Hdr::default() });
    }
    if b.len() == 2 && is_issue(b0) && GROUPS.contains(&b[1].as_str()) {
        r.p();
        return What::BodyGroup(Hdr { body_group: Some(b[1].clone()), ..Hdr::default() });
    }
    if b.len() == 1 {
        if let Some((w, x)) = b0.split_once(' ') {
            if (w == "retiré" || w == "cible") && !x.is_empty() && !x.contains(char::is_whitespace) {
                r.p();
                return What::BodyGroup(Hdr { body_group: Some(w.to_string()), ..Hdr::default() });
            }
        }
    }
    let t0 = toks(b0);
    if b0.starts_with("dépôt ") && !t0.iter().any(|w| w == "⇉" || w == "=>>") {
        let (bi, ins) = split_inst(b0);
        if let Some(ins) = ins.filter(|x| !x.is_empty()) {
            if let Some(nm) = bi.strip_prefix("dépôt ").filter(|n| is_name(n)) {
                if b.len() > 1 {
                    r.e("LINE_REFUSED");
                }
                inst_seen("dépôt", nm, &ins, r, reg);
                reg.objects.insert(nm.to_string());
                r.p();
                r.a();
                return What::Decl(Hdr::default());
            }
        }
        let w: Vec<&str> = b0.split(' ').collect();
        let ok = (w.len() == 2 && is_name(w[1]))
            || (w.len() == 5 && is_name(w[1]) && w[2] == "⇠" && w[3] == "dépôt" && is_name(w[4]))
            || (w.len() == 7 && is_name(w[1]) && w[2] == "↛" && w[3] == "dépôt" && is_name(w[4]) && w[5] == "par" && w[6] == "import");
        if !ok {
            r.e("LINE_REFUSED");
        }
        if b.len() > 1 {
            r.e("LINE_REFUSED");
        }
        return What::Decl(Hdr::default());
    }
    if b.len() == 1 && b0.strip_prefix("chemin ").is_some_and(is_name) {
        r.p();
        return What::Decl(Hdr::default());
    }
    if b0 == "mise-en-page" || b0.starts_with("mise-en-page ") {
        let w: Vec<&str> = b0.split_whitespace().skip(1).collect();
        if b.len() > 1 {
            r.e("LINE_REFUSED");
        }
        if w.is_empty() || !LAYOUT_WORDS.contains(&w[0]) {
            r.e("LINE_REFUSED");
        } else {
            r.p();
        }
        reg.layouts_seen += 1;
        if reg.layouts_seen > 1 {
            r.a();
        }
        return What::Decl(Hdr::default());
    }
    if b0.starts_with("état au point") {
        if b.len() > 1 {
            r.e("LINE_REFUSED");
        }
        // état au point (\d+) «([^»]+)»
        let ok = b0.strip_prefix("état au point ").and_then(|x| x.split_once(' ')).is_some_and(|(n, nm)| {
            is_digits(n) && nm.starts_with('«') && nm.ends_with('»') && nm.len() > 4 && !nm[2..nm.len() - 2].contains('»')
        });
        // a named state is [Decided], no longer read as P
        if !ok {
            r.e("LINE_REFUSED");
        }
        return What::Decl(Hdr::default());
    }
    if b0 == "hors-dessin" || b0 == "notion" || b0.starts_with("notion ") || b0 == "texte" || b0.starts_with("texte ") {
        r.e("CONSTRUCTION_UNKNOWN");
        return What::Decl(Hdr::default());
    }
    if b0.starts_with("place ") || b0.starts_with("style ") || b0 == "place" || b0 == "style" {
        return place_style(b0, b.len(), r, reg);
    }
    if b0 == "local" {
        if b.len() == 3 && b[1].strip_prefix("tour ").is_some_and(is_name) && b[2] == "soir" {
            r.p();
            return What::Header(Hdr { actor: Some("local".into()), turn_place: true, public: true, ..Hdr::default() });
        }
        let ok = b.len() == 2
            && (b[1].strip_prefix("intérieur ").is_some_and(is_name) || b[1].strip_prefix("tour ").is_some_and(is_name) || b[1].strip_prefix("créature ").is_some_and(is_name));
        if !ok {
            r.e("LOCAL_ONLY");
            return What::Header(Hdr::default());
        }
        // [local] [créature u], a Creature's Reaction (2.6.c [Proposed])
        if b[1].starts_with("créature") {
            r.p();
            return What::Header(Hdr { actor: Some("local".into()), turn_place: true, creature: true, ..Hdr::default() });
        }
        let turn_place = b[1].starts_with("tour");
        return What::Header(Hdr { actor: Some("local".into()), turn_place, public: turn_place, ..Hdr::default() });
    }
    if b.len() == 1 && b0 == "soir" {
        r.p();
        r.a();
        return What::Decl(Hdr::default());
    }
    if b.len() == 1 && b0.strip_prefix("magasin ").and_then(|x| x.strip_suffix(" lu")).is_some_and(is_name) {
        r.p();
        return What::Decl(Hdr::default());
    }
    if t0.is_empty() {
        return What::Crash;
    }
    // the declarations of C.9 on a machine
    let (b0base, b0ins) = if t0.len() == 1 { split_inst(&t0[0]) } else { (t0[0].clone(), None) };
    let (mn, port) = if t0.len() == 1 { machine_name(&b0base) } else { (None, None) };
    if mn.is_none() && t0.len() == 1 && b.len() >= 2 && is_decl_word(&b[1]) {
        r.e("CALL_PATH_REFUSED");
        return What::Decl(Hdr::default());
    }
    if let Some(mn) = mn.filter(|_| b.len() >= 2 && is_decl_word(&b[1])) {
        return machine_decl(mn, port, b0ins, b, r, reg);
    }
    // a declaration of voices: [machine] [voix x]… [hors-file]?
    if let Some(mn) = mn {
        let hf = b.iter().filter(|y| *y == "hors-file").count();
        if b.len() >= 2
            && !has_body
            && b[1..].iter().filter(|y| *y != "hors-file").all(|y| y.strip_prefix("voix ").is_some_and(is_name))
            && (hf == 0 || (b.last().is_some_and(|y| y == "hors-file") && hf == 1 && b.len() == 3))
            && b[1] != "hors-file"
        {
            if let Some(ins) = b0ins.as_ref().filter(|x| !x.is_empty()) {
                inst_seen("machine", mn, ins, r, reg);
                r.p();
            }
            if port.is_some() {
                r.a();
            }
            if hf > 0 {
                r.p();
            }
            let vs: Vec<String> = b[1..].iter().filter(|y| *y != "hors-file").map(|y| y["voix ".len()..].to_string()).collect();
            reg.objects.extend(vs.iter().cloned());
            return What::Decl(Hdr { actor: Some(mn.to_string()), voices_map: vs, ..Hdr::default() });
        }
    }
    What::Header(header(b, t0, r, reg))
}

/// `[place objet rangée r colonne c]` and `[style objet fond=… trait=…]`.
fn place_style(b0: &str, nb: usize, r: &mut R, reg: &mut FileReg) -> What {
    let kw = b0.split(' ').next().unwrap_or("");
    let tw: Vec<String> = toks(b0).into_iter().skip(1).collect();
    if nb > 1 {
        r.e("LINE_REFUSED");
    }
    let ot: Vec<String>;
    if kw == "place" {
        let k = tw.iter().position(|w| w == "rangée").unwrap_or(tw.len());
        ot = tw[..k].to_vec();
        let rest = &tw[k..];
        let pos = |s: &str| is_digits(s) && !s.starts_with('0');
        if !(rest.len() == 4 && rest[0] == "rangée" && pos(&rest[1]) && rest[2] == "colonne" && pos(&rest[3])) {
            r.e("LINE_REFUSED");
        }
    } else {
        let k = tw.iter().position(|w| w.contains('=')).unwrap_or(tw.len());
        ot = tw[..k].to_vec();
        let rest = &tw[k..];
        let mut keys: Vec<&str> = Vec::new();
        for w in rest {
            match w.split_once('=') {
                Some((key @ ("fond" | "trait"), v)) if !v.is_empty() && !v.contains(char::is_whitespace) => {
                    keys.push(key);
                    if key == "fond" && !SENSE_WORDS.contains(&v) {
                        r.e("LINE_REFUSED");
                    }
                    if key == "trait" && v != "plein" && v != "cible" {
                        r.e("LINE_REFUSED");
                    }
                }
                _ => r.e("LINE_REFUSED"),
            }
        }
        let set: BTreeSet<&str> = keys.iter().copied().collect();
        if keys.len() != set.len() {
            r.a();
        }
        if rest.is_empty() {
            r.a();
        }
    }
    if ot.is_empty() {
        r.e("LINE_REFUSED");
    } else if ot[0] == "onglet" && ot.len() == 2 {
        r.p();
        r.a();
    } else if ot.len() == 1 && first_char(&ot[0]).is_some_and(|c| SYMBOL_CHARS.contains(&c)) {
        r.p();
        r.a();
    } else {
        let (o, j) = parse_obj(&ot, 0, r, reg, Role::Object);
        if j < ot.len() {
            r.e("LINE_REFUSED");
        } else {
            match o.class {
                Some(Class::Machine | Class::Reader | Class::Notion | Class::Store | Class::Voice) => r.p(),
                Some(Class::Place) if kw == "style" => r.e("LINE_REFUSED"),
                Some(Class::Repo | Class::Place) => r.p(),
                Some(Class::Instance) => {
                    r.p();
                    r.a();
                }
                Some(_) => r.e("LINE_REFUSED"),
                None => {}
            }
        }
    }
    What::Decl(Hdr::default())
}

/// `[machine] [application …]`, `[magasin …]`, `[compte …]`, `[transit …]`, `[dépôt …]`,
/// `[onglet …]`, `[rôle …]`, `[voix x écrivain]`, `[privé]` (C.9, § 4.2.j).
fn machine_decl(mn: &'static str, port: Option<String>, b0ins: Option<Vec<String>>, b: &[String], r: &mut R, reg: &mut FileReg) -> What {
    if let Some(ins) = b0ins.as_ref().filter(|x| !x.is_empty()) {
        inst_seen("machine", mn, ins, r, reg);
        r.p();
        r.a();
    }
    let kind0 = b[1].split(' ').next().unwrap_or("");
    if port.is_some() && kind0 == "module" {
        if b.len() == 2 && b[1].strip_prefix("module ").is_some_and(is_name) {
            r.p();
        } else {
            r.a();
        }
    } else if port.is_some() {
        r.a();
    }
    let xs = &b[1..];
    let x = xs[0].as_str();
    let kind = x.split(' ').next().unwrap_or("");
    for y in xs {
        if let Some((nm, ins)) = store_parts(y).filter(|(_, ins)| !ins.is_empty()) {
            inst_seen("magasin", &nm, &ins, r, reg);
            r.p();
        }
        if let Some(nm) = y.strip_prefix("magasin ").and_then(name_prefix) {
            reg.objects.insert(nm.to_string());
        }
    }
    let mut reader_decl = false;
    if kind == "magasin" || (xs.len() == 1 && kind == "compte") {
        let n_stores = xs.iter().take_while(|y| y.starts_with("magasin")).count();
        let stores: Vec<&String> = xs.iter().filter(|y| y.starts_with("magasin")).collect();
        let tail = &xs[stores.len().min(xs.len())..];
        let _ = n_stores;
        // v26: an inherited count carries its source (4.2.j [Proposed])
        let tails: Vec<(&str, Option<&str>)> = tail.iter().map(|y| split_count(y)).collect();
        let ok = stores.iter().all(|y| store_parts(y).is_some()) && tail.len() <= 1 && tails.iter().all(|(y, _)| is_count_decl(y, false) || is_count_decl(y, true));
        if !ok {
            r.e("LINE_REFUSED");
        } else {
            for src in tails.iter().filter_map(|(_, s)| *s) {
                inherited_source(src, r, true);
            }
        }
        // a plain count — `[poste] [compte largeur=9]`, `[compte repousse=50pas]` —
        // is [Decided]; a store, and a count that carries an inherited source (4.2.j), stay P
        if kind == "magasin" || tails.iter().any(|(_, s)| s.is_some()) {
            r.p();
        }
    } else {
        if xs.len() > 1 {
            r.e("LINE_REFUSED");
        }
        let w: Vec<&str> = x.split(' ').collect();
        let mut okf = (matches!(w[0], "application" | "module") && w.len() >= 2 && w[1..].iter().all(|v| is_name(v)))
            || (matches!(w[0], "transit" | "dépôt") && w.len() == 2 && is_name(w[1]))
            // v35 (4.3.a, 13 d; [Decided] at v37): the machine's depot asked of D.1 ter
            || x == "dépôt ?"
            || (w[0] == "voix" && w.len() == 3 && is_name(w[1]) && w[2] == "écrivain")
            || x == "privé"
            || (w[0] == "onglet" && w.len() >= 2 && w[1..].iter().all(|v| is_name(v)))
            || (w[0] == "rôle" && w.len() == 2 && is_name(w[1]));
        if !okf && kind == "onglet" {
            let ws: Vec<String> = toks(x).into_iter().skip(1).collect();
            let parts: Vec<(String, Option<Vec<String>>)> = ws.iter().map(|w| split_inst(w)).collect();
            if !ws.is_empty() && parts.iter().all(|(b, ins)| ins.is_some() && is_name(b)) && parts.iter().any(|(_, ins)| ins.as_ref().is_some_and(|i| !i.is_empty())) {
                okf = true;
                for (b, ins) in &parts {
                    inst_seen("onglet", b, ins.as_deref().unwrap_or(&[]), r, reg);
                }
                r.p();
                r.a();
                reg.objects.extend(parts.iter().map(|(b, _)| b.clone()));
            }
        } else if kind == "onglet" {
            reg.objects.extend(x.split_whitespace().skip(1).map(String::from));
        }
        if !okf {
            r.e("LINE_REFUSED");
        }
        // v30 (2.3.e [Proposed]): a machine has one depot, the column's
        // v37: [dépôt ?], 4.3.a [Decided], no longer P
        if kind == "dépôt" && okf && w.len() >= 2 && x != "dépôt ?" {
            let d0 = w[1].split('«').next().unwrap_or("");
            match repo_of(mn) {
                Some(d) if d != d0 => r.e("NAME_CONFLICT"),
                Some(_) => {}
                None => r.e("REFERENCE_UNKNOWN"),
            }
        }
        // v32 (2.3.e [Decided]): the depot D.1 ter names is no longer P, lecteurs and cellule included
        let depot_named = kind == "dépôt" && w.len() >= 2 && repo_of(mn) == Some(w[1].split('«').next().unwrap_or(""));
        if kind == "dépôt" && okf && (READERS.contains(&mn) || mn == "cellule") {
            reader_decl = true;
            if !depot_named {
                r.p();
            }
        }
        if x.starts_with("transit") && GUARDIANS.contains(&mn) {
            r.e("LINE_REFUSED");
        }
        if kind == "onglet" || kind == "rôle" {
            reader_decl = true;
            if !READERS.contains(&mn) {
                r.e("LINE_REFUSED");
            }
        }
        // v32 (2.3.e [Decided]): a machine in the depot D.1 ter names is no longer P; v37: nor [dépôt ?]
        if !depot_named && x != "dépôt ?" {
            r.p();
        }
    }
    if !reader_decl && matches!(mn, "local" | "mur" | "poche" | "table" | "plugin" | "claude" | "cellule" | "dehors" | "exploitant" | "appareil") {
        r.a();
    }
    let mut out = Hdr { actor: Some(mn.to_string()), ..Hdr::default() };
    let wv: Vec<&str> = x.split(' ').collect();
    if wv.len() == 3 && wv[0] == "voix" && is_name(wv[1]) && wv[2] == "écrivain" {
        out.voices_map = vec![wv[1].to_string()];
    }
    What::Decl(out)
}

/// A header line: actor, arrow, addressee, then qualifiers, protocols, bounds; then places,
/// the seal, the voices; then the path against D.1 bis.
fn header(b: &[String], t: Vec<String>, r: &mut R, reg: &mut FileReg) -> Hdr {
    let mut hdr = Hdr::default();
    let mut i;
    match t[0].as_str() {
        "main" => {
            r.p();
            let ok = t.len() == 3 && is_sym_ref(&t[1], '▽') && t[2].strip_prefix('≤').is_some_and(|x| num_then(x, &[]).is_some_and(|(d, _)| is_unit(&x[d..])));
            if !ok {
                r.e("LINE_REFUSED");
            }
            hdr.actor = Some("main".into());
            hdr.voices_map = vec!["index".into(), "pouce".into(), "majeur".into()];
            i = t.len();
        }
        "humain" => {
            if t.len() < 2 || !is_ident(&t[1]) {
                r.e("NAME_INVALID");
            }
            hdr.actor = Some("humain".into());
            hdr.human = true;
            i = 2;
        }
        "chœur" | "choeur" => {
            hdr.actor = Some("chœur".into());
            i = 1;
            r.p();
        }
        "vous" | "service" => {
            hdr.actor = Some(t[0].clone());
            hdr.public = true;
            i = 1;
        }
        _ => {
            let (o, j) = parse_obj(&t, 0, r, reg, Role::Actor);
            i = j;
            hdr.actor = Some(o.obj_name.clone());
            hdr.sub_voice = o.sub_voice.is_some();
            hdr.sub_written = o.sub_voice.clone();
            let alone = i >= t.len();
            let inst_near = t[0].contains('«') || t.get(1).is_some_and(|x| x.contains('«'));
            if (alone && matches!(o.class, Some(Class::Notion | Class::Repo | Class::Place))) || (alone && o.class == Some(Class::Store) && !inst_near) {
                r.e("LINE_REFUSED");
            }
            hdr.actor_obj = Some(o);
        }
    }
    if i < t.len() {
        let mut fl = t[i].clone();
        i += 1;
        if fl == "=>>" {
            fl = "⇉".into();
        }
        if !matches!(fl.as_str(), "→" | "⇒" | "↛" | "⇢" | "⇉") {
            r.e("LINE_REFUSED");
        }
        hdr.arrow_word = Some(fl.clone());
        if fl == "⇉" {
            r.e("CONSTRUCTION_UNKNOWN");
        }
        if i >= t.len() {
            r.e("LINE_REFUSED");
            return hdr;
        }
        let d = t[i].clone();
        if d == "humain" {
            i += 1;
            r.p();
            hdr.dest = Some("humain".into());
            hdr.dest_obj = Some(Obj::of("", Some(Class::Human)));
            if i < t.len() && is_ident(&t[i]) {
                i += 1;
            }
        } else if d == "tout" {
            i += 1;
            hdr.dest = Some("tout".into());
            hdr.dest_obj = Some(Obj::of("", Some(Class::All)));
        } else if d == "vous" || d == "service" {
            i += 1;
            hdr.public = true;
            hdr.dest_obj = Some(Obj::of("", Some(if d == "vous" { Class::You } else { Class::Service })));
            hdr.dest = Some(d);
        } else if d == "voix" && fl == "↛" && hdr.actor.as_deref() == Some("chœur") {
            i += 2;
            r.p();
            hdr.dest = Some("voix".into());
            hdr.dest_obj = Some(Obj::of("", Some(Class::Voice)));
        } else {
            let (o, j) = parse_obj(&t, i, r, reg, Role::Recipient);
            i = j;
            hdr.dest = Some(o.obj_name.clone());
            hdr.dest_sub = o.sub_voice.is_some();
            hdr.dest_sub_written = o.sub_voice.clone();
            hdr.dest_obj = Some(o);
        }
        let class_of = |o: &Option<Obj>| o.as_ref().and_then(|o| o.class);
        if fl == "⇉" {
            let start = hdr.actor_obj.clone().unwrap_or_else(|| Obj::of(hdr.actor.clone().unwrap_or_default(), None));
            let end = hdr.dest_obj.clone().unwrap_or_default();
            for o in [start, end] {
                match o.class {
                    Some(Class::Repo) => r.p(),
                    Some(Class::Place) if o.obj_name.starts_with("conversation") => r.p(),
                    Some(Class::Place | Class::Instance) => r.a(),
                    Some(Class::Machine | Class::Reader | Class::Notion | Class::Store | Class::Voice) => {}
                    _ => r.e("LINE_REFUSED"),
                }
            }
        } else if matches!(class_of(&hdr.actor_obj), Some(Class::Notion | Class::Store | Class::Repo | Class::Place)) || matches!(class_of(&hdr.dest_obj), Some(Class::Notion | Class::Store | Class::Repo | Class::Place)) {
            r.e("LINE_REFUSED");
        }
        header_tail(&t, i, &fl, &mut hdr, r);
    }
    places_seal(b, &mut hdr, r, reg);
    // the paths
    let (a, d, fl) = (hdr.actor.clone(), hdr.dest.clone(), hdr.arrow_word.clone());
    if fl.is_some() && (a.as_deref() == Some("?") || d.as_deref() == Some("?")) {
        // v35 (4.3.a): asking the organisation of the call matrix, one side
        // only, under → or ↛, without a protocol. v37: 4.3.a [Decided], no longer P
        if !matches!(fl.as_deref(), Some("→" | "↛")) || (a.as_deref() == Some("?") && d.as_deref() == Some("?")) || hdr.has_protocol {
            r.e("LINE_REFUSED");
        }
    } else if a == d && (hdr.sub_voice || hdr.dest_sub) && fl.is_some() {
        // the switch between two voices of one machine (§ 4.2.j): not a path of D.1 bis. v31: under → only,
        // without a protocol; its voices declared by [m] [voix …] in the file
        if fl.as_deref() != Some("→") || hdr.has_protocol {
            r.e("LINE_REFUSED");
        }
        let declared = a.as_deref().and_then(|m| reg.voices_map.get(m));
        for v in [&hdr.sub_written, &hdr.dest_sub_written].into_iter().flatten() {
            if v.0 == '.' && !declared.is_some_and(|set| set.contains(&v.1)) {
                r.e("REFERENCE_UNKNOWN");
            }
        }
    } else if matches!(fl.as_deref(), Some("→" | "⇒" | "⇢")) && a.as_deref().is_some_and(is_machine_value) && d.as_deref().is_some_and(is_machine_value) {
        let (a, d) = (a.unwrap_or_default(), d.unwrap_or_default());
        if (a == "trinity" && d == "poste") || (a == "poste" && d == "trinity") {
            r.e("CALL_PATH_REFUSED");
        } else if pairs(&a, &d).is_empty() {
            r.e("CALL_PATH_REFUSED");
        } else {
            hdr.pair = true;
        }
    }
    if fl.as_deref() == Some("⇢") && hdr.bound_word.is_none() {
        r.e("LISTEN_UNBOUNDED");
    }
    hdr
}

/// The words after the addressee, in their order: qualifier of ↛, content, `par`, bound,
/// interval, delay, period, landmark.
fn header_tail(t: &[String], mut i: usize, fl: &str, hdr: &mut Hdr, r: &mut R) {
    let mut order = 0;
    // (4.3.f): each landmark of reading once in a header
    let (mut at_seen, mut before_seen) = (false, false);
    while i < t.len() {
        let mut x = t[i].clone();
        i += 1;
        // (4.3.f): the keyboard bound `<=500lignes`, as the reader reads it
        if let Some(rest) = x.strip_prefix("<=") {
            x = format!("≤{rest}");
        }
        let one_sign = x.chars().count() == 1 && first_char(&x).is_some_and(|c| SYMBOL_CHARS.contains(&c));
        if fl == "↛" && order == 0 && (one_sign || x == "¶" || x == "|Ⓨ|" || x == "voix") {
            if x == "voix" {
                i += 1;
            }
            r.p();
            order = 1;
            continue;
        }
        if fl == "↛" && order == 0 && x == "au" && i < t.len() && t[i] == "point" && (i + 1 >= t.len() || !is_digits(&t[i + 1])) {
            i += 1;
            r.p();
            order = 1;
            continue;
        }
        if x.starts_with('!') {
            if fl == "↛" {
                let mut sub = R::default();
                parse_words(vec![x.clone()], &mut sub, &mut Ctx::default(), &mut Names::new());
                r.err.extend(sub.err);
                if sub.proposed {
                    r.p();
                }
                if sub.amb {
                    r.a();
                }
            } else {
                r.e("LINE_REFUSED");
            }
            order = 9;
            continue;
        }
        if x == "par" {
            hdr.has_protocol = true;
            if fl == "⇉" {
                r.a();
            }
            if order >= 2 {
                r.e("LINE_REFUSED");
            }
            order = 2;
            if i >= t.len() {
                r.e("LINE_REFUSED");
                continue;
            }
            let pr = t[i].clone();
            i += 1;
            hdr.target_protocol |= pr.split('+').any(|p| p.split('≤').next() == Some("standard-webhooks"));
            hdr.proxy_protocol |= pr.split('+').any(|p| p.split('≤').next() == Some("cle-proxy"));
            hdr.entry_protocol |= pr.split('+').any(|p| p.split('≤').next() == Some("cle-entree"));
            protocols(&pr, fl, r);
            continue;
        }
        if let Some(xb) = x.strip_prefix('≤') {
            if order >= 3 {
                r.e("LINE_REFUSED");
            }
            order = 3;
            // ≤(\d+)([^\s\d,/]+)?(?:/(\d+)([^\s\d,]+))?
            let ok = num_then(xb, &[',', '/']).and_then(|(d, u)| {
                let after = &xb[d + u..];
                let whole = match after.strip_prefix('/') {
                    None => after.is_empty(),
                    Some(y) => num_then(y, &[',']).is_some_and(|(d2, u2)| u2 > 0 && d2 + u2 == y.len()),
                };
                whole.then_some(&xb[d..d + u])
            });
            match ok {
                None => r.e("LINE_REFUSED"),
                Some(u1) => {
                    hdr.bound_word = Some(x.clone());
                    if u1 == "lignes" && !xb.contains('/') {
                        // (4.3.f [Decided]): `≤nlignes` is a landmark, on a request only; under ⇢, only the
                        // listening's bound `≤n/d`
                        if fl == "⇢" {
                            r.e("LINE_REFUSED");
                        } else {
                            hdr.has_landmark = true;
                        }
                    } else if matches!(u1, "lieux" | "lignes" | "commande" | "usage") {
                        r.p();
                    }
                }
            }
            continue;
        }
        let interval = x.split_once("..").is_some_and(|(a, bb)| is_digits(a) && num_then(bb, &[',']).is_some_and(|(d, u)| u > 0 && d + u == bb.len()));
        if interval {
            if order == 3 && hdr.bound_word.is_some() {
                r.p();
            } else if order >= 3 {
                r.e("LINE_REFUSED");
            }
            order = 3;
            if hdr.bound_word.is_none() {
                hdr.bound_word = Some(x.clone());
            }
            r.p();
            continue;
        }
        let tnum = |s: &str| {
            let d = s.bytes().take_while(u8::is_ascii_digit).count();
            d > 0 && is_tunit(&s[d..])
        };
        if tnum(&x) {
            if order >= 4 {
                r.e("LINE_REFUSED");
            }
            order = 4;
            continue;
        }
        if let Some(per) = x.strip_prefix('↻') {
            let ok = match per.split_once("..") {
                Some((a, bb)) => tnum(a) && tnum(bb),
                None => tnum(per),
            };
            if ok {
                if order >= 5 {
                    r.e("LINE_REFUSED");
                }
                order = 5;
                r.p();
                continue;
            }
        }
        if x == "au" || x == "avant" {
            // (4.3.f [Decided]): a landmark rides a request, never ⇢
            if fl == "⇢" {
                r.e("LINE_REFUSED");
            }
            // [Decided] since; malformed or repeated, refused as the reader does: `au point 812`, `avant 1794048642254`
            let ok = if x == "au" {
                let point = t.get(i).is_some_and(|w| w == "point");
                if point {
                    i += 1;
                }
                let num = point && t.get(i).is_some_and(|w| is_digits(w));
                if num {
                    i += 1;
                }
                let once = !at_seen;
                at_seen = true;
                num && once
            } else {
                let num = t.get(i).is_some_and(|w| is_digits(w));
                if num {
                    i += 1;
                }
                let once = !before_seen;
                before_seen = true;
                num && once
            };
            if !ok {
                r.e("LINE_REFUSED");
            }
            hdr.has_landmark = true;
            order = 6;
            continue;
        }
        if is_digits(&x) {
            r.e("UNIT_MISSING");
            continue;
        }
        r.e("LINE_REFUSED");
    }
}

/// `par p1+p2≤…`: the closed list of D.1 quater, and ⇒ must authenticate.
fn protocols(pr: &str, fl: &str, r: &mut R) {
    let mut protos: Vec<&str> = Vec::new();
    for p in pr.split('+') {
        // ([a-z0-9.\-]+)((?:≤\d+[^\s\d,≤+]+)*)
        let nlen = p.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(p.len());
        let nm = &p[..nlen];
        let mut tail = &p[nlen..];
        let mut units: Vec<&str> = Vec::new();
        let mut bad = nlen == 0;
        while !bad && !tail.is_empty() {
            match tail.strip_prefix('≤').and_then(|x| num_then(x, &[',', '≤', '+']).map(|du| (x, du))) {
                Some((x, (d, u))) if u > 0 => {
                    units.push(&x[d..d + u]);
                    tail = &x[d + u..];
                }
                _ => bad = true,
            }
        }
        if bad {
            r.e("LINE_REFUSED");
            continue;
        }
        protos.push(nm);
        for (j, u) in units.iter().enumerate() {
            if j > 0 && is_tunit(u) {
                r.e("LINE_REFUSED");
            } else {
                r.p();
            }
        }
        if proto_known(nm) {
            if matches!(nm, "appel" | "aucune" | "volume") {
                r.p();
            }
        } else if PROTO_OTHER.contains(&nm) {
            r.p();
        } else {
            r.e("LINE_REFUSED");
        }
        if fl == "⇒" && PROTO_NOAUTH.contains(&nm) {
            r.e("LINE_REFUSED");
        }
    }
    if fl == "⇒" && !protos.iter().any(|p| PROTO_AUTH.contains(p)) {
        if protos.iter().any(|p| PROTO_OTHER.contains(p)) {
            r.a();
        } else if !protos.iter().any(|p| !proto_known(p)) {
            r.e("LINE_REFUSED");
        }
    }
}

/// The groups after the first: places, the seal in its order, the voices, the view.
fn places_seal(b: &[String], hdr: &mut Hdr, r: &mut R, reg: &mut FileReg) {
    let mut stage = 0;
    let mut seal: Vec<usize> = Vec::new();
    for x in &b[1..] {
        let (xb, xins) = split_inst(x);
        if let Some(ins) = xins.as_ref().filter(|v| !v.is_empty()) {
            if is_place(&xb) || xb == "dossier" || xb == "cabinet" {
                if stage > 0 {
                    r.e("LINE_REFUSED");
                }
                let lk: Vec<&str> = xb.split(' ').collect();
                inst_seen(lk[0], lk.get(1).copied().unwrap_or(""), ins, r, reg);
                if lk.len() == 1 && lk[0] != "plateforme" {
                    r.e("LINE_REFUSED");
                } else {
                    r.p();
                }
                if lk.len() > 1 {
                    reg.objects.insert(lk[1].to_string());
                }
                if matches!(lk[0], "équipe" | "tour") {
                    hdr.public = true;
                }
                if lk[0] == "conversation" && hdr.actor.as_deref() == Some("cœur") {
                    r.e("LINE_REFUSED");
                }
                continue;
            }
        }
        if is_place(x) {
            if let Some((_, nm)) = x.split_once(' ') {
                reg.objects.insert(nm.to_string());
            }
            if stage > 0 {
                r.e("LINE_REFUSED");
            }
            if matches!(x.split(' ').next(), Some("équipe" | "tour")) {
                hdr.public = true;
            }
            if x.starts_with("conversation") && hdr.actor.as_deref() == Some("cœur") {
                r.e("LINE_REFUSED");
            }
            continue;
        }
        if x == "hors-file" {
            if !hdr.voices_map.is_empty() && hdr.arrow_word.is_none() && stage == 2 && hdr.actor.as_deref().is_some_and(is_machine_value) {
                r.p();
            } else {
                r.e("LINE_REFUSED");
            }
            continue;
        }
        if matches!(x.as_str(), "dossier" | "cabinet" | "cabinet ?") {
            r.p();
            if x != "cabinet ?" && hdr.arrow_word.as_deref() != Some("↛") {
                r.e("LINE_REFUSED");
            }
            if x == "cabinet ?" {
                hdr.firm_asked = true;
            }
            continue;
        }
        if let Some((k, v)) = x.split_once(' ') {
            let one_word = !v.is_empty() && !v.contains(char::is_whitespace);
            if let Some(ki) = ["rang", "point", "empreinte", "clé", "scellé", "rejoué"].iter().position(|s| *s == k).filter(|_| one_word) {
                if seal.last().is_some_and(|l| ki <= *l) {
                    r.e("LINE_REFUSED");
                }
                seal.push(ki);
                stage = 1;
                if k == "scellé" || k == "point" || k == "rejoué" {
                    if GUARDIAN_READING.with(|g| g.get()) {
                        // v32 (1.2.10 [Decided]): [rejoué …] in the guardian's reading is no longer P
                        if k != "rejoué" {
                            r.p();
                        }
                    } else {
                        r.e("SEAL_BY_AUTHOR");
                    }
                }
                if k == "rejoué" {
                    // v26 (1.2.10 [Proposed]): one does not replay oneself; a replay finds a print again
                    if !is_name(v) {
                        r.e("LINE_REFUSED");
                    } else if hdr.seal_key.as_deref() == Some(v) {
                        r.e("SEAL_BY_AUTHOR");
                    }
                    if hdr.seal_print.is_none() {
                        r.e("LINE_REFUSED");
                    }
                }
                match k {
                    "clé" => hdr.seal_key = Some(v.to_string()),
                    "empreinte" => hdr.seal_print = Some(v.to_string()),
                    _ => {}
                }
                if matches!(k, "rang" | "point" | "scellé") && !is_digits(v) {
                    r.e("LINE_REFUSED");
                }
                if k == "empreinte" && v == "?" {
                    // v33 (1.2.10): a request's hole on the print, under a
                    // header that asks (an arrow) only; elsewhere refused. v34: [Decided], no longer P
                    if hdr.arrow_word.is_none() {
                        r.e("LINE_REFUSED");
                    }
                } else if k == "empreinte" && !v.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
                    r.e("LINE_REFUSED");
                }
                continue;
            }
            if k == "voix" && v.split(' ').all(is_name) {
                stage = 2;
                hdr.voices_map = v.split(' ').map(String::from).collect();
                continue;
            }
            if k == "vue" && first_char(v) == Some('Ⓨ') && is_name(after_first(v)) {
                r.p();
                continue;
            }
        }
        r.e("LINE_REFUSED");
    }
}

/// A route `!«/…»` must be one of the matrix's routes for its path (D.1 bis).
fn route_check(hdr: &Hdr, content: &str, r: &mut R) {
    let Some(route) = content.strip_prefix("!«").and_then(|x| x.strip_suffix('»')) else { return };
    if !route.starts_with('/') || route.contains('»') || !hdr.pair {
        return;
    }
    let (Some(a), Some(d)) = (hdr.actor.as_deref(), hdr.dest.as_deref()) else { return };
    if d != "cœur" && d != "poste" {
        return;
    }
    for p in pairs(a, d) {
        let Some(routes) = p.routes.filter(|_| p.to == d) else { continue };
        for rt in routes {
            let hit = if let Some(x) = rt.strip_prefix('=') {
                route == x
            } else if rt.ends_with('/') {
                route.starts_with(rt) || format!("{route}/") == *rt
            } else {
                route == *rt || route.starts_with(&format!("{rt}/"))
            };
            if hit {
                return;
            }
        }
    }
    r.e("CALL_PATH_REFUSED");
}

/// The patterns of table 4.5.b: [Decided] since the v32, no longer read as P, never
/// refused. Kept as the place where a pattern of the table would be read.
fn pattern_check(_tk: &[String], _kind: &str, _r: &mut R) {}

// ─────────────────────────────── the file ───────────────────────────────

// The former name of `repo_of`, kept for the callers that still use it.
#[doc(hidden)]
pub use self::repo_of as depot_of;

/// A text is read as the oracle opens it: `\r\n` and a lone `\r` end a line.
fn universal_newlines(raw: &str) -> std::borrow::Cow<'_, str> {
    if raw.contains('\r') {
        std::borrow::Cow::Owned(raw.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        std::borrow::Cow::Borrowed(raw)
    }
}

const KEYS: [&str; 12] = ["Titre", "Accroche", "Partie", "Résultat", "Énoncé", "Construction", "Contrôle", "Statut", "Repris", "Propre", "Renvois", "Perdu"];

struct Block {
    start: usize,
    head: bool,
    hdr: Option<Hdr>,
    group: Option<String>,
    public: BTreeSet<&'static str>,
    line_count: usize,
    last: Option<&'static str>,
    voice_decl: Option<Hdr>,
    /// (4.3.f): a header alone that carries a landmark, waiting for a line under it.
    lone: Option<usize>,
    /// The headers alone with a landmark that no line came under: refused.
    orphans: Vec<usize>,
}

fn verdict(n: usize, l: &str, r: &R, kind: &'static str) -> Verdict {
    Verdict { line: n, level: r.level(), codes: r.err.clone(), kind, text: l.to_string() }
}

/// v26 (4.2.j [Proposed]): what an inherited number may name — the prints the seals carry, the cartouche's markers,
/// and the print of the block being read.
#[derive(Default)]
struct V26State {
    cited_prints: Option<BTreeSet<String>>,
    markers: BTreeSet<String>,
    running_counts: BTreeSet<String>,
    block_print: Option<String>,
}

thread_local! {
    static V26: std::cell::RefCell<V26State> = std::cell::RefCell::new(V26State::default());
    static KNOWN_PRINTS: std::cell::RefCell<Option<BTreeSet<String>>> = const { std::cell::RefCell::new(None) };
    /// v24 — the guardian's reading (1.2.10 [Proposed]): the journal as the guardian writes it; the reader chooses it.
    static GUARDIAN_READING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// v24 — the palindrome's word (6.4;): `palindrome:` then a pair of parties; a pair the Langage does not name
/// is refused (`MOTIF_REFUSED`).
fn is_motif(x: &str) -> bool {
    x.starts_with(crate::palindrome::PREFIX)
}

/// The analysis in the guardian's reading (`valide.py --gardien`, v24): `[scellé …]` and `[point …]` are the
/// guardian's own, not an author's.
pub fn check_text_guardian(raw: &str) -> Vec<Verdict> {
    GUARDIAN_READING.with(|g| g.set(true));
    let out = check_text(raw);
    GUARDIAN_READING.with(|g| g.set(false));
    out
}

/// The prints `[empreinte …]` that the seals of a text carry: what « known to the cabinet » means offline (v26).
pub fn seal_prints(raw: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut t = raw;
    while let Some(p) = t.find("[empreinte ") {
        let after = &t[p + "[empreinte ".len()..];
        let w = after.bytes().take_while(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b)).count();
        if w > 0 && after.as_bytes().get(w) == Some(&b']') {
            out.insert(after[..w].to_string());
        }
        t = &after[w..];
    }
    out
}

/// The analysis with the prints a corpus knows (the oracle reads every file of its run): an inherited number may
/// name any of them. Without it, a text knows the prints of its own seals.
pub fn with_known_prints<T>(prints: BTreeSet<String>, f: impl FnOnce() -> T) -> T {
    KNOWN_PRINTS.with(|k| *k.borrow_mut() = Some(prints));
    let out = f();
    KNOWN_PRINTS.with(|k| *k.borrow_mut() = None);
    out
}

/// The verdicts on every line of a `.aimer` text, in line order (the oracle's `check_file`).
pub fn check_text(raw: &str) -> Vec<Verdict> {
    let raw = &*universal_newlines(raw);
    let known = KNOWN_PRINTS.with(|k| k.borrow().clone()).unwrap_or_else(|| seal_prints(raw));
    V26.with(|v| *v.borrow_mut() = V26State { cited_prints: Some(known), ..V26State::default() });
    let mut res: Vec<Verdict> = Vec::new();
    let mut lines: Vec<&str> = raw.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let mut i = 0;
    let mut cross_refs: BTreeSet<String> = BTreeSet::new();
    if lines.first() == Some(&"[cartouche]") {
        res.push(verdict(1, lines[0], &R::default(), "cartouche"));
        i = 1;
        let mut cartouche_keys: BTreeSet<&str> = BTreeSet::new();
        while i < lines.len() && !lines[i].is_empty() {
            let l = lines[i];
            let mut r = R::default();
            cartouche_line(l, &mut r, &mut cartouche_keys, &mut cross_refs);
            res.push(verdict(i + 1, l, &r, "cartouche"));
            i += 1;
        }
        for k in KEYS {
            if k != "Accroche" && k != "Partie" && !cartouche_keys.contains(k) {
                // 2.6.d [Decided]: a missing key is refused (oracle v22; A before)
                res.push(Verdict { line: 1, level: 'R', codes: vec!["CARTOUCHE_KEY_MISSING"], kind: "cartouche-key", text: "(cartouche)".into() });
            }
        }
        i += 1;
    }
    if i < lines.len() && lines[i].starts_with("[vocabulaire]") {
        let mut r = R::default();
        let l = lines[i];
        for entry in l["[vocabulaire]".len()..].split('·').map(str::trim) {
            let rest = after_first(entry);
            let ok = first_char(entry).is_some_and(|c| SYMBOL_CHARS.contains(&c))
                && rest.len() > 1
                && rest.starts_with(' ')
                && !rest[1..].starts_with(char::is_whitespace)
                && !rest.ends_with(char::is_whitespace)
                && !rest[1..].contains("  ")
                && !rest[1..].contains(|c: char| c.is_whitespace() && c != ' ');
            if !ok {
                r.e("LINE_REFUSED");
            }
        }
        res.push(verdict(i + 1, l, &r, "vocabulary"));
        i += 1;
        if i < lines.len() && !lines[i].is_empty() {
            let mut r = R::default();
            r.e("LINE_REFUSED");
            res.push(verdict(i + 1, lines[i], &r, "vocabulary"));
        }
    }
    let mut names = Names::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut cur: Option<usize> = None;
    let mut reg = FileReg::default();
    // v31: a first reading collects the voices every machine declares in the file, wherever their declaration stands
    for l in &lines[i.min(lines.len())..] {
        if !l.starts_with('[') {
            continue;
        }
        let (b, _) = brackets(l);
        let Some(first) = b.first() else { continue };
        let head: String = first.chars().take_while(|c| !c.is_whitespace() && !matches!(c, '.' | ':' | '/' | '«')).collect();
        let Some(m) = machine_canon(&head) else { continue };
        for g in b.iter().skip(1) {
            if let Some(vs) = g.strip_prefix("voix ") {
                reg.voices_map.entry(m.to_string()).or_default().extend(vs.split_whitespace().filter(|w| *w != "écrivain").map(String::from));
            }
        }
    }
    let ids = drawing_ids(raw);
    while i < lines.len() {
        let l = lines[i];
        let n = i + 1;
        i += 1;
        if l.is_empty() {
            cur = None;
            continue;
        }
        let bi = match cur {
            Some(b) => b,
            None => {
                blocks.push(Block { start: n, head: true, hdr: None, group: None, public: BTreeSet::new(), line_count: 0, last: None, voice_decl: None, lone: None, orphans: Vec::new() });
                blocks.len() - 1
            }
        };
        cur = Some(bi);
        reg.line_no = n;
        let v = check_line(l, n, raw, &mut blocks[bi], &mut reg, &mut names, &ids, &cross_refs);
        res.push(v);
    }
    // the drawing's layer: a « notion x » as an object with no [notion x«…»] (§ 4.2.k)
    for (n, nb) in &reg.notions_ref {
        if !reg.objects.contains(nb) {
            if let Some(v) = res.iter_mut().find(|v| v.line == *n) {
                v.level = if v.codes.is_empty() { 'A' } else { 'R' };
            }
        }
    }
    // (4.3.f [Decided]): a landmark on a header alone, with no line under it in its block, is refused
    for b in &blocks {
        for p in b.orphans.iter().chain(b.lone.iter()) {
            if let Some(v) = res.iter_mut().find(|v| v.line == *p) {
                v.codes.push("LINE_REFUSED");
                v.level = 'R';
            }
        }
    }
    for b in &blocks {
        if b.public.len() > 1 {
            res.push(Verdict { line: b.start, level: 'R', codes: vec!["REGISTER_MIXED"], kind: "block", text: "(block)".into() });
        }
    }
    res.sort_by_key(|v| v.line);
    res
}

fn cartouche_line(l: &str, r: &mut R, cartouche_keys: &mut BTreeSet<&'static str>, cross_refs: &mut BTreeSet<String>) {
    // ^(\S+) (\.+) (.*)$
    let m = l.split_once(' ').and_then(|(k, rest)| {
        let dots = rest.bytes().take_while(|b| *b == b'.').count();
        (!k.is_empty() && !k.contains(char::is_whitespace) && dots > 0 && rest.as_bytes().get(dots) == Some(&b' ')).then(|| (k, dots, &rest[dots + 1..]))
    });
    if let Some((k, dots, text)) = m {
        if let Some(key) = KEYS.iter().find(|x| **x == k) {
            if k.chars().count() + 1 + dots != 16 {
                r.e("LINE_REFUSED");
            }
            if !cartouche_keys.insert(*key) {
                r.e("LINE_REFUSED");
            }
            if k == "Renvois" {
                // n°(\S+), every one
                cross_refs.clear();
                let mut t = text;
                while let Some(p) = t.find("n°") {
                    let after = &t[p + "n°".len()..];
                    let w: usize = after.chars().take_while(|c| !c.is_whitespace()).map(char::len_utf8).sum();
                    if w > 0 {
                        cross_refs.insert(after[..w].to_string());
                    }
                    t = &after[w..];
                }
            }
            return;
        }
    }
    if l.len() > 16 && l.as_bytes()[..16].iter().all(|b| *b == b' ') && !l[16..].starts_with(char::is_whitespace) {
        return;
    }
    if l.starts_with("CONTRAT-CODE") || l.starts_with("COMPTE-COURANT") {
        // v26 (4.2.j [Proposed]): the name a count's `@marqueur:` may cite
        let (is_contract, rest) = match (l.strip_prefix("CONTRAT-CODE:"), l.strip_prefix("COMPTE-COURANT:")) {
            (Some(x), _) => (true, Some(x)),
            (_, Some(x)) => (false, Some(x)),
            _ => (false, None),
        };
        if let Some(rest) = rest {
            let nm: String = rest.trim_start_matches(' ').chars().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-').collect();
            if !nm.is_empty() {
                V26.with(|v| {
                    let mut v = v.borrow_mut();
                    if is_contract {
                        v.markers.insert(nm);
                    } else {
                        v.running_counts.insert(nm);
                    }
                });
            }
        }
        return; // C.1 [Decided]: a marker, copied byte for byte
    }
    // 2.6.d [Proposed] (oracle v23): the third marker, copied byte for byte
    if l.starts_with("COUVRE-BLOCS") && l.split(' ').next().is_some_and(|w| !w.contains(char::is_whitespace)) {
        r.p();
        return;
    }
    r.e("LINE_REFUSED");
}

#[allow(clippy::too_many_arguments)]
fn check_line(l: &str, n: usize, raw: &str, blk: &mut Block, reg: &mut FileReg, names: &mut Names, ids: &BTreeSet<String>, cross_refs: &BTreeSet<String>) -> Verdict {
    let mut r = R::default();
    let mut ctx = Ctx { sup: blk.group.as_deref() == Some("supposé"), ..Ctx::default() };
    V26.with(|v| v.borrow_mut().block_print = None);
    if l.starts_with("[vocabulaire]") {
        r.e("LINE_REFUSED");
        return verdict(n, l, &r, "?");
    }
    if let Some(rest) = l.strip_prefix('¶') {
        note(rest, raw, blk.last, ids, &mut r);
        blk.last = Some("note");
        return verdict(n, l, &r, "note");
    }
    if l.starts_with('→') {
        let w: Vec<&str> = l.split(' ').collect();
        let vig = |s: &str| s.len() == 1 && matches!(s.as_bytes()[0], b'1'..=b'9');
        let ok = w.len() == 4
            && w[0].strip_prefix('→').is_some_and(vig)
            && w[1].chars().count() == 1
            && first_char(w[1]).is_some_and(|c| SYMBOL_CHARS.contains(&c))
            && vig(w[2])
            && matches!(w[3], "●n" | "●s" | "○" | "▫");
        if !ok {
            r.e("LINE_REFUSED");
        } else if w[0]["→".len()..] == *w[2] {
            r.e("DOOR_AMBIGUOUS");
        }
        blk.last = Some("door");
        blk.head = false;
        blk.line_count += 1;
        return verdict(n, l, &r, "door");
    }
    let hdr: Hdr;
    let body: String;
    if l.starts_with(' ') {
        let Some(h) = blk.hdr.clone() else {
            r.e("LINE_REFUSED");
            return verdict(n, l, &r, "?");
        };
        hdr = h;
        body = l.trim().to_string();
    } else if l.starts_with('[') {
        let (b, bd) = brackets(l);
        let what = classify_brackets(&b, !bd.is_empty(), &mut r, reg);
        if let What::Decl(h) | What::Header(h) = &what {
            if h.actor.as_deref() == Some("receveur") || h.dest.as_deref() == Some("receveur") || h.target_protocol {
                let receiver = matches!((h.actor.as_deref(), h.dest.as_deref()),
                    (Some("receveur"), Some("cœur")) | (Some("cœur"), Some("receveur")));
                let signed_exchange = receiver && h.arrow_word.as_deref() == Some("⇒") && h.target_protocol;
                // v36 (D.1 ter): the receiver, a machine of the contract,
                // outside [cible] too; standard-webhooks only signed, under ⇒, between the core and it.
                // v37: D.1 ter [Decided], no longer P
                if !(signed_exchange || h.arrow_word.is_none() && !h.target_protocol) {
                    r.e("CALL_PATH_REFUSED");
                }
            }
            // v43 (E7): cle-proxy proves Caddy's address to the core, and nothing else — between them only
            if h.proxy_protocol
                && !matches!((h.actor.as_deref(), h.dest.as_deref()), (Some("caddy"), Some("cœur")) | (Some("cœur"), Some("caddy")))
            {
                r.e("CALL_PATH_REFUSED");
            }
            // v44 (trait 11): cle-entree proves a local process of the same person to the post's SDK entry — between them only
            if h.entry_protocol
                && !matches!((h.actor.as_deref(), h.dest.as_deref()), (Some("sdk"), Some("poste")) | (Some("poste"), Some("sdk")))
            {
                r.e("CALL_PATH_REFUSED");
            }
        }
        match what {
            What::Crash => {
                let mut r = R::default();
                r.a();
                return verdict(n, l, &r, "?");
            }
            What::BodyGroup(h) => {
                if !blk.head || blk.group.is_some() || blk.line_count > 0 {
                    r.e("LINE_REFUSED");
                }
                blk.group = h.body_group;
                blk.last = Some("group");
                return verdict(n, l, &r, "group");
            }
            What::Decl(h) => {
                if !blk.head {
                    r.e("LINE_REFUSED");
                }
                if !h.voices_map.is_empty() {
                    match blk.voice_decl.as_mut() {
                        Some(dv) if dv.actor == h.actor => {
                            for v in &h.voices_map {
                                if !dv.voices_map.contains(v) {
                                    dv.voices_map.push(v.clone());
                                }
                            }
                        }
                        _ => blk.voice_decl = Some(h.clone()),
                    }
                }
                let (tk, _) = parse_end(toks(&bd), &mut r);
                if !tk.is_empty() {
                    r.e("LINE_REFUSED");
                }
                blk.last = Some("decl");
                return verdict(n, l, &r, "declaration");
            }
            What::Header(h) => {
                blk.public.insert(if h.public { "public" } else { "internal" });
                blk.hdr = Some(h.clone());
                // (4.3.f): a header with a landmark and no line under it is not a request
                if let Some(p) = blk.lone.take() {
                    blk.orphans.push(p);
                }
                if bd.is_empty() && h.has_landmark {
                    blk.lone = Some(n);
                }
                if bd.is_empty() {
                    blk.head = false;
                    blk.line_count += 1;
                    blk.last = Some("line");
                    if h.firm_asked {
                        r.a();
                    }
                    return verdict(n, l, &r, "header");
                }
                hdr = h;
                body = bd;
            }
        }
    } else {
        // a voice line: (NAME) +(.+)
        let k = l.find(' ').unwrap_or(l.len());
        let nm = &l[..k];
        let rest = l[k..].trim_start_matches(' ');
        let well = is_name(nm) && k < l.len() && !rest.is_empty();
        let in_hdr = blk.hdr.as_ref().filter(|h| well && h.voices_map.iter().any(|v| v == nm));
        let in_decl = blk.voice_decl.as_ref().filter(|d| well && d.voices_map.iter().any(|v| v == nm));
        if let Some(h) = in_hdr.or(in_decl) {
            r.p();
            hdr = h.clone();
        } else {
            r.e("LINE_REFUSED");
            return verdict(n, l, &r, "?");
        }
        body = rest.to_string();
        ctx.voice_line = true;
    }
    blk.head = false;
    blk.line_count += 1;
    blk.last = Some("line");
    blk.lone = None;
    V26.with(|v| v.borrow_mut().block_print = hdr.seal_print.clone());
    ctx.human = hdr.human;
    ctx.turn_place = hdr.turn_place;
    // a request to the engine now comes from the core's relay
    ctx.engine_request = matches!(hdr.actor.as_deref(), Some("cœur") | Some("coeur")) && hdr.dest.as_deref() == Some("moteur") && hdr.arrow_word.as_deref() == Some("→");
    ctx.creature = hdr.creature;
    let (mut tk, info) = parse_end(toks(&body), &mut r);
    let is_style = |x: &String| x.split_once('=').is_some_and(|(k, v)| matches!(k, "teinte" | "fond" | "trait" | "couleur") && !v.is_empty() && !v.contains(char::is_whitespace));
    if tk.iter().any(is_style) {
        r.e("LINE_REFUSED");
        tk.retain(|x| !is_style(x));
    }
    let mut arrow_qualifier: Option<String> = None;
    let mut two_tips = false;
    if tk.last().is_some_and(|x| is_inst(x)) {
        let w = tk.pop().unwrap_or_default();
        r.e("CONSTRUCTION_UNKNOWN");
        if tk.last().is_some_and(|x| x == "pointes=deux") {
            tk.pop();
            two_tips = true;
        }
        if hdr.arrow_word.is_none() {
            r.e("LINE_REFUSED");
        } else if tk.len() > 1 || tk.first().is_some_and(|x| !x.starts_with('!')) {
            r.e("LINE_REFUSED");
        } else {
            r.p();
            if hdr.arrow_word.as_deref() != Some("⇉") {
                r.a();
            }
            let inner = &w["«".len()..w.len() - "»".len()];
            if inner.split_whitespace().count() > 6 || inner.trim_end().ends_with('.') {
                r.a();
            }
        }
        arrow_qualifier = Some(w);
    }
    if arrow_qualifier.is_none() && tk.last().is_some_and(|x| x == "pointes=deux") {
        tk.pop();
        two_tips = true;
        arrow_qualifier = Some("pointes=deux".into());
    }
    if two_tips {
        if hdr.arrow_word.is_none() {
            r.e("LINE_REFUSED");
        } else if tk.len() > 1 || tk.first().is_some_and(|x| !x.starts_with('!')) {
            if arrow_qualifier.as_deref() == Some("pointes=deux") {
                r.e("LINE_REFUSED");
            }
        } else {
            r.e("CONSTRUCTION_UNKNOWN");
            if hdr.arrow_word.as_deref() != Some("⇉") {
                r.a();
            }
        }
    }
    ctx.measure = info.measure;
    ctx.count_group = info.count_group.clone();
    if let Some(rv) = &info.cross_ref {
        if !cross_refs.is_empty() && !cross_refs.contains(rv) {
            r.e("REFERENCE_UNKNOWN");
        }
        if cross_refs.is_empty() {
            r.e("REFERENCE_UNKNOWN");
        }
    }
    let any_info = info.cross_ref.is_some() || info.has_status || info.measure || info.count_group.is_some();
    // (4.3.f [Decided]): under ⇢, a listening has its bound only; `après ⇆t` is a request's
    if hdr.arrow_word.as_deref() == Some("⇢") && tk.len() >= 3 && matches!(tk[tk.len() - 2].as_str(), "après" | "apres") && is_sym_ref(&tk[tk.len() - 1], '⇆') {
        r.e("LINE_REFUSED");
    }
    let mut kind: &'static str = if !tk.is_empty() {
        parse_words(tk.clone(), &mut r, &mut ctx, names)
    } else if arrow_qualifier.is_some() {
        "arrow-word"
    } else if any_info {
        "fin seule"
    } else {
        "empty"
    };
    if info.count_group.is_some() && !ctx.count_done {
        r.e("LINE_REFUSED");
    }
    if !tk.is_empty() {
        pattern_check(&tk, kind, &mut r);
        if tk[0].starts_with('!') {
            route_check(&hdr, &tk[0], &mut r);
        }
    }
    // 4.3.c [Proposed]: under an exchange to a person, a junction
    // line is proposed, and the person's answer measures it; 4.1.c [Proposed]: ✓h confirms a
    // branch, ✗h refuses it and the line stays possible (∅h withdrew it already, [Decided]).
    if kind == "junction" {
        if hdr.dest.as_deref() == Some("humain") {
            if info.measure {
                r.e("LINE_REFUSED");
            } else {
                r.p();
                kind = "proposed-junction";
            }
        } else if matches!(info.mark, Some('✓' | '✗')) {
            r.p();
        }
    }
    // v26 (6.1.e, 7.a [Proposed]): under [supposé], a source's row withdrawn by ∅h — a row of the path is a sealed
    // verdict, hence an act: the line of a named Trace, measured ∅h. The analysis reads the proof; it does not play it.
    // v32 (6.1.e [Decided]): the proof is no longer read as P
    let from_engine = hdr.actor.as_deref() == Some("moteur");
    if from_engine && !tk.is_empty() && !matches!(kind, "path" | "proposal" | "content") {
        r.e("ENGINE_OUTPUT_REFUSED");
    }
    if from_engine && info.measure {
        r.e("ENGINE_OUTPUT_REFUSED");
    } else if info.measure
        && !info.hole
        && hdr.arrow_word.as_deref().is_some_and(|f| f != "⇒")
        && hdr.actor.as_deref().is_some_and(|a| !matches!(a, "humain" | "vous" | "service" | "main" | "chœur") && !READERS.contains(&a))
    {
        // v29 (4.1.f [Proposed]): a machine that carries a person's named measure
        // (✓h, ✗h, ∅h), the relay, is admitted under ⇒ only. A reader (mur, poche, table) is the person's screen: its
        // gesture is the native channel, not a relay; the hole ✓? is not a measure carried.
        r.e("LINE_REFUSED");
    }
    if !from_engine && tk.iter().any(|t| is_motif(t)) {
        r.e("MOTIF_REFUSED");
    }
    if hdr.has_landmark && kind != "request" && !body.contains('?') {
        r.e("LINE_REFUSED");
    }
    if kind == "request" && hdr.arrow_word.is_none() && !matches!(hdr.actor.as_deref(), Some("chœur" | "main")) {
        r.a();
    }
    let to_core = hdr.actor.as_deref() == Some("trinity") && hdr.dest.as_deref() == Some("cœur") && !info.measure;
    if kind == "proposal" && to_core {
        r.a();
    }
    if kind == "edge" && to_core && (body.contains("⇆:") || body.contains("⊐:")) {
        r.a();
    }
    verdict(n, l, &r, kind)
}

/// `¶(IDENT)? +«[^»]*»`, and what the note annotates.
fn note(rest: &str, raw: &str, last: Option<&str>, ids: &BTreeSet<String>, r: &mut R) {
    let k = rest.find(' ').unwrap_or(rest.len());
    let id = &rest[..k];
    let after = rest[k..].trim_start_matches(' ');
    let well = (id.is_empty() || is_ident(id))
        && rest[k..].starts_with(' ')
        && after.starts_with('«')
        && after.ends_with('»')
        && after.len() >= 4
        && !after[2..after.len() - 2].contains('»');
    if !well {
        r.e("LINE_REFUSED");
    } else if !id.is_empty() {
        if names_symbol_ref(raw, id) {
        } else if ids.contains(id) {
            r.p();
        } else if machine_canon(id).is_some() && machine_ref(raw, id) {
            r.a();
        } else {
            r.e("NOTE_ORPHAN");
        }
    } else if matches!(last, None | Some("note")) {
        r.e("NOTE_ORPHAN");
    }
}

/// `[⇆⇅⊐⊏▽△ⓉⓎ]id(?![a-z0-9-])` somewhere in the text.
fn names_symbol_ref(raw: &str, id: &str) -> bool {
    raw.match_indices(id).any(|(k, _)| {
        let before = raw[..k].chars().next_back();
        let after = raw[k + id.len()..].chars().next();
        before.is_some_and(|c| SYMBOL_CHARS.contains(&c)) && !after.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

/// `\[m[\]«: ./]|[ ⇉→⇒↛⇢] m[\]«: ./]`.
fn machine_ref(raw: &str, m: &str) -> bool {
    raw.match_indices(m).any(|(k, _)| {
        let after = raw[k + m.len()..].chars().next();
        let after_ok = after.is_some_and(|c| matches!(c, ']' | '«' | ':' | ' ' | '.' | '/'));
        let mut back = raw[..k].chars().rev();
        let b1 = back.next();
        let b2 = back.next();
        let before_ok = b1 == Some('[') || (b1 == Some(' ') && b2.is_some_and(|c| matches!(c, ' ' | '⇉' | '→' | '⇒' | '↛' | '⇢')));
        before_ok && after_ok
    })
}

/// The names of the drawing's objects (§ 4.2.k) that a `¶id` may annotate.
fn drawing_ids(raw: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let run = |s: &str| -> usize { s.chars().take_while(|c| is_name_char(*c)).map(char::len_utf8).sum() };
    // (?:\[|⇉ |=>> )(?:notion|magasin|dépôt) (NAME)(?=[\]« ])
    for lead in ["[", "⇉ ", "=>> "] {
        for kw in ["notion ", "magasin ", "dépôt "] {
            let pat = format!("{lead}{kw}");
            for (k, _) in raw.match_indices(&pat) {
                let s = &raw[k + pat.len()..];
                let e = run(s);
                if is_name(&s[..e]) && s[e..].starts_with([']', '«', ' ']) {
                    out.insert(s[..e].to_string());
                }
            }
        }
    }
    // (?:cabinet|dossier|conversation|équipe|tour) (NAME)(?=[\]«])
    for kw in ["cabinet ", "dossier ", "conversation ", "équipe ", "tour "] {
        for (k, _) in raw.match_indices(kw) {
            let s = &raw[k + kw.len()..];
            let e = run(s);
            if is_name(&s[..e]) && s[e..].starts_with([']', '«']) {
                out.insert(s[..e].to_string());
            }
        }
    }
    // \[magasin (NAME)
    for (k, _) in raw.match_indices("[magasin ") {
        if let Some(nm) = name_prefix(&raw[k + "[magasin ".len()..]) {
            out.insert(nm.to_string());
        }
    }
    // \[(?:voix|onglet) ([^\]]+)\]
    for kw in ["[voix ", "[onglet "] {
        for (k, _) in raw.match_indices(kw) {
            let s = &raw[k + kw.len()..];
            let Some(e) = s.find(']') else { continue };
            if e == 0 || s[..e].contains('\n') && false {
                continue;
            }
            for w in toks(&s[..e]) {
                if w != "écrivain" {
                    out.insert(split_inst(&w).0);
                }
            }
        }
    }
    // [\[ ](?:MACHINES)[./](NAME)
    for m in MACHINE_KEYS {
        for (k, _) in raw.match_indices(m) {
            let before = raw[..k].chars().next_back();
            let s = &raw[k + m.len()..];
            if before.is_some_and(|c| c == '[' || c == ' ') && s.starts_with(['.', '/']) {
                if let Some(nm) = name_prefix(&s[1..]) {
                    out.insert(nm.to_string());
                }
            }
        }
    }
    out
}

// ─────────────────────────────── the connected corpus ───────────────────────────────

/// `([ⓉⓎ▽△⊐])(NAME)(?![a-z0-9α-ω-])(«)?`, every match: (symbol + name, renamed).
fn node_toks(l: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for (k, c) in l.char_indices() {
        if !matches!(c, 'Ⓣ' | 'Ⓨ' | '▽' | '△' | '⊐') {
            continue;
        }
        let s = &l[k + c.len_utf8()..];
        let e: usize = s.chars().take_while(|c| is_name_char(*c)).map(char::len_utf8).sum();
        if is_name(&s[..e]) {
            out.push((format!("{c}{}", &s[..e]), s[e..].starts_with('«')));
        }
    }
    out
}

/// The nodes the base (socle, then journal) names, notes left out.
pub fn corpus_known<'a>(texts: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut known = BTreeSet::new();
    for raw in texts {
        for l in universal_newlines(raw).split('\n') {
            if !l.starts_with('¶') {
                known.extend(node_toks(l).into_iter().map(|(k, _)| k));
            }
        }
    }
    known
}

/// 4.2.k [Décidé]: a branch names the nodes it alone adds, at their first appearance; a file
/// read as a branch is a whole branch.
pub fn branch_names(raw: &str, known: &BTreeSet<String>, whole: bool) -> BTreeSet<String> {
    let head = |l: &str| ["[issue ", "[supposé]", "[à-blanc]", "[cible", "[retiré"].iter().any(|p| l.starts_with(p));
    let mut names = BTreeSet::new();
    let raw = universal_newlines(raw);
    for blk in raw.split("\n\n") {
        let ls: Vec<&str> = blk.split('\n').filter(|l| !l.trim().is_empty()).collect();
        if ls.first().is_some_and(|l| whole || head(l)) {
            for l in &ls {
                for (k, renamed) in node_toks(l) {
                    if !known.contains(&k) && (renamed || whole) {
                        names.insert(k);
                    }
                }
            }
        }
    }
    names
}

/// A view is read against the base: NODE_UNKNOWN [Proposé]; a view renames no node.
pub fn view_check(res: &mut [Verdict], known: &BTreeSet<String>, own: &BTreeSet<String>) {
    for v in res.iter_mut() {
        if matches!(v.kind, "cartouche" | "cartouche-key" | "vocabulary" | "note" | "block") || v.text.starts_with('¶') {
            continue;
        }
        let mut amb = false;
        for (k, renamed) in node_toks(&v.text) {
            if own.contains(&k) {
                continue;
            }
            if !known.contains(&k) {
                v.codes.push("NODE_UNKNOWN");
            } else if renamed {
                amb = true;
            }
        }
        if !v.codes.is_empty() {
            v.level = 'R';
        } else if amb {
            v.level = 'A';
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_patterns() {
        assert!(is_name("t1") && is_name("θd") && !is_name("-a") && !is_name("a-") && !is_name("A"));
        assert!(is_ident("c/t1") && !is_ident("c/t1/x"));
        assert!(is_dec_unit("120€") && is_dec_unit("1,5h") && !is_dec_unit("12") && is_dec("0,6"));
        assert!(is_date("2026-11-08") && is_date("2026-11-08T08:30") && !is_date("2026-11-8"));
        // the form is not enough: the day must exist
        assert!(is_real_date("2026-11-08") && is_real_date("2028-02-29") && is_real_date("2026-12-31T23:59"));
        assert!(!is_real_date("2026-13-45") && !is_real_date("2026-02-29") && !is_real_date("2026-04-31") && !is_real_date("2026-12-01T24:00"));
        assert!(is_action("12") && is_action("γ") && !is_action("13") && !is_action("0"));
        let e = edge("⇅θd≥120h@fee_rate").unwrap();
        assert_eq!((e.sym, e.eref, e.mm), ('⇅', Some("θd"), Some("≥120h@fee_rate")));
        let e = edge("⇆t4:7!entrust").unwrap();
        assert_eq!((e.eref, e.act, e.named_act), (Some("t4"), Some("7"), Some("entrust")));
        assert!(measure("∅h≤5s").is_some_and(|m| m.delay) && measure("✓?").is_some());
    }

    #[test]
    fn bodies() {
        let mut names = Names::new();
        let mut kind = |s: &str| {
            let mut r = R::default();
            let mut c = Ctx::default();
            let k = parse_words(toks(s), &mut r, &mut c, &mut names);
            (k, r.level(), r.err.clone())
        };
        assert_eq!(kind("Ⓨa ⇆t1:3 Ⓣi ⊐s =2"), ("edge", 'D', vec![]));
        assert_eq!(kind("Ⓨa ⇆:3 Ⓣi sûr(1,3)"), ("proposal", 'D', vec![]));
        assert_eq!(kind("Ⓨa Ⓣi ▽m:sûr(1,3) ▽m4:à-voir(2,4)@refused_p/si:yes"), ("path", 'D', vec![]));
        assert_eq!(kind("Ⓣi ⇆t1:3 Ⓣj").2, vec!["EDGE_PAIR_REFUSED"]);
        assert_eq!(kind("Ⓨl ⇆t1:2 Ⓣcourses 120€").1, 'P');
    }
}
