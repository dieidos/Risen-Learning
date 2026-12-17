//! **The keyboard form and the accents** — the word tables the compiler needs (`lower` gives a lexicon's
//! words back their accents).

// ─────────────────────────────── the keyboard form (annexe B), the canonical form ───────────────────────────────

const KEYBOARD_PAIRS: [(&str, &str); 38] = [
    ("⇉", "=>>"),
    ("⇒", "=>"),
    ("↛", "-/>"),
    ("⇢", "~>"),
    ("⇠", "<~"),
    ("→", "->"),
    ("Ⓨ", "(Y)"),
    ("Ⓣ", "(T)"),
    ("⇆", "<>"),
    ("⇅", "^v"),
    ("▽", "\\/"),
    ("△", "/\\"),
    ("⊐", "-]"),
    ("⊏", "[-"),
    ("●n", "*n"),
    ("●s", "*s"),
    ("○", "o"),
    ("▫", "_"),
    ("✓", "+"),
    ("✗", "-"),
    ("∅", "0"),
    ("n°", "no"),
    ("≤", "<="),
    ("≥", ">="),
    ("[à-blanc]", "[a-blanc]"),
    ("[supposé]", "[suppose]"),
    ("[retiré]", "[retire]"),
    ("sûr", "sure"),
    ("à-voir", "to_see"),
    ("indisponible@", "unreadable@"),
    ("α", "3"),
    ("θ", "'th"),
    ("φ", "'ph"),
    ("↻", "*"),
    ("≡", "%id"),
    ("≅", "%ho"),
    ("≈", "%an"),
    ("\u{0}", "\u{0}"),
];

const ACCENTED_WORDS: [(&str, &str); 22] = [
    ("cœur", "coeur"),
    ("chœur", "choeur"),
    ("téléphone", "telephone"),
    ("dépôt", "depot"),
    ("intérieur", "interieur"),
    ("équipe", "equipe"),
    ("à-blanc", "a-blanc"),
    ("supposé", "suppose"),
    ("retiré", "retire"),
    ("clé", "cle"),
    ("scellé", "scelle"),
    ("rejoué", "rejoue"),
    ("écrivain", "ecrivain"),
    ("rôle", "role"),
    ("privé", "prive"),
    ("état", "etat"),
    ("rangée", "rangee"),
    ("étoile", "etoile"),
    ("déroulé", "deroule"),
    ("sûr", "sure"),
    ("à-voir", "to_see"),
    ("\u{0}", "\u{0}"),
];

// The short name of the canonical line, kept for the callers that use it.
#[doc(hidden)]
pub use self::canonical_line as canon;

pub(crate) fn is_w(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The spans of `«\s*(.*?)\s*»|"(.*?)"`: (start, end, inner), in bytes.
pub(crate) fn quoted(s: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next().unwrap_or(' ');
        if c == '«' {
            if let Some(e) = rest[c.len_utf8()..].find('»').filter(|e| !rest[c.len_utf8()..c.len_utf8() + e].contains('\n')) {
                let inner = &rest[c.len_utf8()..c.len_utf8() + e];
                let end = i + c.len_utf8() + e + '»'.len_utf8();
                out.push((i, end, inner.trim_matches(|x: char| x.is_whitespace()).to_string()));
                i = end;
                continue;
            }
        } else if c == '"' {
            if let Some(e) = rest[1..].find('"').filter(|e| !rest[1..1 + e].contains('\n')) {
                let end = i + 1 + e + 1;
                out.push((i, end, rest[1..1 + e].to_string()));
                i = end;
                continue;
            }
        }
        i += c.len_utf8();
    }
    out
}

pub(crate) fn outside_quotes(s: &str, f: impl Fn(&str) -> String, keep: impl Fn(&str, &str) -> String) -> String {
    let mut out = String::new();
    let mut i = 0;
    for (a, b, inner) in quoted(s) {
        out.push_str(&f(&s[i..a]));
        out.push_str(&keep(&s[a..b], &inner));
        i = b;
    }
    out.push_str(&f(&s[i..]));
    out
}

