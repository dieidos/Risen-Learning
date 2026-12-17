//! Lowering the tree to the semantic model `Block` (SPEC-rust-interpreter lot 2, then lot 3:
//! « `Block` pour les 144 »).
//!
//! The structure comes from the lossless tree and its views: the cartouche, the blocks a blank
//! line closes (C.1), the lines and their kind, the header a retreated line inherits **within
//! its block**, the groups of a header by their opening word (C.2). The words of a speaker group,
//! the places, the seal and a body are still read by the existing word reader (`parse::header`,
//! `parse::body`, reused, not rewritten); the meaning of the rest moves onto the views step by
//! step.
//!
//! **One judge** (lot 3): the analysis ([`crate::analyse::check_text`], in parity with the
//! oracle of « Langage Dieidos ») decides what is refused, and the lowering refuses what it
//! refuses, by the same code at the same line. The lowering then only *reads*: it no longer
//! judges the call matrix, the pairs or the fields a second time (that is `dd.parse`'s, the old
//! path, until it is retired).
//!
//! What `Block` carries since, step 1a: the lines of groups alone ([`Item::Decl`]: the
//! declarations, the drawing's layer, the groups of bodies), the header's other groups
//! ([`Header::groups`]), the group of bodies a line stands in ([`Header::within`]), the visible
//! name of a staff ([`Header::labels`]), the speakers the analysis knows (the readers, the hosts,
//! `claude`, `trinity/public`, the chorus). What it does not carry yet is refused by name,
//! `LINE_REFUSED`, with a message that says so — never read as something else.

use crate::ast::{group_class, GroupClass};
use crate::cst::{parse_cst, NodeKind};
use crate::parse::{body, header, ident, strip_any, vocabulary, Cursor};
use crate::rules::Refused;
use crate::syntax::*;
use std::collections::BTreeMap;

/// Read the leading groups at the boundaries already found by the lossless parser.
fn split_groups<'a>(cst: &crate::cst::Cst, line: crate::ast::LineView<'a>) -> (Vec<&'a str>, &'a str) {
    let mut rest = line.text;
    let mut groups = Vec::new();
    for node in cst.child_nodes(line.node).filter(|&node| cst.node(node).kind == NodeKind::Group) {
        let size = cst.node_text(node).len();
        let (group, tail) = rest.trim_start().split_at(size);
        groups.push(&group[1..group.len() - 1]);
        rest = tail;
    }
    (groups, rest)
}

/// A speaker group's visible names (`mur«le Mur»«un miroir»`, 4.2.i), taken off its first word.
fn labels_of(g: &str) -> (String, Vec<String>) {
    let first_end = g.find(' ').unwrap_or(g.len());
    let (first, tail) = g.split_at(first_end);
    let Some(open) = first.find(['«', '"']) else { return (g.to_string(), Vec::new()) };
    // the names may hold spaces: read them on the whole group
    let mut labels = Vec::new();
    let mut rest = &g[open..];
    while let Some(c) = rest.chars().next().filter(|c| *c == '«' || *c == '"') {
        let close = if c == '«' { '»' } else { '"' };
        let inner = &rest[c.len_utf8()..];
        let Some(j) = inner.find(close) else { break };
        labels.push(inner[..j].to_string());
        rest = &inner[j + close.len_utf8()..];
    }
    let _ = tail;
    (format!("{}{}", &g[..open], rest), labels)
}

/// Lines → `Block`, through the lossless tree. Same contract as [`crate::parse`], with one judge:
/// the analysis.
pub fn parse_block(text: &str) -> Result<Block, Refused> {
    judged(text, false)
}

/// **The guardian's reading** of its own journal (C.2 n° 7: `[scellé]` is set by the guardian alone): the same judge,
/// but the guardian's seals are not an author's — `SEAL_BY_AUTHOR` does not refuse them. An author's text goes through
/// [`parse_block`], where it does. (A reading of the compiler's, to confirm with « Langage Dieidos ».)
pub fn parse_journal(text: &str) -> Result<Block, Refused> {
    judged(&crate::form::to_glyph(&crate::accents::restore_accents(text)), true)
}

