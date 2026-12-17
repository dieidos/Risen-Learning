//! The lossless concrete syntax tree (SPEC-rust-interpreter § 5.1, lot 1).
//!
//! Every byte of a `.aimer` text lands in one token, and every token in one node:
//! `Cst::text()` gives the input back **to the byte**, whatever the input, canonical or not,
//! glyph or keyboard or mixed, well-formed or not. That is the first of the two round trips
//! (text ↔ tree); the second (canonical line ↔ drawing) is the rendering's (lot 5).
//!
//! The tree is an arena: nodes and tokens live in two vectors and refer to each other by index
//! (no pointer, no `unsafe`). The parser drives a builder with `start(kind)`, `token` and
//! `finish` — the shape of rust-analyzer's and Eldiro's event parsers, written by hand — and each
//! node's children land contiguously in one flat vector.
//!
//! **What lot 1 decides, and what it leaves.** Lot 1 cuts the file into its structure — the
//! cartouche, the blocks and the blank lines that close them (C.1), the lines and their kind, the
//! groups `[…]` of a header, the words — and never stops: a line it cannot place becomes an
//! `Error` node with a diagnostic, and the rest is read. It does not judge the words: whether a
//! form is [Decided] or [Proposed], and which named refusal it earns, is the analysis (lots 2–3).

use crate::lex::{lex, Sign, Token, TokenKind};
use crate::syntax::Kind;

/// The kinds of node of lot 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// The whole file.
    File,
    /// `[cartouche]` and its lines, up to the blank line (C.1, 2.6.d).
    Cartouche,
    /// One line of the cartouche (a key, a continuation, a marker), copied to the byte.
    CartoucheLine,
    /// One or more blank lines (only spaces): they close a block.
    Blank,
    /// The lines a blank line separates.
    Block,
    /// `[vocabulaire] Ⓨ robot · Ⓣ tâche` (2.6.a).
    Vocabulary,
    /// A line that opens with a header, a group or a declaration: `[…] […] body?`.
    HeaderLine,
    /// A line in retreat: it inherits the header above, in its block.
    BodyLine,
    /// `¶ « … »` or `¶id « … »` (`##` at the keyboard).
    Note,
    /// `→2 ⇆ 7 ▫` (`->` at the keyboard).
    Gate,
    /// A word in column 1, then a retreat, then a body: a voice or a finger ([Proposed], C.5).
    VoiceLine,
    /// One `[ … ]` group of a header line.
    Group,
    /// A word: a run of tokens without space.
    Word,
    /// What the parser could not place; the rest is read on.
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Child {
    Node(u32),
    Token(u32),
}

/// A node: its kind, and its children as a range of the tree's flat `children` vector
/// (one allocation for the whole tree, none per node).
#[derive(Debug, Clone, Copy)]
pub struct Node {
    pub kind: NodeKind,
    first: u32,
    len: u32,
}

/// A diagnostic of the lossless reading. Lines and columns are 1-based, columns in chars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub code: &'static str,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// Bounds against abuse: beyond them a line is still kept, to the byte,
/// but refused by its name.
pub const MAX_LINE_BYTES: usize = 64 * 1024;
pub const MAX_WORDS_PER_LINE: usize = 4096;

/// The tree. It owns its source; tokens and nodes refer to it by ranges and indices.
#[derive(Debug, Clone)]
pub struct Cst {
    pub src: String,
    pub tokens: Vec<Token>,
    pub nodes: Vec<Node>,
    children: Vec<Child>,
    pub root: u32,
    pub diags: Vec<Diag>,
}

