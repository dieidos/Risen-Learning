//! The two forms of any `.aimer` text, glyph and keyboard (SPEC-rust-interpreter lot 2).
//!
//! `to_keyboard` writes every sign and every word of the Langage in its keyboard form
//! (annexe B); `to_glyph` reads it back. For any text the glyph form of which this module
//! produced, `to_glyph(to_keyboard(x)) == x` **to the byte** — the oracle reads glyphs only, so
//! this is how the keyboard form is proved.
//!
//! What never changes: the cartouche (copied to the byte), the free text of the names `«…»`
//! (only the guillemets become `"…"`), the notes' text, the trade labels of the vocabulary, and
//! the free units (`120€`). The keyboard form is « without glyph » for the signs and the words of
//! the Langage, not ASCII throughout.
//!
//! A keyboard form that only its place tells apart (C.7) is read by its place: `o`, `_`, `*n`,
//! `*s` are contacts only as the last word of a gate; `+h`, `-h`, `0h` are measures only at the
//! end of a line (before a status or a renvoi); `+`, `-`, `0` alone are a validation; `no8b` is
//! a renvoi only as the last word; a plain word of the closed keyword list is accented back only
//! inside a group `[…]`.
//!
//! Annexe B, as versed on: `*` for ↻ (4.1.h) and `%id` `%ho` `%an` for the status ≡ ≅ ≈
//! (4.1.e bis) are [Decided]; `>=` for ≥, `'xx` for the Greek letters (4.1.b), `x` for × between
//! digits and the closed list of the Langage's accented words are [Proposed].

use crate::cst::{parse_cst, NodeKind};
use crate::syntax::{GREEK, SYMBOLS};

/// The Langage's own accented words and their keyboard form. Within a group `[…]` they are
/// reserved: a plain `depot` there is read back as `dépôt`.
const KEYWORDS: &[(&str, &str)] = &[
    ("cœur", "coeur"),
    ("chœur", "choeur"),
    ("état", "etat"),
    ("rangée", "rangee"),
    ("clé", "cle"),
    ("dépôt", "depot"),
    ("à-blanc", "a-blanc"),
    ("supposé", "suppose"),
    ("retiré", "retire"),
    ("privé", "prive"),
    ("écrivain", "ecrivain"),
    ("étoile", "etoile"),
    ("déroulé", "deroule"),
    ("intérieur", "interieur"),
    ("équipe", "equipe"),
    ("rôle", "role"),
    ("après", "apres"),
    ("scellé", "scelle"),
    ("rejoué", "rejoue"),
];

/// Signs written the same way wherever they stand (outside names).
const SIGNS: [(&str, &str); 10] = [
    ("-/>", "↛"), // listed before `->` so the longer keyboard form is tried first
    ("->", "→"),
    ("=>", "⇒"),
    ("~>", "⇢"),
    ("<~", "⇠"),
    ("<=", "≤"),
    (">=", "≥"),
    ("<|", "⟨"),
    ("|>", "⟩"),
    ("##", "¶"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    ToKeyboard,
    ToGlyph,
}

/// The glyph form, from the keyboard form.
pub fn to_glyph(src: &str) -> String {
    convert(src, Dir::ToGlyph)
}

/// The keyboard form, from the glyph form.
pub fn to_keyboard(src: &str) -> String {
    convert(src, Dir::ToKeyboard)
}

fn convert(src: &str, dir: Dir) -> String {
    let cst = parse_cst(src);
    let kinds = cst.line_kinds();
    let mut out = String::with_capacity(src.len() + src.len() / 8);
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let (body, nl) = match line.strip_suffix("\r\n") {
            Some(b) => (b, "\r\n"),
            None => match line.strip_suffix('\n') {
                Some(b) => (b, "\n"),
                None => (line, ""),
            },
        };
        let kind = kinds.get(i).copied().unwrap_or(NodeKind::Error);
        match kind {
            NodeKind::CartoucheLine | NodeKind::Blank => out.push_str(body),
            _ => out.push_str(&line_form(body, kind, dir)),
        }
        out.push_str(nl);
    }
    out
}