fn judged(text: &str, guardian: bool) -> Result<Block, Refused> {
    let cst = parse_cst(text);
    if let Some(d) = cst.diags.first() {
        return Err(Refused::new(d.code, d.line, d.column, d.message.clone()));
    }
    // the judge: the first line the analysis refuses, by its first code
    // the judge: the analysis, in the guardian's reading when the reader chose it (v24, `--gardien`)
    let verdicts = if guardian { crate::analyse::check_text_guardian(text) } else { crate::analyse::check_text(text) };
    if let Some(v) = verdicts.into_iter().find(|v| v.level == 'R') {
        return Err(Refused::new(v.codes.first().copied().unwrap_or("LINE_REFUSED"), v.line, 1, format!("refused by the analysis ({})", v.codes.join(", "))));
    }
    lower(text)
}

/// The lowering alone, without the judge: what `Block` reads of a text (the measure of the gap,
/// `examples/gap.rs`, removes the lines it cannot read and must not judge the rest again).
pub fn lower(text: &str) -> Result<Block, Refused> {
    let cst = parse_cst(text);
    if let Some(d) = cst.diags.first() {
        return Err(Refused::new(d.code, d.line, d.column, d.message.clone()));
    }
    let mut block = Block::default();
    let mut names: BTreeMap<(Kind, String), String> = BTreeMap::new();
    let mut current: Option<Header> = None;
    let mut within: Option<Decl> = None;
    let mut lone: Option<usize> = None;
    for l in cst.lines() {
        let n = l.number;
        match l.kind {
            NodeKind::CartoucheLine => {
                // the cartouche, to the byte, once (2.6.d)
                if !block.items.iter().any(|i| matches!(i, Item::Cartouche(_))) {
                    if let Some(c) = cartouche_block(text) {
                        block.items.push(Item::Cartouche(c.to_string()));
                    }
                }
                continue;
            }
            NodeKind::Blank => {
                // a blank line closes the block: its header and its group no longer run (C.1)
                current = None;
                within = None;
                lone = None;
                if !block.items.is_empty() && !matches!(block.items.last(), Some(Item::Break) | Some(Item::Cartouche(_))) {
                    block.items.push(Item::Break);
                }
                continue;
            }
            NodeKind::Vocabulary => {
                block.items.push(vocabulary(&l.text["[vocabulaire]".len()..], n)?);
                continue;
            }
            NodeKind::Note => {
                let rest = strip_any(l.text, &["¶", "##"]).unwrap_or(l.text);
                let id_end = rest.char_indices().find(|(_, c)| c.is_whitespace()).map_or(rest.len(), |(j, _)| j);
                // `¶ «…»`: a note that annotates the line above, without an identifier (4.1.e)
                let id = if id_end == 0 { String::new() } else { ident(&rest[..id_end], n, 2)? };
                let text = rest[id_end..].trim_start().to_string();
                block.items.push(Item::Facing { id, text });
                continue;
            }
            NodeKind::Gate => {
                block.items.push(Item::Gate(gate(l.text, n)?));
                continue;
            }
            NodeKind::Error => return Err(Refused::new("LINE_REFUSED", n, 1, "a line outside the grammar")),
            _ => {}
        }
        let body_text: &str;
        let mut voice: Option<String> = None;
        if l.kind == NodeKind::VoiceLine {
            // `u         Ⓨu ⇆? Ⓣm1`: the voice, then the body, under the header above (4.2.j)
            let end = l.text.find(' ').unwrap_or(l.text.len());
            voice = Some(ident(&l.text[..end], n, 1)?);
            body_text = l.text[end..].trim_start();
        } else if l.kind == NodeKind::HeaderLine {
            let (groups, rest) = split_groups(&cst, l);
            // a speaker, or the voice of a machine (`trinity.manager`, 4.2.j)
            let speaks = groups.first().is_some_and(|g| {
                let head = labels_of(g).0;
                let base = head.split([' ', '.', '/']).next().unwrap_or("").to_string();
                // `[local]` is the speaker of what is only drawn (2.6.c), though C.2 lists it as a declaration
                base == "local" || base == "?" || group_class(&head) == GroupClass::Speaker || group_class(&base) == GroupClass::Speaker
            });
            if !speaks {
                // a line of groups alone: declarations, the drawing's layer, a group of bodies (C.2)
                if !rest.trim().is_empty() {
                    return Err(Refused::new("LINE_REFUSED", n, 1, "a body after a declaration: not modelled by `Block` yet"));
                }
                let ds: Vec<Decl> = groups.iter().map(|g| Decl::of(&glyph(g))).collect();
                if let [d] = ds.as_slice() {
                    if d.is_body_group() {
                        within = Some(d.clone());
                    }
                }
                block.items.push(Item::Decl(ds));
                current = None;
                lone = None;
                continue;
            }
            // the speaker group (its visible names apart), the places and the seal go to the
            // word reader; the header's other groups are kept as written
            let (first, labels) = labels_of(groups[0]);
            let mut read = format!("[{first}]");
            let mut extra = Vec::new();
            let mut place_labels = Vec::new();
            let mut bare_places = Vec::new();
            for g in &groups[1..] {
                match group_class(g) {
                    // `[dossier]`, `[cabinet ?]`: a place without its identifier (any, or asked)
                    GroupClass::Place if !g.contains(' ') || g.ends_with(" ?") => bare_places.push((*g).to_string()),
                    GroupClass::Place | GroupClass::Seal => {
                        // a place's visible names go apart (4.2.i)
                        let (kw, rest) = g.split_once(' ').unwrap_or((g, ""));
                        let (id, labels) = labels_of(rest);
                        if !labels.is_empty() {
                            place_labels.push((id.clone(), labels));
                        }
                        read.push_str(&format!(" [{kw} {id}]"));
                    }
                    _ => extra.push(Decl::of(&glyph(g))),
                }
            }
            let (mut h, _) = match header(&read, n) {
                Ok(x) => x,
                // what the old word reader does not read of a speaker group (⇒, ↛, `par`, the
                // Main, a voice of a machine, a bound with a free unit): read here, the places and
                // the seal still by the old reader
                Err(_) => {
                    let (from, to, marks, by, limits) = speaker_words(&first, n)?;
                    let places_seal = read.find("] [").map(|k| &read[k + 1..]).unwrap_or("");
                    let (mut h, _) = header(&format!("[local]{places_seal}"), n)?;
                    h.from = from;
                    h.to = to;
                    h.marks = marks;
                    h.by = by.map(|b| glyph(&b));
                    h.limits = limits.iter().map(|l| glyph(l)).collect();
                    (h, "")
                }
            };
            h.labels = labels;
            h.groups = extra;
            h.place_labels = place_labels;
            for p in bare_places {
                let (kw, rest) = p.split_once(' ').unwrap_or((&p, ""));
                h.places.push(match kw {
                    "dossier" => Place::Folder(rest.to_string()),
                    "cabinet" => Place::Cabinet(rest.to_string()),
                    "équipe" | "equipe" => Place::Team(rest.to_string()),
                    "conversation" => Place::Conversation(rest.to_string()),
                    _ => Place::Platform,
                });
            }
            h.within = within.clone();
            lone = Some(block.items.len());
            block.items.push(Item::Header(h.clone()));
            current = Some(h);
            body_text = rest;
        } else {
            body_text = l.text;
        }
        if body_text.trim().is_empty() {
            continue;
        }
        let Some(mut h) = current.clone() else {
            return Err(Refused::new("LINE_REFUSED", n, 1, "a line in retreat with no header above it in its block"));
        };
        h.voice = voice;
        // the line's own head (the request, the named act) and end (the status, the renvoi)
        let (asks, body_text, status, reference) = line_ends(body_text);
        h.asks = asks.map(|a| glyph(&a));
        h.status = status.map(|s| glyph(&s));
        h.reference = reference;
        if body_text.trim().is_empty() {
            // a line that only asks: its header carries it
            match lone.take() {
                Some(at) => block.items[at] = Item::Header(h),
                None => block.items.push(Item::Header(h)),
            }
            continue;
        }
        // a fold, a voice's word on a Modality, a turn (`▽da ⇆:8 tour:+1`): read here
        if let Some(b) = fold_or_vote(body_text, n)?.or(turn(body_text, n)?) {
            if let Some(at) = lone.take() {
                block.items.remove(at);
            }
            block.items.push(Item::Line { header: h, body: b });
            continue;
        }
        let start = (body_text.as_ptr() as usize) - (l.text.as_ptr() as usize);
        let mut cur = Cursor::new(&l.text[..start + body_text.len()], n);
        cur.pos = start;
        let toks = cur.tokens()?;
        // `après ⇆t9` — a request's landmark at the end of its body (4.3.f)
        let (toks, after) = crate::parse::split_after(toks);
        if after.is_some() {
            h.marks.after = after;
        }
        for t in &toks {
            if let Some((k, id, nm)) = t.named() {
                match names.get(&(k, id.clone())) {
                    Some(prev) if prev != nm => {
                        return Err(Refused::new("NAME_CONFLICT", n, t.col(), format!("{}{id} is already «{prev}»", k.glyph())))
                    }
                    _ => {
                        names.insert((k, id.clone()), nm.clone());
                    }
                }
            }
        }
        let b = body(&h, toks, n)?;
        if let Some(at) = lone.take() {
            block.items.remove(at);
        }
        block.items.push(Item::Line { header: h, body: b });
    }
    // no break at the end
    while matches!(block.items.last(), Some(Item::Break)) {
        block.items.pop();
    }
    block.names = names;
    Ok(block)
}

