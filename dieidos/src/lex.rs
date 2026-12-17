//! The lexer of the lossless tree (SPEC-rust-interpreter § 5.1, lot 1).
//!
//! Written by hand, one pass, no regular expression, no backtracking: every byte of the input
//! lands in exactly one token, so concatenating the tokens gives back the text **to the byte**.
//! The signs are read from one trie that holds both forms (glyph and keyboard), built from the
//! single table of `syntax.rs` plus the arrows and measures of the Langage (annexe B), and the
//! longest match wins (C.7: `=>` before `=2`, `-/>` and `-]` before `-h`).
//!
//! The lexer does not judge. It cuts. Deciding what a word *means* (a date, a grandeur, a contact
//! `o`, a renvoi `no8b`, a keyboard `-h`) depends on its place in the line and belongs to the
//! parser and the analysis (lots 2 and 3). A keyboard form is only recognised at the start of a
//! word, since inside a word it is part of an identifier or a route.

use crate::syntax::{Kind, SYMBOLS};
use std::sync::OnceLock;

/// What a token is, as far as cutting goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// One or more spaces or tabs.
    Space,
    /// `\n` or `\r\n`.
    Newline,
    /// `[` opening a group of a header, a declaration or a seal.
    LBracket,
    /// `]`.
    RBracket,
    /// `«…»` (or `"…"` at the start of a word, the keyboard form): opaque, never read inside.
    Name,
    /// One of the eight symbols, in either form.
    Symbol(Kind),
    /// Any other sign of annexe B: an arrow, a measure, a contact, `¶`, `≤`, `·`…
    Sign(Sign),
    /// Anything else, up to the next space, bracket, name or glyph sign.
    Text,
}

/// The signs that are not one of the eight symbols. The glyph is the canonical name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    Call,       // →  ->
    Auth,       // ⇒  =>
    Forbidden,  // ↛  -/>
    Listen,     // ⇢  ~>
    Import,     // ⇠  <~
    Valid,      // ✓
    Refuse,     // ✗
    Cancel,     // ∅
    Le,         // ≤  <=
    Ge,         // ≥  >=
    Note,       // ¶  ##
    Dot,        // ·
    North,      // ●n (the ● alone; `n`/`s` follow as text)
    Equator,    // ○
    End,        // ▫
    Unavailable, // ⊘
    OpenFold,   // ⟨
    CloseFold,  // ⟩
    Period,     // ↻
}

