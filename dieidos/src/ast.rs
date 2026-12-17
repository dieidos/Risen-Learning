//! Typed views over the lossless tree (SPEC-rust-interpreter lot 2).
//!
//! A view owns nothing: it reads the tree (`Cst`) and hands out what a line *is* — its kind,
//! its number, its text, its groups `[…]` and the class of each group by its opening word
//! (C.2), its body. The analysis (lot 3) reads these views; the lowering to `Block` reads them
//! already.

use crate::cst::{Child, Cst, NodeKind};

/// One physical line, as the tree cut it.
#[derive(Debug, Clone, Copy)]
pub struct LineView<'a> {
    pub kind: NodeKind,
    /// 1-based.
    pub number: usize,
    /// The node of the line (a blank run counts as one node for all its lines).
    pub node: u32,
    /// The line's text, without its newline.
    pub text: &'a str,
}

/// What a group `[…]` opens (C.2), read from its first word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupClass {
    /// `[cartouche]`.
    Cartouche,
    /// `[vocabulaire]`.
    Vocabulary,
    /// `[cible]`, `[à-blanc]`, `[supposé]`, `[retiré]`, `[issue x]`: a group of bodies.
    BodyGroup,
    /// `[local]`, `[intérieur x]`, `[dépôt …]`: a declaration.
    Declaration,
    /// `[plateforme]`, `[cabinet c]`, `[dossier d]`, `[conversation x]`, `[équipe x]`, `[tour x]`.
    Place,
    /// `[rang n]`, `[point n]`, `[empreinte h]`, `[clé k]`, `[scellé t]`: the seal, the guardian's.
    Seal,
    /// `[voix …]`.
    Voice,
    /// A machine, a reader, `humain h`, `chœur`, `vous`, `service`, `main …`, with or without an
    /// arrow: who speaks, and to whom.
    Speaker,
    /// Anything else (the drawing's layer, the proposed forms of C.9): read in lot 3.
    Other,
}

/// Classify a group by its inner text (between the brackets).
pub fn group_class(inner: &str) -> GroupClass {
    let first = inner.split(' ').next().unwrap_or("");
    match first {
        "cartouche" => GroupClass::Cartouche,
        "vocabulaire" => GroupClass::Vocabulary,
        "cible" | "à-blanc" | "a-blanc" | "supposé" | "suppose" | "retiré" | "retire" | "issue" => GroupClass::BodyGroup,
        "local" | "intérieur" | "interieur" | "dépôt" | "depot" => GroupClass::Declaration,
        "plateforme" | "cabinet" | "dossier" | "conversation" | "équipe" | "equipe" | "tour" => GroupClass::Place,
        "rang" | "point" | "empreinte" | "clé" | "cle" | "scellé" | "scelle" | "rejoué" | "rejoue" => GroupClass::Seal,
        "voix" => GroupClass::Voice,
        _ if is_speaker(first) => GroupClass::Speaker,
        _ => GroupClass::Other,
    }
}

fn is_speaker(w: &str) -> bool {
    // the machine and reader names are the code's closed lists (D.1 ter); `:port` may follow
    let w = w.split(':').next().unwrap_or(w);
    crate::analyse::machine_canon(w).is_some() || crate::rules::MACHINES.contains(&w)
        || matches!(
            w,
            "coeur" | "humain" | "chœur" | "choeur" | "main" | "vous" | "service" | "local" | "mur" | "poche" | "table" | "cellule" | "appareil" | "telephone" | "plugin" | "claude"
        )
}

impl Cst {
    /// Every physical line, in order, with its kind and text.
    pub fn lines(&self) -> Vec<LineView<'_>> {
        let kinds = self.line_kinds();
        let mut nodes = Vec::with_capacity(kinds.len());
        self.line_nodes(self.root, &mut nodes);
        let mut out = Vec::with_capacity(kinds.len());
        for (i, text) in self.src.split('\n').enumerate() {
            if i >= kinds.len() {
                break;
            }
            let text = text.strip_suffix('\r').unwrap_or(text);
            out.push(LineView { kind: kinds[i], number: i + 1, node: nodes.get(i).copied().unwrap_or(self.root), text });
        }
        out
    }

    fn line_nodes(&self, n: u32, out: &mut Vec<u32>) {
        let node = self.node(n);
        match node.kind {
            NodeKind::File | NodeKind::Block | NodeKind::Cartouche => {
                for c in self.children(n) {
                    if let Child::Node(m) = c {
                        self.line_nodes(*m, out);
                    }
                }
            }
            NodeKind::Blank => {
                let count = self
                    .children(n)
                    .iter()
                    .filter(|c| matches!(c, Child::Token(t) if self.tokens[*t as usize].kind == crate::lex::TokenKind::Newline))
                    .count();
                let last_open = self.children(n).last().is_some_and(
                    |c| !matches!(c, Child::Token(t) if self.tokens[*t as usize].kind == crate::lex::TokenKind::Newline),
                );
                for _ in 0..count + usize::from(last_open) {
                    out.push(n);
                }
            }
            _ => out.push(n),
        }
    }

    /// The groups `[…]` of a header line: their inner text and class, in order.
    pub fn groups(&self, line: u32) -> Vec<(String, GroupClass)> {
        self.child_nodes(line)
            .filter(|m| self.node(*m).kind == NodeKind::Group)
            .map(|m| {
                let t = self.node_text(m);
                let inner = t.strip_prefix('[').unwrap_or(&t);
                let inner = inner.strip_suffix(']').unwrap_or(inner).to_string();
                let class = group_class(&inner);
                (inner, class)
            })
            .collect()
    }

    /// The words of a line's body (outside its groups), as text.
    pub fn body_words(&self, line: u32) -> Vec<String> {
        self.child_nodes(line).filter(|m| self.node(*m).kind == NodeKind::Word).map(|m| self.node_text(m)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cst::parse_cst;

    #[test]
    fn groups_and_body() {
        let c = parse_cst("[trinity → cœur] [cabinet c] [rang 6]   ? ⇆? Ⓣi\n[cible]\n[dépôt a ⇠ dépôt b]\n");
        let lines = c.lines();
        assert_eq!(lines.len(), 3);
        let g = c.groups(lines[0].node);
        assert_eq!(g.iter().map(|x| x.1).collect::<Vec<_>>(), vec![GroupClass::Speaker, GroupClass::Place, GroupClass::Seal]);
        assert_eq!(c.body_words(lines[0].node), vec!["?", "⇆?", "Ⓣi"]);
        assert_eq!(c.groups(lines[1].node)[0].1, GroupClass::BodyGroup);
        assert_eq!(c.groups(lines[2].node)[0].1, GroupClass::Declaration);
    }
}