/// `→8 Ⓣ 5 ▫` (keyboard `->8 (T) 5 _`) — a door (4.4).
fn gate(t: &str, n: usize) -> Result<Gate, Refused> {
    let bad = || Refused::new("LINE_REFUSED", n, 1, "a door: `→8 Ⓣ 5 ▫`");
    let w: Vec<&str> = t.split_whitespace().collect();
    let [a, s, b, c] = w.as_slice() else { return Err(bad()) };
    let vig = |x: &str| x.parse::<u8>().ok().filter(|v| (1..=9).contains(v));
    let from = strip_any(a, &["→", "->"]).and_then(vig).ok_or_else(bad)?;
    let sign = SYMBOLS.iter().find(|(_, g, k, _)| s == g || s == k).map(|r| r.0).ok_or_else(bad)?;
    Ok(Gate { from, sign, to: vig(b).ok_or_else(bad)?, contact: Contact::read(c).ok_or_else(bad)? })
}

type To = Option<(Arrow, Speaker, Option<Bound>)>;

/// A speaker group the old reader does not read: who speaks, the arrow, to whom, then the bound of a
/// listening, the landmarks, `par` and its protocol, and the other words as written.
fn speaker_words(g: &str, n: usize) -> Result<(Speaker, To, Marks, Option<String>, Vec<String>), Refused> {
    let words: Vec<&str> = g.split_whitespace().collect();
    let mut i = 0;
    let take = |i: &mut usize| -> Result<Speaker, Refused> {
        let w = *words.get(*i).ok_or_else(|| Refused::new("LINE_REFUSED", n, 1, "a header names who speaks"))?;
        *i += 1;
        if w == "humain" {
            let h = words.get(*i).ok_or_else(|| Refused::new("LINE_REFUSED", n, 1, "`humain h`"))?;
            *i += 1;
            return Ok(Speaker::Human(ident(h, n, 1)?));
        }
        let canon = crate::analyse::machine_canon(w).map(str::to_string).unwrap_or_else(|| if w == "coeur" { "cœur".into() } else { w.to_string() });
        Ok(Speaker::Machine(canon))
    };
    let from = take(&mut i)?;
    let arrow = match words.get(i).copied() {
        Some("→" | "->") => Some(Arrow::Call),
        Some("⇢" | "~>") => Some(Arrow::Listen),
        Some("⇒" | "=>") => Some(Arrow::Auth),
        Some("↛" | "-/>") => Some(Arrow::Forbidden),
        _ => None,
    };
    let mut to = None;
    if let Some(a) = arrow {
        i += 1;
        let target = take(&mut i)?;
        let mut bound = None;
        if a == Arrow::Listen {
            if let Some(b) = words.get(i).and_then(|w| listen_bound(w)) {
                bound = Some(b);
                i += 1;
            }
        }
        to = Some((a, target, bound));
    }
    let mut by = None;
    let mut limits = Vec::new();
    while let Some(&w) = words.get(i) {
        i += 1;
        if w == "par" {
            by = words.get(i).map(|p| p.to_string());
            i += 1;
        } else {
            limits.push(w.to_string());
        }
    }
    Ok((from, to, Marks::default(), by, limits))
}