/// `(pattern, kind, keyboard)`: a keyboard pattern only matches at the start of a word.
fn patterns() -> Vec<(&'static str, TokenKind, bool)> {
    let mut v: Vec<(&'static str, TokenKind, bool)> = Vec::new();
    for (k, g, kb, _) in SYMBOLS.iter() {
        v.push((g, TokenKind::Symbol(*k), false));
        v.push((kb, TokenKind::Symbol(*k), true));
    }
    use Sign::*;
    let glyphs: [(&str, Sign); 18] = [
        ("→", Call),
        ("⇒", Auth),
        ("↛", Forbidden),
        ("⇢", Listen),
        ("⇠", Import),
        ("✓", Valid),
        ("✗", Refuse),
        ("∅", Cancel),
        ("≤", Le),
        ("≥", Ge),
        ("¶", Note),
        ("·", Dot),
        ("●", North),
        ("○", Equator),
        ("▫", End),
        ("⊘", Unavailable),
        ("⟨", OpenFold),
        ("⟩", CloseFold),
    ];
    for (g, s) in glyphs {
        v.push((g, TokenKind::Sign(s), false));
    }
    v.push(("↻", TokenKind::Sign(Period), false));
    let keyboard: [(&str, Sign); 8] = [
        ("->", Call),
        ("=>", Auth),
        ("-/>", Forbidden),
        ("~>", Listen),
        ("<~", Import),
        ("<=", Le),
        (">=", Ge),
        ("##", Note),
    ];
    for (k, s) in keyboard {
        v.push((k, TokenKind::Sign(s), true));
    }
    v
}

/// A small trie over chars: children are kept in a short vector, searched linearly (a handful
/// per node), which is cheaper than a map for this alphabet.
struct Trie {
    nodes: Vec<TrieNode>,
    /// The first chars of the glyph patterns, sorted: they cut a run of text.
    glyph_starts: Vec<char>,
}

#[derive(Default)]
struct TrieNode {
    children: Vec<(char, usize)>,
    /// `(kind, keyboard)` when a pattern ends here.
    end: Option<(TokenKind, bool)>,
}

impl Trie {
    fn build() -> Trie {
        let mut t = Trie { nodes: vec![TrieNode::default()], glyph_starts: Vec::new() };
        for (p, kind, kb) in patterns() {
            if !kb {
                t.glyph_starts.extend(p.chars().next());
            }
            let mut at = 0;
            for c in p.chars() {
                at = match t.nodes[at].children.iter().find(|(x, _)| *x == c) {
                    Some(&(_, n)) => n,
                    None => {
                        t.nodes.push(TrieNode::default());
                        let n = t.nodes.len() - 1;
                        t.nodes[at].children.push((c, n));
                        n
                    }
                };
            }
            t.nodes[at].end = Some((kind, kb));
        }
        for n in &mut t.nodes {
            n.children.sort_unstable_by_key(|&(c, _)| c);
        }
        t.glyph_starts.sort_unstable();
        t.glyph_starts.dedup();
        t
    }

    /// The longest pattern at the start of `s`: `(byte length, kind)`. A keyboard pattern only
    /// counts when `word_start` holds.
    fn longest(&self, s: &str, word_start: bool) -> Option<(usize, TokenKind)> {
        let mut at = 0;
        let mut best = None;
        for (i, c) in s.char_indices() {
            let ch = &self.nodes[at].children;
            match ch.binary_search_by_key(&c, |&(x, _)| x) {
                Ok(k) => at = ch[k].1,
                Err(_) => break,
            }
            if let Some((kind, kb)) = self.nodes[at].end {
                if word_start || !kb {
                    best = Some((i + c.len_utf8(), kind));
                }
            }
        }
        best
    }

    /// Does a glyph (non-keyboard) pattern start with `c`? It cuts a run of text.
    fn starts_glyph(&self, c: char) -> bool {
        (c as u32) >= 0x80 && self.glyph_starts.binary_search(&c).is_ok()
    }
}

fn trie() -> &'static Trie {
    static T: OnceLock<Trie> = OnceLock::new();
    T.get_or_init(Trie::build)
}

/// A token: its kind, and the byte range it covers in the source. No copy of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: u32,
    pub len: u32,
}

