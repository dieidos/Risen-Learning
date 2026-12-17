//! A small pattern matcher for the coverage table (`coverage.rs`), with no dependency.
//!
//! The lexer and the parser never use it: they stay hand-written, in one pass (SPEC, principle 6).
//! It exists only so that the 144 constructions of D.6 are found by the same patterns as the
//! independent tool of « Langage Dieidos » (`couverture.py`, `realiser.py`), and so compared one by
//! one. It reads the subset those patterns use: literals, `.`, `\s \S \d \D \w \b`, classes with
//! ranges and negation, groups `(…)` `(?:…)`, the negative look-ahead `(?!…)`, alternation, the
//! anchors `^` `$`, and the quantifiers `* + ? {n} {n,} {n,m}`, greedy, by backtracking.

#[derive(Debug, Clone)]
enum Item {
    Ch(char),
    Range(char, char),
    Space,
    NotSpace,
    Digit,
    NotDigit,
    Word,
}

#[derive(Debug, Clone)]
enum Node {
    Ch(char),
    Any,
    Class { neg: bool, items: Vec<Item> },
    Start,
    End,
    Boundary,
    Group(Vec<Vec<Node>>),
    NotAhead(Vec<Vec<Node>>),
    Repeat { node: Box<Node>, min: usize, max: usize },
}

/// A compiled pattern.
#[derive(Debug, Clone)]
pub struct Motif {
    alts: Vec<Vec<Node>>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Item {
    fn hit(&self, c: char) -> bool {
        match *self {
            Item::Ch(x) => c == x,
            Item::Range(a, b) => a <= c && c <= b,
            Item::Space => c.is_whitespace(),
            Item::NotSpace => !c.is_whitespace(),
            Item::Digit => c.is_ascii_digit(),
            Item::NotDigit => !c.is_ascii_digit(),
            Item::Word => is_word(c),
        }
    }
}

struct Parser<'a> {
    cs: &'a [char],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.cs.get(self.i).copied()
    }
    fn alts(&mut self) -> Result<Vec<Vec<Node>>, String> {
        let mut alts = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.i += 1;
            alts.push(self.seq()?);
        }
        Ok(alts)
    }
    fn seq(&mut self) -> Result<Vec<Node>, String> {
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            out.push(self.quant(atom)?);
        }
        Ok(out)
    }
    fn number(&mut self) -> Option<usize> {
        let s = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        self.cs[s..self.i].iter().collect::<String>().parse().ok()
    }
    fn quant(&mut self, atom: Node) -> Result<Node, String> {
        let (min, max) = match self.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                self.i += 1;
                let min = self.number().ok_or("{ without a number")?;
                let max = if self.peek() == Some(',') {
                    self.i += 1;
                    self.number().unwrap_or(usize::MAX)
                } else {
                    min
                };
                if self.peek() != Some('}') {
                    return Err("{ not closed".into());
                }
                (min, max)
            }
            _ => return Ok(atom),
        };
        self.i += 1;
        if matches!(atom, Node::Start | Node::End | Node::Boundary) {
            return Err("a quantifier on an anchor".into());
        }
        Ok(Node::Repeat { node: Box::new(atom), min, max })
    }
    fn escape(&mut self) -> Result<Item, String> {
        let c = self.peek().ok_or("a lone backslash")?;
        self.i += 1;
        Ok(match c {
            's' => Item::Space,
            'S' => Item::NotSpace,
            'd' => Item::Digit,
            'D' => Item::NotDigit,
            'w' => Item::Word,
            'u' => {
                let hex: String = self.cs.get(self.i..self.i + 4).ok_or("\\u too short")?.iter().collect();
                self.i += 4;
                Item::Ch(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).ok_or("a bad \\u")?)
            }
            other => Item::Ch(other),
        })
    }
    fn atom(&mut self) -> Result<Node, String> {
        let c = self.peek().ok_or("an atom expected")?;
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                let ahead = if self.cs.get(self.i) == Some(&'?') {
                    match self.cs.get(self.i + 1) {
                        Some(':') => {
                            self.i += 2;
                            false
                        }
                        Some('!') => {
                            self.i += 2;
                            true
                        }
                        _ => return Err("an unknown group".into()),
                    }
                } else {
                    false
                };
                let alts = self.alts()?;
                if self.peek() != Some(')') {
                    return Err("( not closed".into());
                }
                self.i += 1;
                if ahead {
                    Node::NotAhead(alts)
                } else {
                    Node::Group(alts)
                }
            }
            '[' => {
                let neg = self.peek() == Some('^');
                if neg {
                    self.i += 1;
                }
                let mut items = Vec::new();
                let mut first = true;
                loop {
                    let c = self.peek().ok_or("[ not closed")?;
                    if c == ']' && !first {
                        self.i += 1;
                        break;
                    }
                    first = false;
                    self.i += 1;
                    let item = if c == '\\' { self.escape()? } else { Item::Ch(c) };
                    if let Item::Ch(a) = item {
                        if self.peek() == Some('-') && self.cs.get(self.i + 1).is_some_and(|x| *x != ']') {
                            self.i += 1;
                            let b = self.peek().ok_or("a range not closed")?;
                            self.i += 1;
                            let b = if b == '\\' {
                                match self.escape()? {
                                    Item::Ch(b) => b,
                                    _ => return Err("a range to a class".into()),
                                }
                            } else {
                                b
                            };
                            items.push(Item::Range(a, b));
                            continue;
                        }
                    }
                    items.push(item);
                }
                Node::Class { neg, items }
            }
            '\\' => {
                if self.peek() == Some('b') {
                    self.i += 1;
                    Node::Boundary
                } else {
                    match self.escape()? {
                        Item::Ch(c) => Node::Ch(c),
                        item => Node::Class { neg: false, items: vec![item] },
                    }
                }
            }
            c => Node::Ch(c),
        })
    }
}