/// `≤50/10min` — the bound of a listening (its lines, in its period).
fn listen_bound(b: &str) -> Option<Bound> {
    let r = strip_any(b, &["≤", "<="])?;
    let (lines, per) = r.split_once('/')?;
    let digits = per.find(|c: char| !c.is_ascii_digit())?;
    let (every, unit) = per.split_at(digits);
    ["s", "min", "h"].contains(&unit).then_some(())?;
    Some(Bound { lines: lines.parse().ok()?, every: every.parse().ok()?, unit: unit.to_string() })
}

/// A line's own head and end (4.3.d, C.6): `!request` first; then, from the end, `n°renvoi` and
/// the status `≡ ≅ ≈`. Gives back what remains of the body, a slice of the line.
fn line_ends(body: &str) -> (Option<String>, &str, Option<String>, Option<String>) {
    let mut b = body.trim();
    let mut asks = None;
    if let Some(r) = b.strip_prefix('!') {
        // a name in guillemets may hold spaces
        let end = if r.starts_with('«') { r.find('»').map(|k| k + '»'.len_utf8()).unwrap_or(r.len()) } else { r.find(' ').unwrap_or(r.len()) };
        asks = Some(r[..end].to_string());
        b = r[end..].trim_start();
    }
    let mut reference = None;
    if let Some(i) = b.rfind(' ').map(|i| i + 1).or(Some(0)) {
        let last = &b[i..];
        // `n°8a`, at the keyboard `no8a`: a renvoi only as the line's last word (C.7)
        if let Some(r) = last.strip_prefix("n°").or_else(|| last.strip_prefix("no").filter(|r| r.starts_with(|c: char| c.is_ascii_digit()))) {
            reference = Some(r.to_string());
            b = b[..i].trim_end();
        }
    }
    let mut status = None;
    if let Some(i) = b.rfind(' ').map(|i| i + 1).or(Some(0)) {
        // the status, in glyphs or at the keyboard (`%id`, `%ho`, `%an`, 4.1.e bis)
        if matches!(&b[i..], "≡" | "≅" | "≈" | "%id" | "%ho" | "%an") {
            status = Some(b[i..].to_string());
            b = b[..i].trim_end();
        }
    }
    (asks, b, status, reference)
}