impl Cst {
    /// The text back, from the tokens in tree order: equal to the source, to the byte.
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(self.src.len());
        self.write_node(self.root, &mut out);
        out
    }

    /// The children of a node, in order.
    pub fn children(&self, n: u32) -> &[Child] {
        let node = &self.nodes[n as usize];
        &self.children[node.first as usize..(node.first + node.len) as usize]
    }

    fn write_node(&self, n: u32, out: &mut String) {
        for c in self.children(n) {
            match *c {
                Child::Node(m) => self.write_node(m, out),
                Child::Token(t) => out.push_str(self.tokens[t as usize].text(&self.src)),
            }
        }
    }

    /// The text a node covers.
    pub fn node_text(&self, n: u32) -> String {
        let mut out = String::new();
        self.write_node(n, &mut out);
        out
    }

    pub fn node(&self, n: u32) -> &Node {
        &self.nodes[n as usize]
    }

    /// The direct children of a node that are nodes.
    pub fn child_nodes(&self, n: u32) -> impl Iterator<Item = u32> + '_ {
        self.children(n).iter().filter_map(|c| match c {
            Child::Node(m) => Some(*m),
            Child::Token(_) => None,
        })
    }

    /// Every node of a kind, in document order.
    pub fn nodes_of(&self, kind: NodeKind) -> Vec<u32> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(n) = stack.pop() {
            if self.nodes[n as usize].kind == kind {
                out.push(n);
            }
            for c in self.children(n).iter().rev() {
                if let Child::Node(m) = c {
                    stack.push(*m);
                }
            }
        }
        out
    }

    /// The kind of every line of the file, in order (a blank run counts one entry per line).
    pub fn line_kinds(&self) -> Vec<NodeKind> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n as usize];
            match node.kind {
                NodeKind::File | NodeKind::Block | NodeKind::Cartouche => {
                    for c in self.children(n).iter().rev() {
                        if let Child::Node(m) = c {
                            stack.push(*m);
                        }
                    }
                }
                NodeKind::Blank => {
                    let is_nl = |c: &Child| matches!(c, Child::Token(t) if self.tokens[*t as usize].kind == TokenKind::Newline);
                    let ch = self.children(n);
                    // one line per newline, plus a last line left without its newline
                    let lines = ch.iter().filter(|c| is_nl(c)).count() + usize::from(ch.last().is_some_and(|c| !is_nl(c)));
                    out.extend(std::iter::repeat_n(NodeKind::Blank, lines));
                }
                k => out.push(k),
            }
        }
        out
    }
}

/// The tree builder: `start(kind)`, `token`, `finish`, in document order. A node's children are
/// gathered on a working stack and moved, at `finish`, into the flat `children` vector, so every
/// node's children are contiguous there. No event list, no allocation per node.
struct Builder {
    nodes: Vec<Node>,
    children: Vec<Child>,
    working: Vec<Child>,
    open: Vec<(u32, usize)>,
    root: u32,
}

impl Builder {
    fn new(tokens: usize) -> Builder {
        Builder {
            nodes: Vec::with_capacity(tokens / 2 + 1),
            children: Vec::with_capacity(tokens + tokens / 2 + 1),
            working: Vec::with_capacity(256),
            open: Vec::with_capacity(16),
            root: 0,
        }
    }
    fn start(&mut self, k: NodeKind) {
        self.nodes.push(Node { kind: k, first: 0, len: 0 });
        let id = (self.nodes.len() - 1) as u32;
        self.open.push((id, self.working.len()));
    }
    fn token(&mut self, t: usize) {
        self.working.push(Child::Token(t as u32));
    }
    fn finish(&mut self) {
        let (id, from) = self.open.pop().expect("finish matches a start");
        let first = self.children.len() as u32;
        self.children.extend(self.working.drain(from..));
        let node = &mut self.nodes[id as usize];
        node.first = first;
        node.len = self.children.len() as u32 - first;
        if self.open.is_empty() {
            self.root = id;
        } else {
            self.working.push(Child::Node(id));
        }
    }
}

/// One physical line: its tokens `[from, to)` without the newline, and the newline token if any.
struct Line {
    from: usize,
    to: usize,
    newline: Option<usize>,
    number: usize,
}

fn split_lines(tokens: &[Token]) -> Vec<Line> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut number = 1;
    for (i, t) in tokens.iter().enumerate() {
        if t.kind == TokenKind::Newline {
            out.push(Line { from, to: i, newline: Some(i), number });
            from = i + 1;
            number += 1;
        }
    }
    if from < tokens.len() {
        out.push(Line { from, to: tokens.len(), newline: None, number });
    }
    out
}

/// Parse a `.aimer` text into its lossless tree. Never fails, never panics.
pub fn parse_cst(src: &str) -> Cst {
    let tokens = lex(src);
    let lines = split_lines(&tokens);
    let mut p = Parser { src, tokens: &tokens, b: Builder::new(tokens.len()), diags: Vec::new() };
    p.file(&lines);
    let Parser { b, diags, .. } = p;
    Cst { src: src.to_string(), tokens, nodes: b.nodes, children: b.children, root: b.root, diags }
}