impl Motif {
    /// Compile a pattern; an unsupported construct is an error, never a silent miss.
    pub fn new(pattern: &str) -> Result<Motif, String> {
        let cs: Vec<char> = pattern.chars().collect();
        let mut p = Parser { cs: &cs, i: 0 };
        let alts = p.alts()?;
        if p.i != cs.len() {
            return Err(format!("unexpected `{}` at {}", cs[p.i], p.i));
        }
        Ok(Motif { alts })
    }

    /// Does the pattern match anywhere in `text` (Python's `re.search`)?
    pub fn search(&self, text: &str) -> bool {
        let cs: Vec<char> = text.chars().collect();
        (0..=cs.len()).any(|s| alts(&self.alts, &cs, s, &mut |_| true))
    }

    /// Does the pattern match at the start of `text` (Python's `re.match`)?
    pub fn at_start(&self, text: &str) -> bool {
        let cs: Vec<char> = text.chars().collect();
        alts(&self.alts, &cs, 0, &mut |_| true)
    }

    /// How many matches, left to right and without overlap (Python's `len(re.findall)`).
    pub fn count(&self, text: &str) -> usize {
        let cs: Vec<char> = text.chars().collect();
        let (mut n, mut s) = (0, 0);
        while s <= cs.len() {
            let mut end = None;
            if alts(&self.alts, &cs, s, &mut |e| {
                end = Some(e);
                true
            }) {
                n += 1;
                let e = end.unwrap_or(s);
                s = if e > s { e } else { s + 1 };
            } else {
                s += 1;
            }
        }
        n
    }
}

fn alts(alts_: &[Vec<Node>], cs: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    alts_.iter().any(|seq| run(seq, cs, i, k))
}

fn one(node: &Node, cs: &[char], i: usize) -> bool {
    let Some(&c) = cs.get(i) else { return false };
    match node {
        Node::Ch(x) => c == *x,
        Node::Any => c != '\n',
        Node::Class { neg, items } => items.iter().any(|it| it.hit(c)) != *neg,
        _ => false,
    }
}

fn run(seq: &[Node], cs: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    let Some((node, rest)) = seq.split_first() else { return k(i) };
    match node {
        Node::Ch(_) | Node::Any | Node::Class { .. } => one(node, cs, i) && run(rest, cs, i + 1, k),
        Node::Start => i == 0 && run(rest, cs, i, k),
        Node::End => i == cs.len() && run(rest, cs, i, k),
        Node::Boundary => {
            let before = i > 0 && is_word(cs[i - 1]);
            let after = i < cs.len() && is_word(cs[i]);
            before != after && run(rest, cs, i, k)
        }
        Node::Group(g) => alts(g, cs, i, &mut |j| run(rest, cs, j, k)),
        Node::NotAhead(g) => !alts(g, cs, i, &mut |_| true) && run(rest, cs, i, k),
        Node::Repeat { node, min, max } => repeat(node, *min, *max, rest, cs, i, 0, k),
    }
}

#[allow(clippy::too_many_arguments)]
fn repeat(node: &Node, min: usize, max: usize, rest: &[Node], cs: &[char], i: usize, done: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    // greedy: one more first, then the rest
    if done < max {
        let more = match node {
            Node::Group(g) => alts(g, cs, i, &mut |j| j > i && repeat(node, min, max, rest, cs, j, done + 1, k)),
            _ => one(node, cs, i) && repeat(node, min, max, rest, cs, i + 1, done + 1, k),
        };
        if more {
            return true;
        }
    }
    done >= min && run(rest, cs, i, k)
}

#[cfg(test)]
mod tests {
    use super::Motif;

    fn m(p: &str, t: &str) -> bool {
        Motif::new(p).unwrap().search(t)
    }

    #[test]
    fn the_subset() {
        assert!(m(r"Ⓨ\S*\s+⇆\S*\s+Ⓣ", "Ⓨa ⇆t1:3 Ⓣi"));
        assert!(!m(r"Ⓨ\S*\s+⇆\S*\s+Ⓣ", "Ⓨa Ⓣi"));
        assert!(m(r"(^|\s)\?(\s|$)|[ⓉⓎ⇆⊐▽]\?", "Ⓨa ⇆? Ⓣi"));
        assert!(m(r"(^|\s)!(?!«|refus:)[a-z]", " !blackboard.read"));
        assert!(!m(r"(^|\s)!(?!«|refus:)[a-z]", " !refus:POSTE"));
        assert!(m(r"^\[(mur|poche|table)\b", "[mur] [onglet x]"));
        assert!(!m(r"^\[(mur|poche|table)\b", "[murs]"));
        assert!(m(r"[a-zœ]:\d{2,5}", "[cœur:8080]"));
        assert!(!m(r"[a-zœ]:\d{2,5}", "[cœur:8]"));
        assert!(m(r"△[^\s«]*(?:«[^»]*»)?\s+Ⓨ", "△f«x y» Ⓨa"));
        assert!(m(r"\|[^|\s]+\|", "|⇆|=34"));
        assert!(m(r"sûr\(\d+,\d+\)", "▽m:sûr(1,3)"));
        assert!(m(r"●n$", "→1 ⇆ 2 ●n"));
        assert!(!m(r"●n$", "→1 ⇆ 2 ●n x"));
        assert!(m(r"^[a-z]+\s{2,}\S", "index   Ⓨa"));
        assert_eq!(Motif::new("Ⓣ").unwrap().count("Ⓣa Ⓣb ⇆ Ⓣc"), 3);
        assert!(Motif::new("(?<x>a)").is_err());
    }
}