/// `|⇆|=12`, `|topi|` (a fold, 2.3.c) and `▽da:sûr(1,3)` (a voice's word, 4.2.j): the two bodies
/// the old word reader does not read.
fn fold_or_vote(b: &str, n: usize) -> Result<Option<Body>, Refused> {
    let b = b.trim();
    if b.contains(' ') {
        return Ok(None);
    }
    if let Some(frame) = b.strip_prefix('⟨').and_then(|s| s.strip_suffix('⟩'))
        .or_else(|| b.strip_prefix("<|").and_then(|s| s.strip_suffix("|>"))) {
        return Ok(Some(Body::Unfold { frame: ident(frame, n, 1)? }));
    }
    if let Some(r) = b.strip_prefix('|') {
        let Some(close) = r.find('|') else { return Ok(None) };
        let of = r[..close].to_string();
        let tail = &r[close + 1..];
        let count = match tail.strip_prefix('=') {
            Some(c) => Some(c.parse::<u64>().map_err(|_| Refused::new("LINE_REFUSED", n, 1, "a fold counts its lines: `|⇆|=12`"))?),
            None if tail.is_empty() => None,
            None => return Ok(None),
        };
        return Ok(Some(Body::Fold { of: glyph(&of), count }));
    }
    if let Some(r) = strip_any(b, &["▽", "\\/"]) {
        let Some((m, w)) = r.split_once(':') else { return Ok(None) };
        // (a vote is one word; a turn is read below, by `turn`)
        if m.is_empty() || w.is_empty() {
            return Ok(None);
        }
        if let Some(s) = w.strip_prefix('=') {
            let level = s.parse::<u8>().ok().filter(|d| *d <= MAX_DEGREE)
                .ok_or_else(|| Refused::new("DEGREE_OUT_OF_RANGE", n, 1, "a collective level is 0 to 4"))?;
            return Ok(Some(Body::CollectiveLevel { modality: ident(m, n, 1)?, level }));
        }
        let Some(word) = crate::parse::word(w, n, 1)? else { return Ok(None) };
        return Ok(Some(Body::Vote { modality: ident(m, n, 1)?, word }));
    }
    Ok(None)
}