struct Parser<'a> {
    src: &'a str,
    tokens: &'a [Token],
    b: Builder,
    diags: Vec<Diag>,
}

impl<'a> Parser<'a> {
    fn text(&self, t: usize) -> &'a str {
        self.tokens[t].text(self.src)
    }
    fn kind(&self, t: usize) -> TokenKind {
        self.tokens[t].kind
    }
    fn is_blank(&self, l: &Line) -> bool {
        (l.from..l.to).all(|t| self.kind(t) == TokenKind::Space)
    }
    fn line_text(&self, l: &Line) -> &'a str {
        if l.from == l.to {
            return "";
        }
        let s = self.tokens[l.from].start as usize;
        let e = (self.tokens[l.to - 1].start + self.tokens[l.to - 1].len) as usize;
        &self.src[s..e]
    }
    fn column(&self, l: &Line, t: usize) -> usize {
        let s = self.tokens[l.from].start as usize;
        self.src[s..self.tokens[t].start as usize].chars().count() + 1
    }
    fn diag(&mut self, code: &'static str, l: &Line, t: usize, m: impl Into<String>) {
        let column = if t < l.to { self.column(l, t) } else { 1 };
        self.diags.push(Diag { code, line: l.number, column, message: m.into() });
    }
    fn tokens_of(&mut self, from: usize, to: usize) {
        for t in from..to {
            self.b.token(t);
        }
    }
    fn newline(&mut self, l: &Line) {
        if let Some(n) = l.newline {
            self.b.token(n);
        }
    }

    fn file(&mut self, lines: &[Line]) {
        self.b.start(NodeKind::File);
        let mut i = 0;
        // the cartouche: `[cartouche]`, then its lines up to the first blank line (C.1)
        if let Some(first) = lines.first() {
            if self.line_text(first) == "[cartouche]" {
                self.b.start(NodeKind::Cartouche);
                while i < lines.len() && !(i > 0 && self.is_blank(&lines[i])) {
                    self.b.start(NodeKind::CartoucheLine);
                    self.tokens_of(lines[i].from, lines[i].to);
                    self.newline(&lines[i]);
                    self.b.finish();
                    i += 1;
                }
                self.b.finish();
            }
        }
        let mut in_block = false;
        while i < lines.len() {
            if self.is_blank(&lines[i]) {
                if in_block {
                    self.b.finish();
                    in_block = false;
                }
                self.b.start(NodeKind::Blank);
                while i < lines.len() && self.is_blank(&lines[i]) {
                    self.tokens_of(lines[i].from, lines[i].to);
                    self.newline(&lines[i]);
                    i += 1;
                }
                self.b.finish();
                continue;
            }
            if !in_block {
                self.b.start(NodeKind::Block);
                in_block = true;
            }
            self.line(&lines[i]);
            i += 1;
        }
        if in_block {
            self.b.finish();
        }
        self.b.finish();
    }

    fn line(&mut self, l: &Line) {
        let bytes = self.line_text(l).len();
        let first = l.from;
        let k0 = self.kind(first);
        let kind = match k0 {
            TokenKind::LBracket => {
                if self.line_text(l).starts_with("[vocabulaire]") {
                    NodeKind::Vocabulary
                } else {
                    NodeKind::HeaderLine
                }
            }
            TokenKind::Space => NodeKind::BodyLine,
            TokenKind::Sign(Sign::Note) => NodeKind::Note,
            TokenKind::Sign(Sign::Call)
                if first + 1 < l.to
                    && self.kind(first + 1) == TokenKind::Text
                    && self.text(first + 1).starts_with(|c: char| c.is_ascii_digit()) =>
            {
                NodeKind::Gate
            }
            TokenKind::Text if first + 1 < l.to && self.kind(first + 1) == TokenKind::Space && first + 2 < l.to => {
                NodeKind::VoiceLine
            }
            _ => NodeKind::Error,
        };
        if kind == NodeKind::Error {
            self.diag("LINE_REFUSED", l, first, "a line opens with a header, a retreat, `¶`, a gate or a voice");
        }
        if bytes > MAX_LINE_BYTES {
            self.diag("LINE_REFUSED", l, first, format!("a line holds at most {MAX_LINE_BYTES} bytes"));
        }
        self.b.start(kind);
        match kind {
            NodeKind::HeaderLine => self.header_line(l),
            _ => self.words(l, l.from, l.to),
        }
        self.newline(l);
        self.b.finish();
    }

    /// `[…] […] … body`: the groups, then the words of the body.
    fn header_line(&mut self, l: &Line) {
        let mut t = l.from;
        loop {
            // spaces between groups
            while t < l.to && self.kind(t) == TokenKind::Space {
                self.b.token(t);
                t += 1;
            }
            if t < l.to && self.kind(t) == TokenKind::LBracket {
                t = self.group(l, t);
            } else {
                break;
            }
        }
        self.words(l, t, l.to);
    }

    /// One `[ … ]` group: up to its `]`, names and nested text kept as they are.
    fn group(&mut self, l: &Line, open: usize) -> usize {
        self.b.start(NodeKind::Group);
        self.b.token(open);
        let mut t = open + 1;
        let mut depth = 1usize;
        while t < l.to {
            match self.kind(t) {
                TokenKind::LBracket => depth += 1,
                TokenKind::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        self.b.token(t);
                        self.b.finish();
                        return t + 1;
                    }
                }
                _ => {}
            }
            self.b.token(t);
            t += 1;
        }
        self.diag("LINE_REFUSED", l, open, "an unclosed header");
        self.b.finish();
        t
    }

    /// Words separated by spaces; each word is a node.
    fn words(&mut self, l: &Line, from: usize, to: usize) {
        let mut t = from;
        let mut n = 0usize;
        while t < to {
            if self.kind(t) == TokenKind::Space {
                self.b.token(t);
                t += 1;
                continue;
            }
            self.b.start(NodeKind::Word);
            while t < to && self.kind(t) != TokenKind::Space {
                if self.kind(t) == TokenKind::Name {
                    let s = self.text(t);
                    let closed = (s.starts_with('«') && s.ends_with('»') && s.chars().count() > 1)
                        || (s.starts_with('"') && s.len() > 1 && s.ends_with('"'));
                    if !closed {
                        self.diag("NAME_INVALID", l, t, "an unclosed name");
                    }
                }
                self.b.token(t);
                t += 1;
            }
            self.b.finish();
            n += 1;
        }
        if n > MAX_WORDS_PER_LINE {
            self.diag("LINE_REFUSED", l, from, format!("a line holds at most {MAX_WORDS_PER_LINE} words"));
        }
    }
}