impl Token {
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        &src[self.start as usize..(self.start + self.len) as usize]
    }
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Cut `src` into tokens. Total: every byte belongs to one token, in order; never panics.
pub fn lex(src: &str) -> Vec<Token> {
    let t = trie();
    let mut out: Vec<Token> = Vec::with_capacity(src.len() / 3 + 1);
    let b = src.as_bytes();
    let mut i = 0usize;
    // a word starts after a space, a newline or a bracket, or at the start of the text
    let mut word_start = true;
    let push = |out: &mut Vec<Token>, kind, start: usize, end: usize| {
        out.push(Token { kind, start: start as u32, len: (end - start) as u32 });
    };
    while i < src.len() {
        let rest = &src[i..];
        let c = rest.chars().next().expect("i is on a char boundary");
        // newlines
        if c == '\n' {
            push(&mut out, TokenKind::Newline, i, i + 1);
            i += 1;
            word_start = true;
            continue;
        }
        if c == '\r' && b.get(i + 1) == Some(&b'\n') {
            push(&mut out, TokenKind::Newline, i, i + 2);
            i += 2;
            word_start = true;
            continue;
        }
        // spaces
        if is_space(c) {
            let mut j = i;
            while j < src.len() && (b[j] == b' ' || b[j] == b'\t') {
                j += 1;
            }
            push(&mut out, TokenKind::Space, i, j);
            i = j;
            word_start = true;
            continue;
        }
        // names: «…» anywhere, "…" at the start of a word (the keyboard form)
        if c == '«' || (c == '"' && word_start) {
            let close = if c == '«' { '»' } else { '"' };
            let open = c.len_utf8();
            let body = &rest[open..];
            // a name never crosses a line
            let stop = body.find(['\n', '\r']).unwrap_or(body.len());
            let end = match body[..stop].find(close) {
                Some(k) => i + open + k + close.len_utf8(),
                None => i + open + stop, // unclosed: up to the end of the line; the parser says so
            };
            push(&mut out, TokenKind::Name, i, end);
            i = end;
            word_start = false;
            continue;
        }
        // signs and symbols, longest match first (`[-` before `[`)
        if let Some((n, kind)) = t.longest(rest, word_start) {
            push(&mut out, kind, i, i + n);
            i += n;
            word_start = false;
            continue;
        }
        if c == '[' {
            push(&mut out, TokenKind::LBracket, i, i + 1);
            i += 1;
            word_start = true;
            continue;
        }
        if c == ']' {
            push(&mut out, TokenKind::RBracket, i, i + 1);
            i += 1;
            word_start = false;
            continue;
        }
        // text: up to a space, a newline, a bracket, a name or the start of a glyph sign
        // ASCII bytes are tested as bytes; only a non-ASCII char is decoded (a glyph sign or `«`
        // can only be non-ASCII).
        let mut j = i + c.len_utf8();
        while j < src.len() {
            let x = b[j];
            if x < 0x80 {
                if matches!(x, b' ' | b'\t' | b'\n' | b'\r' | b'[' | b']') {
                    break;
                }
                j += 1;
            } else {
                let d = src[j..].chars().next().expect("j is on a char boundary");
                if d == '«' || t.starts_glyph(d) {
                    break;
                }
                j += d.len_utf8();
            }
        }
        push(&mut out, TokenKind::Text, i, j);
        i = j;
        word_start = false;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<(TokenKind, String)> {
        lex(s).iter().map(|t| (t.kind, t.text(s).to_string())).collect()
    }

    #[test]
    fn total_and_lossless() {
        for s in ["", "\n", "a", "  Ⓨa ⇆t1:3 Ⓣi\r\n", "[cœur] [cabinet c]\n", "«ouvert", "x]y[z", "é"] {
            let toks = lex(s);
            let back: String = toks.iter().map(|t| t.text(s)).collect();
            assert_eq!(back, s);
        }
    }

    #[test]
    fn longest_match_and_forms() {
        let k = kinds("=>x =2 -/> -] -h (Y)a <>t1");
        assert_eq!(k[0], (TokenKind::Sign(Sign::Auth), "=>".into()));
        assert_eq!(k[1], (TokenKind::Text, "x".into()));
        assert_eq!(k[3], (TokenKind::Text, "=2".into()));
        assert_eq!(k[5], (TokenKind::Sign(Sign::Forbidden), "-/>".into()));
        assert_eq!(k[7], (TokenKind::Symbol(Kind::Skill), "-]".into()));
        assert_eq!(k[9], (TokenKind::Text, "-h".into()));
        assert_eq!(k[11], (TokenKind::Symbol(Kind::Agent), "(Y)".into()));
        assert_eq!(k[14], (TokenKind::Symbol(Kind::Trace), "<>".into()));
    }

    #[test]
    fn glyph_cuts_text_keyboard_does_not() {
        let k = kinds("Ⓣi⇅θ a-]b");
        assert_eq!(k[0].0, TokenKind::Symbol(Kind::Idea));
        assert_eq!(k[1], (TokenKind::Text, "i".into()));
        assert_eq!(k[2].0, TokenKind::Symbol(Kind::Threshold));
        assert_eq!(k[5], (TokenKind::Text, "a-".into()));
        // `]` cuts text; `-]` in the middle of a word is not the Skill
        assert_eq!(k[6].0, TokenKind::RBracket);
    }

    #[test]
    fn perspective_keyboard_beats_bracket() {
        let k = kinds("(T)i [-p [cœur]");
        assert_eq!(k[3].0, TokenKind::Symbol(Kind::Perspective));
        assert_eq!(k[6].0, TokenKind::LBracket);
    }
}