/// `▽da ⇆:8 tour:+1` · `▽goals ⇆:7` — a Pocket's turn, or a Creature's Reaction (2.6.c): a
/// Modality, the Action proposed, and the turn kept or left.
fn turn(b: &str, n: usize) -> Result<Option<Body>, Refused> {
    let w: Vec<&str> = b.split_whitespace().collect();
    if !(2..=3).contains(&w.len()) {
        return Ok(None);
    }
    let Some(m) = strip_any(w[0], &["▽", "\\/"]) else { return Ok(None) };
    let Some(a) = strip_any(w[1], &["⇆:", "<>:"]).and_then(|a| a.parse::<u8>().ok()) else { return Ok(None) };
    let turn = match w.get(2) {
        None => None,
        Some(t) => match t.strip_prefix("tour:") {
            Some("+1") => Some(1),
            Some("-1") => Some(-1),
            _ => return Ok(None),
        },
    };
    Ok(Some(Body::Turn { modality: ident(m, n, 1)?, action: a, kept: turn == Some(1), turn }))
}

/// What `Block` keeps as written, in one form: the glyphs (the writer gives either form back).
fn glyph(s: &str) -> String {
    // the period of re-reading, `↻2s` (keyboard `*2s`, 4.1.h), a word of the header alone here,
    // where the formateur would want its place to read it
    if let Some(r) = s.strip_prefix('*').filter(|r| r.starts_with(|c: char| c.is_ascii_digit())) {
        return format!("↻{r}");
    }
    match s {
        "%id" => return "≡".into(),
        "%ho" => return "≅".into(),
        "%an" => return "≈".into(),
        _ => {}
    }
    crate::form::to_glyph(s)
}

/// The gate a core or a post applies to the lines it is handed, on the new path: what the analysis
/// refuses, and a local line, which is drawn and never sent (`LOCAL_ONLY`).
pub fn judge_block(text: &str) -> Result<Block, Refused> {
    let b = parse_block(text)?;
    for (n, h, _) in b.lines() {
        if matches!(&h.from, Speaker::Machine(m) if m == "local") {
            return Err(Refused::new("LOCAL_ONLY", n, 1, "a local line is drawn, never sent"));
        }
    }
    Ok(b)
}

/// One file of a corpus read on a common journal (§ 3.1, § 4.2.k): a view, or a branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    View,
    Branch,
}

/// A corpus of several files on one journal (§ 3.1, [Decided]; `dd.corpus(socle, journal, vues)`): the
/// base (the socle, then the journal) read as one trunk, then each view or branch judged against it
/// a node a view uses that neither the socle nor the journal names is `NODE_UNKNOWN`; a branch
/// names its own — and lowered. The roles are given by the reading, never by the file.
pub fn corpus(base: &[&str], files: &[(&str, Role)]) -> Result<(Block, Vec<Block>), Refused> {
    let mut trunk = Block::default();
    for t in base {
        let b = parse_block(t)?;
        for (k, v) in b.names {
            if let Some(prev) = trunk.names.get(&k).filter(|p| **p != v) {
                return Err(Refused::new("NAME_CONFLICT", 0, 1, format!("{}{} is already «{prev}»", k.0.glyph(), k.1)));
            }
            trunk.names.insert(k, v);
        }
        trunk.items.extend(b.items);
    }
    let known = crate::analyse::corpus_known(base.iter().copied());
    let mut out = Vec::with_capacity(files.len());
    for (t, role) in files {
        let mut res = crate::analyse::check_text(t);
        let own = crate::analyse::branch_names(t, &known, *role == Role::Branch);
        crate::analyse::view_check(&mut res, &known, &own);
        if let Some(v) = res.into_iter().find(|v| v.level == 'R') {
            return Err(Refused::new(v.codes.first().copied().unwrap_or("LINE_REFUSED"), v.line, 1, format!("refused by the analysis, in corpus ({})", v.codes.join(", "))));
        }
        out.push(lower(t)?);
    }
    Ok((trunk, out))
}

// the cartouche is read by the compiler, the drawing only shows it: moved from `drawing`.
/// The `[cartouche]` block of a text, to the byte: from `[cartouche]` up to the blank line.
pub fn cartouche_block(text: &str) -> Option<&str> {
    let start = text.find("[cartouche]")?;
    if !text[..start].trim().is_empty() {
        return None;
    }
    let rest = &text[start..];
    let mut end = rest.len();
    let mut at = 0;
    for l in rest.split_inclusive('\n') {
        if l.trim().is_empty() {
            end = at;
            break;
        }
        at += l.len();
    }
    Some(rest[..end].trim_end_matches(['\n', '\r']))
}