/// Whether a token is one of the eight symbols (a helper for the views of lot 2).
pub fn symbol_of(kind: TokenKind) -> Option<Kind> {
    match kind {
        TokenKind::Symbol(k) => Some(k),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_on_odd_inputs() {
        for s in [
            "",
            "\n\n",
            "x",
            "[cartouche]\nTitre .......... A\n\n[cœur] [cabinet c]\n          Ⓨa ⇆t1:3 Ⓣi\n",
            "[unclosed\n  «name\n¶t1 « x »\r\n->2 <> 7 _\n",
            "   \n\t\n[cœur]",
        ] {
            let c = parse_cst(s);
            assert_eq!(c.text(), s, "{s:?}");
        }
    }

    #[test]
    fn structure() {
        let s = "[cartouche]\nTitre .......... A\nPerdu .......... rien\n\n[vocabulaire] Ⓨ robot\n\n[cœur] [cabinet c]\n          Ⓨa ⇆t1:3 Ⓣi\n¶t1 « x »\n→2 ⇆ 7 ▫\n\n[a] b\n";
        let c = parse_cst(s);
        use NodeKind::*;
        assert_eq!(
            c.line_kinds(),
            vec![CartoucheLine, CartoucheLine, CartoucheLine, Blank, Vocabulary, Blank, HeaderLine, BodyLine, Note, Gate, Blank, HeaderLine]
        );
        assert_eq!(c.nodes_of(Block).len(), 3);
        assert!(c.diags.is_empty(), "{:?}", c.diags);
        assert_eq!(c.nodes_of(Group).len(), 3);
    }

    #[test]
    fn errors_do_not_stop_the_reading() {
        let s = "oops\n[cœur]\n  «open\n";
        let c = parse_cst(s);
        assert_eq!(c.text(), s);
        let codes: Vec<_> = c.diags.iter().map(|d| (d.code, d.line)).collect();
        assert_eq!(codes, vec![("LINE_REFUSED", 1), ("NAME_INVALID", 3)]);
    }
}