/// One closed-list word replaced, outside a word (`(?<![\w\-])…(?![\w\-])`), longest first.
pub(crate) fn replace_words(s: &str, table: &[(&str, &str)], back: bool) -> String {
    let mut pairs: Vec<(&str, &str)> = table.iter().filter(|(a, _)| *a != "\u{0}").map(|&(a, b)| if back { (b, a) } else { (a, b) }).collect();
    pairs.sort_by_key(|(a, _)| std::cmp::Reverse(a.chars().count()));
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    'outer: while i < cs.len() {
        let before_ok = i == 0 || !(is_w(cs[i - 1]) || cs[i - 1] == '-');
        // An identifier glued to a glyph or its keyboard sign keeps its spelling.
        let identifier = i > 0 && "▽△ⓎⓉ⇅⇆⊐⊏".contains(cs[i - 1])
            || ["\\/", "/\\", "(Y)", "(T)", "^v", "<>", "-]", "[-"].iter()
                .any(|sign| i >= sign.len() && cs[i - sign.len()..i].iter().copied().eq(sign.chars()));
        if before_ok && !identifier {
            for (a, b) in &pairs {
                let ac: Vec<char> = a.chars().collect();
                if cs[i..].starts_with(&ac) {
                    let j = i + ac.len();
                    let after_ok = j == cs.len() || !(is_w(cs[j]) || cs[j] == '-');
                    if after_ok {
                        out.push_str(b);
                        i = j;
                        continue 'outer;
                    }
                }
            }
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}

pub(crate) fn strip_accents(s: &str) -> String {
    if s.trim_start().starts_with("##") || s.trim_start().starts_with('¶') {
        return s.to_string();
    }
    outside_quotes(s, |x| replace_words(x, &ACCENTED_WORDS, false), |raw, _| raw.to_string())
}

/// The readback gives back the accented form, by the same list (outside free text).
pub fn restore_accents(s: &str) -> String {
    if s.trim_start().starts_with("##") || s.trim_start().starts_with('¶') {
        return s.to_string();
    }
    outside_quotes(s, |x| replace_words(x, &ACCENTED_WORDS, true), |raw, _| raw.to_string())
}

/// Glyphs → keyboard, word for word; the text between «…» passes as is (in "…").
pub fn keyboard_words(s: &str) -> String {
    let conv = |seg: &str| {
        let mut x = seg.to_string();
        for (a, b) in KEYBOARD_PAIRS.iter().filter(|(a, _)| *a != "\u{0}") {
            x = x.replace(a, b);
        }
        x
    };
    let mut r = outside_quotes(s, conv, |_, inner| format!("\"{}\"", inner.split_whitespace().collect::<Vec<_>>().join(" ")));
    // (\d)×(\d) → \1x\2
    let cs: Vec<char> = r.chars().collect();
    if cs.contains(&'×') {
        let mut o = String::new();
        let mut k = 0;
        while k < cs.len() {
            if cs[k] == '×' && k > 0 && cs[k - 1].is_ascii_digit() && cs.get(k + 1).is_some_and(|c| c.is_ascii_digit()) {
                o.push('x');
            } else {
                o.push(cs[k]);
            }
            k += 1;
        }
        r = o;
    }
    let notes = r.trim_start().starts_with("##") || r.trim_start().starts_with('¶');
    if !notes {
        r = strip_accents(&r);
    }
    if let Some(x) = r.strip_prefix('¶') {
        r = format!("##{x}");
    }
    r
}

/// One space between words; the indent counts (« ␣ » ahead); the keyboard form.
pub fn canonical_line(s: &str) -> String {
    let s = s.replace(['\u{a0}', '\u{2009}', '\u{202f}'], " ");
    let ret = s.starts_with([' ', '\t', '␣']);
    let k = keyboard_words(s.trim_start_matches([' ', '\t', '␣']));
    let k = k.split_whitespace().collect::<Vec<_>>().join(" ");
    if ret {
        format!("␣{k}")
    } else {
        k
    }
}