/// One piece of a line: spaces, a name, a bracket, or a word.
#[derive(Debug)]
enum Seg<'a> {
    Space(&'a str),
    Name(&'a str),
    Open,
    Close,
    Word(&'a str),
}

/// Cut a line into pieces, keeping every byte. A name opens on `«` (glyph) or `"` (keyboard),
/// anywhere: outside a name, the keyboard form has no other `"`.
fn segments(line: &str, dir: Dir) -> Vec<Seg<'_>> {
    let (open, close) = match dir {
        Dir::ToKeyboard => ('«', '»'),
        Dir::ToGlyph => ('"', '"'),
    };
    let mut out = Vec::new();
    let b = line.as_bytes();
    let mut i = 0;
    while i < line.len() {
        let c = line[i..].chars().next().expect("char boundary");
        if c == ' ' || c == '\t' {
            let mut j = i;
            while j < line.len() && (b[j] == b' ' || b[j] == b'\t') {
                j += 1;
            }
            out.push(Seg::Space(&line[i..j]));
            i = j;
        } else if c == open {
            let start = i + c.len_utf8();
            let end = match line[start..].find(close) {
                Some(k) => start + k + close.len_utf8(),
                None => line.len(),
            };
            out.push(Seg::Name(&line[i..end]));
            i = end;
        } else if c == '[' && dir == Dir::ToGlyph && line[i..].starts_with("[-") {
            // `[-` is the Perspective at the keyboard: a word, never a bracket (no group opens on `-`)
            let j = word_end(line, i + 2, open);
            out.push(Seg::Word(&line[i..j]));
            i = j;
        } else if c == '[' {
            out.push(Seg::Open);
            i += 1;
        } else if c == ']' {
            out.push(Seg::Close);
            i += 1;
        } else {
            // `-]` opening a word is the Skill at the keyboard: its `]` closes nothing
            let from = if dir == Dir::ToGlyph && line[i..].starts_with("-]") { i + 2 } else { i + c.len_utf8() };
            let j = word_end(line, from, open);
            out.push(Seg::Word(&line[i..j]));
            i = j;
        }
    }
    out
}

fn word_end(line: &str, from: usize, open: char) -> usize {
    let mut j = from;
    while j < line.len() {
        let d = line[j..].chars().next().expect("char boundary");
        if d == ' ' || d == '\t' || d == '[' || d == ']' || d == open {
            break;
        }
        j += d.len_utf8();
    }
    j
}

/// The place of a word in its line.
#[derive(Clone, Copy)]
struct Place {
    kind: NodeKind,
    in_group: bool,
    /// The index of the word in the body (outside the groups), and the count of body words.
    body_index: usize,
    body_count: usize,
}

fn line_form(line: &str, kind: NodeKind, dir: Dir) -> String {
    let segs = segments(line, dir);
    // count the body words (outside groups) to know the last ones
    let mut depth = 0i32;
    let mut body_words: Vec<usize> = Vec::new();
    for (k, s) in segs.iter().enumerate() {
        match s {
            Seg::Open => depth += 1,
            Seg::Close => depth -= 1,
            Seg::Word(_) | Seg::Name(_) if depth <= 0 => body_words.push(k),
            _ => {}
        }
    }
    let body_texts: Vec<&str> = body_words
        .iter()
        .map(|&k| match segs[k] {
            Seg::Word(w) | Seg::Name(w) => w,
            _ => "",
        })
        .collect();
    let mut out = String::with_capacity(line.len() + 8);
    let mut depth = 0i32;
    let mut body_index = 0usize;
    for s in &segs {
        match s {
            Seg::Space(x) => out.push_str(x),
            Seg::Open => {
                depth += 1;
                out.push('[');
            }
            Seg::Close => {
                depth -= 1;
                out.push(']');
            }
            Seg::Name(n) => {
                out.push_str(&name_form(n, dir));
                if depth <= 0 {
                    body_index += 1;
                }
            }
            Seg::Word(w) => {
                let in_group = depth > 0;
                let p = Place { kind, in_group, body_index, body_count: body_texts.len() };
                out.push_str(&word_form(w, p, &body_texts, dir));
                if !in_group {
                    body_index += 1;
                }
            }
        }
    }
    out
}

fn name_form(n: &str, dir: Dir) -> String {
    match dir {
        Dir::ToKeyboard => {
            let inner = n.strip_prefix('«').unwrap_or(n);
            let (inner, closed) = match inner.strip_suffix('»') {
                Some(x) => (x, true),
                None => (inner, false),
            };
            if inner.contains('"') {
                return n.to_string(); // cannot be written with straight quotes: kept as it is
            }
            format!("\"{inner}{}", if closed { "\"" } else { "" })
        }
        Dir::ToGlyph => {
            let inner = n.strip_prefix('"').unwrap_or(n);
            let (inner, closed) = match inner.strip_suffix('"') {
                Some(x) if n.len() > 1 => (x, true),
                _ => (inner, false),
            };
            format!("«{inner}{}", if closed { "»" } else { "" })
        }
    }
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '/' || GREEK.iter().any(|(g, _)| *g == c)
}

/// Is `w` a measure in keyboard form: `+h`, `-h`, `0h`, `+?`, with an optional `@…` and `<=…`?
fn is_kb_measure(w: &str) -> bool {
    let mut cs = w.chars();
    let Some(first) = cs.next() else { return false };
    if !matches!(first, '+' | '-' | '0') {
        return false;
    }
    let rest = &w[1..];
    if rest == "?" && first == '+' {
        return true;
    }
    let id_end = rest.find(|c: char| !is_ident_char(c) && c != '\'').unwrap_or(rest.len());
    if id_end == 0 {
        return false;
    }
    let tail = &rest[id_end..];
    tail.is_empty() || tail.starts_with('@') || tail.starts_with("<=")
}

/// The words that may follow a measure at the end of a line: a status, then a renvoi.
fn is_status(w: &str, dir: Dir) -> bool {
    match dir {
        Dir::ToKeyboard => matches!(w, "≡" | "≅" | "≈"),
        Dir::ToGlyph => matches!(w, "%id" | "%ho" | "%an"),
    }
}

fn is_reference(w: &str, dir: Dir) -> bool {
    match dir {
        Dir::ToKeyboard => w.starts_with("n°"),
        Dir::ToGlyph => w.len() > 2 && w.starts_with("no") && w[2..].starts_with(|c: char| c.is_ascii_digit()),
    }
}

/// Is the body word at `i` in the place of a measure: the last word, or followed only by a
/// status and/or a renvoi?
fn at_measure_place(i: usize, words: &[&str], dir: Dir) -> bool {
    if i == 0 || i >= words.len() {
        return false;
    }
    words[i + 1..].iter().all(|w| is_status(w, dir) || is_reference(w, dir))
}

fn word_form(w: &str, p: Place, body: &[&str], dir: Dir) -> String {
    match dir {
        Dir::ToKeyboard => word_to_keyboard(w, p, body),
        Dir::ToGlyph => word_to_glyph(w, p, body),
    }
}

fn word_to_keyboard(w: &str, p: Place, _body: &[&str]) -> String {
    if p.in_group {
        if let Some((_, plain)) = KEYWORDS.iter().find(|(acc, _)| *acc == w) {
            return plain.to_string();
        }
    } else if w == "après" {
        return "apres".into();
    }
    if p.kind == NodeKind::Vocabulary && w == "·" {
        return "|".into();
    }
    // the verdict words of a path, written by their codes (annexe B)
    if !p.in_group {
        let w2 = w
            .replace(":sûr(", ":sure(")
            .replace(":à-voir", ":to_see")
            .replace(":indisponible@", ":unreadable@");
        let w3 = if let Some(r) = w2.strip_prefix("sûr(") {
            format!("sure({r}")
        } else if let Some(r) = w2.strip_prefix("à-voir") {
            format!("to_see{r}")
        } else {
            w2.clone()
        };
        return glyph_chars_to_keyboard(&w3, p);
    }
    glyph_chars_to_keyboard(w, p)
}

fn glyph_chars_to_keyboard(w: &str, p: Place) -> String {
    let mut s = String::with_capacity(w.len() + 4);
    let mut rest = w;
    while let Some(c) = rest.chars().next() {
        s.push_str(&char_to_keyboard(c, rest, p));
        rest = &rest[c.len_utf8()..];
    }
    s
}

fn char_to_keyboard(c: char, rest: &str, _p: Place) -> String {
    if let Some((_, _, kb, _)) = SYMBOLS.iter().find(|(_, g, _, _)| g.starts_with(c) && rest.starts_with(*g)) {
        return kb.to_string();
    }
    if let Some((kb, _)) = SIGNS.iter().find(|(_, g)| g.starts_with(c)) {
        return kb.to_string();
    }
    if let Some((_, code)) = GREEK.iter().find(|(g, _)| *g == c) {
        return format!("'{code}");
    }
    match c {
        '✓' => "+".into(),
        '✗' => "-".into(),
        '∅' => "0".into(),
        '●' => "*".into(),
        '○' => "o".into(),
        '▫' => "_".into(),
        '·' => "|".into(),
        '×' => "x".into(),
        '↻' => "*".into(),
        '≡' => "%id".into(),
        '≅' => "%ho".into(),
        '≈' => "%an".into(),
        '°' if rest.starts_with('°') => "o".into(), // n° → no
        _ => c.to_string(),
    }
}

fn word_to_glyph(w: &str, p: Place, body: &[&str]) -> String {
    if p.in_group {
        if let Some((acc, _)) = KEYWORDS.iter().find(|(_, plain)| *plain == w) {
            return acc.to_string();
        }
        // ↻ is `*` at the keyboard: in a header, before a number (a contact `*n` is a gate's)
        if let Some(r) = w.strip_prefix('*').filter(|r| r.starts_with(|c: char| c.is_ascii_digit())) {
            return format!("↻{}", inner_to_glyph(r));
        }
    }
    if p.kind == NodeKind::Vocabulary && w == "|" {
        return "·".into();
    }
    let last = !p.in_group && p.body_index + 1 == p.body_count;
    if !p.in_group {
        if w == "apres" {
            return "après".into();
        }
        // a gate's contact, as its last word
        if p.kind == NodeKind::Gate && last {
            match w {
                "*n" => return "●n".into(),
                "*s" => return "●s".into(),
                "o" => return "○".into(),
                "_" => return "▫".into(),
                _ => {}
            }
        }
        // `+` alone is ✓ wherever it stands (C.7); `-` and `0` alone are a validation only as the
        // whole body
        if w == "+" {
            return "✓".into();
        }
        if p.body_count == 1 {
            match w {
                "-" => return "✗".into(),
                "0" => return "∅".into(),
                _ => {}
            }
        }
        // a renvoi, as the last word
        if last && is_reference(w, Dir::ToGlyph) {
            return format!("n°{}", &w[2..]);
        }
        // a status, at the end of the line (before a renvoi only)
        let status_place = body[p.body_index + 1..].iter().all(|x| is_reference(x, Dir::ToGlyph));
        if is_status(w, Dir::ToGlyph) && status_place {
            return match w {
                "%id" => "≡",
                "%ho" => "≅",
                _ => "≈",
            }
            .into();
        }
        // a measure, at its place
        if at_measure_place(p.body_index, body, Dir::ToGlyph) && is_kb_measure(w) {
            let mark = match w.as_bytes()[0] {
                b'+' => "✓",
                b'-' => "✗",
                _ => "∅",
            };
            return format!("{mark}{}", inner_to_glyph(&w[1..]));
        }
    }
    let mut s = inner_to_glyph(w);
    if !p.in_group {
        // the verdict words of a path
        s = s
            .replace(":sure(", ":sûr(")
            .replace(":to_see", ":à-voir")
            .replace(":unreadable@", ":indisponible@");
        if let Some(r) = s.strip_prefix("sure(") {
            s = format!("sûr({r}");
        } else if let Some(r) = s.strip_prefix("to_see") {
            s = format!("à-voir{r}");
        }
    }
    s
}

/// Inside a word: the keyboard symbols at the start of the word or after `|` (a fold `|⇆|=34`),
/// the keyboard signs, the Greek transcriptions, `×` between digits after `/si:`.
fn inner_to_glyph(w: &str) -> String {
    let mut s = String::with_capacity(w.len());
    let mut i = 0;
    let b = w.as_bytes();
    let mut word_start = true;
    while i < w.len() {
        let rest = &w[i..];
        if word_start || (i > 0 && b[i - 1] == b'|') {
            if let Some((_, g, kb, _)) = SYMBOLS.iter().find(|(_, _, kb, _)| rest.starts_with(*kb)) {
                s.push_str(g);
                i += kb.len();
                word_start = false;
                continue;
            }
        }
        if let Some((kb, g)) = SIGNS.iter().find(|(kb, _)| rest.starts_with(*kb)) {
            // `|>` closes a fold only after `<|`; `==`, `=~`, `~~` are statuses only as whole words
            let ok = match *kb {
                "|>" => s.contains('⟨'),
                "##" => i == 0,
                _ => true,
            };
            if ok {
                s.push_str(g);
                i += kb.len();
                word_start = false;
                continue;
            }
        }
        if b[i] == b'\'' && i + 3 <= w.len() {
            if let Some((g, _)) = GREEK.iter().find(|(_, code)| w[i + 1..].starts_with(*code)) {
                s.push(*g);
                i += 3;
                word_start = false;
                continue;
            }
        }
        if b[i] == b'x'
            && i > 0
            && b[i - 1].is_ascii_digit()
            && b.get(i + 1).is_some_and(u8::is_ascii_digit)
            && w[..i].contains("/si:")
        {
            s.push('×');
            i += 1;
            continue;
        }
        let c = rest.chars().next().expect("char boundary");
        s.push(c);
        i += c.len_utf8();
        word_start = false;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both(g: &str) {
        let k = to_keyboard(g);
        assert_eq!(to_glyph(&k), g, "keyboard: {k}");
    }

    #[test]
    fn lines_go_both_ways() {
        for g in [
            "[cœur] [cabinet c]\n          Ⓨa ⇆t1:3 Ⓣi ⊐s =2\n",
            "[trinity ⇢ cœur ≤50/10min] [cabinet c]   ? ⇆? Ⓣi\n",
            "[humain h → trinity]   ✓\n",
            "          Ⓨa ⇆t6:3 Ⓣi ✓h ≅ n°5a\n",
            "→2 ⇆ 7 ▫\n→8 ⇅ 2 ●n\n→1 ⇅ 2 ○\n",
            "          Ⓨa Ⓣi ▽m:sûr(1,3) ▽m4:à-voir(2,4)@refused_p/si:yes:9×1\n",
            "          Ⓣi ⇅θd≥120h@fee_rate ▽m\n",
            "          Ⓨh ⇆? Ⓣi ∅h≤5s\n",
            "[dépôt atelier ⇠ dépôt gabarit]\n",
            "[vocabulaire] Ⓨ robot · Ⓣ tâche\n",
            "¶t1 « Premier jet envoyé. »\n",
            "          Ⓣi ⊏p«activité»\n",
            "[mur → cœur ↻2s..12s]   Ⓨ? ⇆? Ⓣ?\n",
            "          |⇆|=34\n",
            "          developer ⟨d⟩\n",
            "[place onglet presence rangée 1 colonne 1]\n",
        ] {
            both(g);
        }
    }

    /// `[scellé …]` and `[rejoué …]` have a keyboard form like every accented word of a group (noted in
    /// passing: `relecture.rs` knew them, this list did not).
    #[test]
    fn the_sealed_and_replayed_groups_have_a_keyboard_form() {
        for g in ["[scellé 1000]   Ⓣi ✓h\n", "[rejoué k2-ed 812]   Ⓣi ✓h\n"] {
            let k = to_keyboard(g);
            assert!(k.is_ascii(), "keyboard form not plain: {k}");
            both(g);
        }
        assert_eq!(to_glyph("[scelle 1000]"), "[scellé 1000]");
        assert_eq!(to_glyph("[rejoue k]"), "[rejoué k]");
    }

    #[test]
    fn the_keyboard_form_has_no_glyph_sign() {
        let k = to_keyboard("[cœur] [cabinet c]\n          Ⓨa ⇆t1:3 Ⓣi ✓h n°8b\n→2 ⇆ 7 ▫\n");
        assert_eq!(k, "[coeur] [cabinet c]\n          (Y)a <>t1:3 (T)i +h no8b\n->2 <> 7 _\n");
    }
}
