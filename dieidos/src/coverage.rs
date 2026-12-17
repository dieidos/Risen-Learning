//! **The 144 constructions of D.6**: the closed list, numbered as D.6, and which of them a text employs.
//!
//! The grammar is stopped at 144: a construction enters only in place of another, by decision,
//! and the compiler adds none of its own. A test holds the list at exactly 144, and the
//! coverage of the two corpora at 144 of 144.
//!
//! A construction is found by a pattern on the drawn lines, the same patterns as the independent
//! tool of « Langage Dieidos »; the nine vignettes (n° 136 to
//! 144) by the realisation table of 4.5.b (`realiser.py`). Finding a pattern says that a form is
//! written, not that it is right: rightness is the analysis (`analyse.rs`).

use crate::motif::Motif;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// One construction of D.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Construction {
    /// Its number in D.6, 1 to 144.
    pub n: u16,
    /// Its section of the Langage.
    pub section: &'static str,
    /// Its name in D.6.
    pub name: &'static str,
}

/// The 135 constructions found by a pattern (D.6, n° 1 to 135): (n, §, name, pattern).
const PATTERNED: [(u16, &str, &str, &str); 135] = [
    (1, "2.1", r#"Ⓣ Idée"#, r#"Ⓣ"#),
    (2, "2.1", r#"Ⓨ Agent"#, r#"Ⓨ"#),
    (3, "2.1", r#"▽ Modalité"#, r#"▽"#),
    (4, "2.1", r#"△ Friction"#, r#"△"#),
    (5, "2.1", r#"⇆ Trace"#, r#"⇆"#),
    (6, "2.1", r#"⇅ Seuil"#, r#"⇅"#),
    (7, "2.1", r#"⊐ Skill"#, r#"⊐"#),
    (8, "2.1", r#"⊏ Perspective"#, r#"⊏"#),
    (9, "2.2", r#"Ⓨ ⊐ Ⓣ, la Skill tenue"#, r#"Ⓨ\S*\s+⊐\S*\s+Ⓣ"#),
    (10, "2.2", r#"Ⓨ ⇆ Ⓣ, l'acte"#, r#"Ⓨ\S*\s+⇆\S*\s+Ⓣ"#),
    (11, "2.2", r#"Ⓨ ⇆ △, l'acte d'où naît la friction"#, r#"Ⓨ\S*\s+⇆\S*\s+△"#),
    (12, "2.2", r#"△ Ⓨ Ⓣ ⊐, la friction et ses branches"#, r#"(^|\s)△[^\s«]*(?:«[^»]*»)?\s+Ⓨ"#),
    (13, "2.2", r#"Ⓣ ⇅ ▽, le seuil"#, r#"Ⓣ\S*\s+⇅\S*\s+▽"#),
    (14, "2.2", r#"Ⓨ ⇅ ▽, le niveau attendu"#, r#"Ⓨ\S*\s+⇅\S*\s+▽"#),
    (15, "2.2", r#"Ⓣ ⊏, la Perspective"#, r#"Ⓣ\S*\s+⊏"#),
    (16, "2.2", r#"▽ Ⓣ Ⓣ, la Modalité et ses Idées"#, r#"(^|\s)▽[^:\s]*\s+Ⓣ"#),
    (17, "2.2", r#"sous ⊐ : la Trace exerce la Skill"#, r#"⇆\S*\s+Ⓣ\S*\s+⊐"#),
    (18, "2.2", r#"la Trace dérivée (⇆ en champ)"#, r#"⇆\S+\s+Ⓣ\S*\s+(\S+\s+)?⇆[a-z0-9]"#),
    (19, "2.3", r#"[plateforme]"#, r#"\[plateforme\]"#),
    (20, "2.3", r#"[cabinet c]"#, r#"\[cabinet [^\]?]"#),
    (21, "2.3", r#"[dossier d]"#, r#"\[dossier [^\]]"#),
    (22, "2.3", r#"[conversation x]"#, r#"\[conversation "#),
    (23, "2.3", r#"le repli"#, r#"\|[^|\s]+\|"#),
    (24, "2.3", r#"[dépôt …]"#, r#"\[dépôt "#),
    (25, "2.3", r#"l'import ⇠"#, r#"⇠"#),
    (26, "2.3", r#"l'import interdit (↛ par import)"#, r#"↛[^\]]*par import"#),
    (27, "2.3", r#"l'écart nommé △x«…»"#, r#"△[a-z0-9-]+«"#),
    (28, "2.6", r#"[vocabulaire]"#, r#"^\[vocabulaire\]"#),
    (29, "2.6", r#"le nom d'instance «…» sur un symbole"#, r#"[ⓉⓎ▽△⇆⇅⊐⊏][a-z0-9-]+«"#),
    (30, "2.6", r#"le vis-à-vis ¶"#, r#"^(¶|##)"#),
    (31, "2.6", r#"la ligne du tour ([local] [tour x])"#, r#"\[local\] \[tour "#),
    (32, "4.1", r#"l'Action :n"#, r#"[⇆⊐]\S*:\d"#),
    (33, "4.1", r#"l'acte nommé :n!code"#, r#":\d+!"#),
    (34, "4.1", r#"la ligne proposée ⇆:n (sans identifiant)"#, r#"⇆:\d"#),
    (35, "4.1", r#"l'identifiant qualifié c/t1"#, r#"[ⓉⓎ⇆⊐][a-z0-9-]+/[a-z0-9]"#),
    (36, "4.1", r#"le degré =n"#, r#"(^|\s)=[0-4](\s|$)"#),
    (37, "4.1", r#"le sceau [rang][point][empreinte][clé][scellé][rejoué]"#, r#"\[rang \d+\]"#),
    (38, "4.1", r#"le renvoi n°X"#, r#"n°[0-9]"#),
    (39, "4.1", r#"✓h valide"#, r#"✓[a-z]"#),
    (40, "4.1", r#"✗h refuse"#, r#"✗[a-z]?"#),
    (41, "4.1", r#"∅h annule"#, r#"∅[a-z]"#),
    (42, "4.1", r#"la délégation Ⓨ ⊐ Ⓣ ✓"#, r#"Ⓨ\S*\s+⊐\S*:\d+\s+Ⓣ\S*\s+✓"#),
    (43, "4.1", r#"[cible]"#, r#"^\[cible"#),
    (44, "4.1", r#"[à-blanc]"#, r#"^\[à-blanc\]"#),
    (45, "4.1", r#"[supposé]"#, r#"^\[supposé\]"#),
    (46, "4.1", r#"[retiré]"#, r#"^\[retiré"#),
    (47, "4.1", r#"[issue x]"#, r#"^\[issue "#),
    (48, "4.1", r#"la borne ≤"#, r#"≤\d"#),
    (49, "4.1", r#"le délai Ns dans l'en-tête"#, r#"\[[^\]]*\s\d+(ms|s|min|h|j)\]"#),
    (50, "4.1", r#"le port :n"#, r#"[a-zœ]:\d{2,5}"#),
    (51, "4.1", r#"le compte [compte x=n]"#, r#"\[compte "#),
    (52, "4.1", r#"l'intervalle a..b"#, r#"\d+\.\.\d+"#),
    (53, "4.1", r#"la valeur d'un seuil ⇅θ≥"#, r#"⇅\S*[≥≤]\d"#),
    (54, "4.1", r#"l'issue issue:x"#, r#"issue:(won|lost|abandoned)"#),
    (55, "4.1", r#"le tour tour:±1"#, r#"tour:[+-]1"#),
    (56, "4.1", r#"la jauge ⇅θ:k"#, r#"⇅\S*:\d"#),
    (57, "4.1", r#"le statut ≡ ≅ ≈"#, r#"(^|\s)(≡|≅|≈)(\s|$)"#),
    (58, "4.1", r#"le qualifiant d'état [retiré arbre]"#, r#"\[(retiré|cible) [a-z]+\]"#),
    (59, "4.1", r#"la grandeur ou la date"#, r#"\s\d{4}-\d{2}-\d{2}|\s\d+(,\d+)?[a-z€]+(\s|$)"#),
    (60, "4.2", r#"l'appel →"#, r#"^\[[^\]]*→"#),
    (61, "4.2", r#"l'authentifié ⇒ par"#, r#"⇒[^\]]*\bpar\b"#),
    (62, "4.2", r#"l'interdit ↛"#, r#"↛"#),
    (63, "4.2", r#"l'interdit par une nature (par x)"#, r#"↛[^\]]*\bpar\b"#),
    (64, "4.2", r#"l'interdit par un contenu (↛ … !x)"#, r#"↛[^\]]*!"#),
    (65, "4.2", r#"l'interdit par un lieu"#, r#"↛[^\]]*\]\s*\[(dossier|cabinet)\]"#),
    (66, "4.2", r#"l'interdit par un symbole"#, r#"↛ \S+ [⊏¶]"#),
    (67, "4.2", r#"l'interdit par une voix"#, r#"↛ voix "#),
    (68, "4.2", r#"l'interdit par affichage"#, r#"↛[^\]]*\|Ⓨ\|"#),
    (69, "4.2", r#"l'interdit au point"#, r#"↛[^\]]* au point"#),
    (70, "4.2", r#"l'exception assumée △ sur un échange"#, r#"^\[[^\]]*[→⇒][^\]]*\].*!\S+ △"#),
    (71, "4.2", r#"le contenu !code"#, r#"(^|\s)!(?!«|refus:)[a-z]"#),
    (72, "4.2", r#"la route !«/…»"#, r#"!«/"#),
    (73, "4.2", r#"le refus en retour !refus:"#, r#"!refus:"#),
    (74, "4.2", r#"un lecteur (mur, poche, table)"#, r#"^\[(mur|poche|table)\b"#),
    (75, "4.2", r#"les voix d'une machine [voix …]"#, r#"\[voix "#),
    (76, "4.2", r#"l'application, le module"#, r#"\[(application|module) "#),
    (77, "4.2", r#"le magasin"#, r#"\[magasin "#),
    (78, "4.2", r#"le transit"#, r#"\[transit "#),
    (79, "4.2", r#"la voix écrivain"#, r#"écrivain\]"#),
    (80, "4.2", r#"la machine dans son dépôt"#, r#"^\[[a-zœ]+\] \[dépôt "#),
    (81, "4.2", r#"l'onglet, le rôle d'un lecteur"#, r#"\[(onglet|rôle) "#),
    (82, "4.2", r#"[machine] [privé]"#, r#"\[privé\]"#),
    (83, "4.2", r#"l'ordre de deux magasins"#, r#"\[magasin \S+ → magasin"#),
    (84, "4.2", r#"le magasin lu"#, r#"\[magasin \S+ lu\]"#),
    (85, "4.2", r#"l'échange entre deux voix"#, r#"^\[[a-zœ]+\.[\w-]+ →"#),
    (86, "4.2", r#"la file ≤1commande"#, r#"≤1commande"#),
    (87, "4.2", r#"[hors-file]"#, r#"\[hors-file\]"#),
    (88, "4.2", r#"la période ↻"#, r#"↻\d"#),
    (89, "4.2", r#"la durée d'un jeton (par x≤Ns)"#, r#"par \S+≤\d+(ms|s|min|h|j)"#),
    (90, "4.2", r#"l'usage unique ≤1usage"#, r#"≤1usage"#),
    (91, "4.2", r#"l'instance machine/x"#, r#"^\[[a-zœ][a-z0-9œ]*/[a-z]+"#), // a machine of D.1 ter may hold a digit (n8n/cabinet); couverture.py says [a-zœ]+
    (92, "4.2", r#"le nom d'un lieu [dossier d«…»]"#, r#"\[dossier [a-z0-9-]+«"#),
    (93, "4.2", r#"[soir]"#, r#"\[soir\]"#),
    (94, "4.2", r#"l'acte sur un nœud seul Ⓨ !code"#, r#"Ⓨ\S*\s+!"#),
    (95, "4.2", r#"le budget et sa source ⇅θ≥…@"#, r#"⇅\S*[≥≤]\d\S*@"#),
    (96, "4.3", r#"la requête à trous ?"#, r#"(^|\s)\?(\s|$)|[ⓉⓎ⇆⊐▽]\?"#),
    (97, "4.3", r#"l'écoute ⇢"#, r#"⇢"#),
    (98, "4.3", r#"la porte humaine [humain h → …] ✓"#, r#"\[humain \S+ → [^\]]*\]\s+✓"#),
    (99, "4.3", r#"la requête nommée !«nom@v»"#, r#"!«[a-z][^»]*@\d"#),
    (100, "4.3", r#"le repère au point / avant"#, r#"(au point|avant) \d"#),
    (101, "4.3", r#"la provenance ≤Nsauts"#, r#"≤\d+sauts"#),
    (102, "4.3", r#"le curseur après ⇆"#, r#"après ⇆"#),
    (103, "4.4", r#"la porte →v signe v contact"#, r#"^→[1-9] "#),
    (104, "4.4", r#"le contact ●n"#, r#"●n$"#),
    (105, "4.4", r#"le contact ●s"#, r#"●s$"#),
    (106, "4.4", r#"le contact ○"#, r#"○$"#),
    (107, "4.4", r#"le contact ▫"#, r#"▫$"#),
    (108, "4.5", r#"l'élicitation (par elicitation)"#, r#"par elicitation"#),
    (109, "4.5", r#"le lieu à trou [cabinet ?]"#, r#"\[cabinet \?\]"#),
    (110, "6.1", r#"la voie Ⓨ Ⓣ ▽m:mot"#, r#"Ⓨ\S*\s+[Ⓣ⊐]\S*\s+▽[^\s]*:"#),
    (111, "6.1", r#"la voie personne × Skill Ⓨ ⊐ ▽"#, r#"Ⓨ\S*\s+⊐\S*\s+▽"#),
    (112, "6.1", r#"Sûr, avec sa raison"#, r#"sûr\(\d+,\d+\)"#),
    (113, "6.1", r#"« Peut-être, si… » (à-voir)"#, r#"à-voir"#),
    (114, "6.1", r#"Silence@"#, r#"silence@"#),
    (115, "6.1", r#"Indisponible@"#, r#"indisponible@"#),
    (116, "6.1", r#"les sources @…"#, r#"@(refused_p|refused_c|lanes_e|ceiling|delegation_confront|refused|measure|loop|disagree|egress|idea_uncertain)"#),
    (117, "6.1", r#"/si:master"#, r#"/si:master"#),
    (118, "6.1", r#"/si:yes"#, r#"/si:yes"#),
    (119, "6.1", r#"/si:person"#, r#"/si:person"#),
    (120, "6.1", r#"/si:unread"#, r#"/si:unread"#),
    (121, "6.1", r#"/si:yes:n×k"#, r#"/si:yes:\d+×"#),
    (122, "6.1", r#"le mot agrégé ▽*"#, r#"▽\*:"#),
    (123, "6.1", r#"le niveau collectif ▽m:=k"#, r#"▽\S*:=\d"#),
    (124, "6.1", r#"le binôme Ⓨ ⊐ Ⓣ Ⓨ"#, r#"Ⓨ\S*\s+⊐\S*:\d+\s+Ⓣ\S*\s+Ⓨ"#),
    (125, "6.1", r#"la proposition du moteur Ⓨ ⇆: Ⓣ sûr(a,b)"#, r#"⇆:\d+\s+Ⓣ\S*(\s+=\d)?\s+sûr\("#),
    (126, "6.4", r#"le palindrome, la Réversibilité entre deux parties"#, r#"palindrome:|!use_reversible|!reversibility|^\[moteur\] \[voix "#),
    (127, "6.5", r#"la partition [chœur ⇢ …] [voix …]"#, r#"^\[chœur"#),
    (128, "6.5", r#"la triade △ Ⓨ Ⓨ Ⓨ Ⓣ"#, r#"△[^\s«]*(?:«[^»]*»)?\s+Ⓨ[^\s«]*(?:«[^»]*»)?\s+Ⓨ[^\s«]*(?:«[^»]*»)?\s+Ⓨ"#),
    (129, "8.3", r#"la Main [main ▽m …]"#, r#"^\[main "#),
    (130, "8.3", r#"les doigts index · pouce · majeur"#, r#"^(index|pouce|majeur)\s"#),
    (131, "6.5", r#"la ligne de voix"#, r#"^[a-z]+\s{2,}\S"#),
    (132, "4.2.k", r#"la mise en page"#, r#"^\[mise-en-page "#),
    (133, "4.2.k", r#"la place"#, r#"^\[place "#),
    (134, "4.2.k", r#"le style"#, r#"^\[style "#),
    (135, "4.2.k", r#"trait=cible"#, r#"trait=cible"#),
];

/// The closed list of D.6, in its order: exactly 144.
pub fn constructions() -> Vec<Construction> {
    let mut out: Vec<Construction> = PATTERNED.iter().map(|&(n, section, name, _)| Construction { n, section, name }).collect();
    for k in 1..=9u16 {
        out.push(Construction { n: 135 + k, section: "4.5", name: VIGNETTES[k as usize - 1] });
    }
    out
}

const VIGNETTES: [&str; 9] =
    ["la vignette 1", "la vignette 2", "la vignette 3", "la vignette 4", "la vignette 5", "la vignette 6", "la vignette 7", "la vignette 8", "la vignette 9"];

fn compiled() -> &'static Vec<Motif> {
    static M: OnceLock<Vec<Motif>> = OnceLock::new();
    M.get_or_init(|| PATTERNED.iter().map(|&(n, _, _, p)| Motif::new(p).unwrap_or_else(|e| panic!("D.6 n° {n}: {e}"))).collect())
}

/// The drawn lines of a text: after the cartouche (up to its first blank line), outside a
/// `[hors-dessin]` block.
pub fn drawn_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut i = 0;
    while i < lines.len() && !lines[i].trim().is_empty() {
        i += 1;
    }
    let mut out = Vec::new();
    let mut outside = false;
    for l in &lines[i.min(lines.len())..] {
        if l.trim().is_empty() {
            outside = false;
            continue;
        }
        if l.trim() == "[hors-dessin]" {
            outside = true;
            continue;
        }
        if !outside {
            out.push(*l);
        }
    }
    out
}

/// First source line (one-based) for each construction, outside the cartouche and off-score blocks.
pub fn witnesses(text: &str) -> std::collections::BTreeMap<u16, usize> {
    let mut found = std::collections::BTreeMap::new();
    let mut preferred = std::collections::BTreeMap::new();
    let mut cartouche = true;
    let mut off_score = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            cartouche = false;
            off_score = false;
            continue;
        }
        if trimmed == "[hors-dessin]" { off_score = true; }
        if cartouche || off_score { continue; }
        for (k, motif) in compiled().iter().enumerate() {
            let number = PATTERNED[k].0;
            if found.contains_key(&number) { continue; }
            // A quoted instance name may contain spaces between the actor and its act.
            if motif.search(line) || (matches!(number, 11 | 42) && line.contains('«') && motif.search(&strip_insts(line))) {
                found.insert(number, index + 1);
            }
        }
        // A vocabulary key, gate sign or unanswered query can mention an object
        // without drawing the object itself. Prefer its first concrete occurrence.
        let words: Vec<_> = trimmed.split_whitespace().collect();
        if line.starts_with(char::is_whitespace) && !trimmed.starts_with('[') {
            for (n, prefix) in [(1,'Ⓣ'),(2,'Ⓨ'),(3,'▽'),(4,'△'),(5,'⇆'),(6,'⇅'),(7,'⊐')] {
                if words.iter().any(|w| w.starts_with(prefix) && w.chars().nth(1).is_some_and(|c| c.is_alphanumeric())) {
                    preferred.entry(n).or_insert(index+1);
                }
            }
            if trimmed.starts_with("▽") && words.iter().filter(|w| w.starts_with('Ⓣ')).count()>=2 {
                preferred.entry(16).or_insert(index+1);
            }
            if trimmed.starts_with('|') && trimmed.contains("|=") { preferred.entry(23).or_insert(index+1); }
            if trimmed.starts_with('Ⓨ') && words.get(1).is_some_and(|w|w.starts_with('!')) { preferred.entry(94).or_insert(index+1); }
            if words.iter().any(|w| w.starts_with('⇅') && w.contains(['≤','≥']) && w.split_once(['≤','≥']).is_some_and(|(_,v)| !v.contains('-'))) {
                preferred.entry(53).or_insert(index+1);
            }
        }
        // Prefer a drawable pair to a call requesting a proof.
        if line.split_whitespace().any(|w| crate::palindrome::Pair::from_word(w).is_some()) {
            found.insert(126, index + 1);
        }
    }
    for (n,line) in preferred { if found.contains_key(&n) { found.insert(n,line); } }
    for (line, vignettes, _) in realised(text) {
        for v in vignettes { found.entry(135 + v as u16).or_insert(line); }
    }
    found
}

/// The numbers of D.6 that a text employs.
pub fn employed(text: &str) -> BTreeSet<u16> {
    witnesses(text).into_keys().collect()
}

// ─────────────────────── the realisation table of 4.5.b (the nine vignettes) ───────────────────────

const DRAW: [&str; 6] = ["notion", "texte", "place", "style", "mise-en-page", "hors-dessin"];
const GROUP_WORDS: [&str; 8] = ["cible", "à-blanc", "a-blanc", "supposé", "suppose", "retiré", "retire", "issue"];
const PLACES: [&str; 18] = [
    "plateforme", "cabinet", "dossier", "conversation", "magasin", "transit", "dépôt", "depot", "équipe", "tour", "local", "intérieur", "onglet", "rôle", "privé",
    "soir", "application", "module",
];
const SCOPES: [&str; 27] = [
    "openclaw", "railway", "passerelle", "dehors", "appareil", "lanceur", "local", "trinity", "cœur", "coeur", "poste", "moteur", "mur", "poche", "plugin", "claude",
    "caddy", "navigateur", "n8n", "table", "cellule", "exploitant", "humain", "telephone", "chemin", "hors-file", "magasin",
];

struct Rx {
    query: Motif,
    act_from: Motif,
    act_to: Motif,
    measure: Motif,
    measure_alone: Motif,
    act_on_node: Motif,
    threshold: Motif,
    lane_word: Motif,
    perspective: Motif,
    expected: Motif,
    skill: Motif,
    fold: Motif,
    turn_line: Motif,
    exchange: Motif,
    content: Motif,
    door: Motif,
    idea: Motif,
}

fn rx() -> &'static Rx {
    static R: OnceLock<Rx> = OnceLock::new();
    R.get_or_init(|| {
        let m = |p: &str| Motif::new(p).unwrap_or_else(|e| panic!("{p}: {e}"));
        Rx {
            query: m(r"(^|\s)\?(\s|$)|[ⓉⓎ▽△⇆⇅⊐⊏]\?|⇢"),
            act_from: m(r"Ⓨ\S*\s+⇆"),
            act_to: m(r"⇆\S*\s+[Ⓣ△?]"),
            measure: m(r"(✓|✗|∅|\+|-|0)[a-z0-9-]+(\s|$|≤)"),
            measure_alone: m(r"(^|\s)(✓|✗|∅)(\s|$)"),
            act_on_node: m(r"Ⓨ\S*\s+!"),
            threshold: m(r"Ⓣ\S*\s+⇅"),
            lane_word: m(r"▽[a-z0-9*]*:"),
            perspective: m(r"Ⓣ\S*\s+⊏"),
            expected: m(r"Ⓨ\S*\s+⇅\S*\s+▽"),
            skill: m(r"Ⓨ\S*\s+⊐"),
            fold: m(r"(^|\s)\|[^|\s]+\|"),
            turn_line: m(r"▽\S*\s+⇆:"),
            exchange: m(r"[→⇒↛⇠]"),
            content: m(r"!\S"),
            door: m(r"^→[1-9] "),
            idea: m(r"Ⓣ"),
        }
    })
}

/// Which vignettes realise a line (`realiser.py::classify`): the vignettes, or an empty set with
/// its tag (`résidu`, `structure`, `porte`, `PATTERN_UNREALISED`).
fn classify(head: &str, body: &str, groups: &[String]) -> (BTreeSet<u8>, &'static str) {
    let r = rx();
    let h = head.trim();
    let b = body.trim();
    let w0 = groups.first().and_then(|g| g.split_whitespace().next()).unwrap_or("");
    let mut v = BTreeSet::new();
    if DRAW.contains(&w0) || h.contains('⇉') {
        return (v, "résidu");
    }
    if w0 == "état" || w0 == "vocabulaire" {
        return (v, "structure");
    }
    if GROUP_WORDS.contains(&w0) && b.is_empty() {
        return (v, "structure");
    }
    if r.door.at_start(b) || r.door.at_start(h) {
        return (v, "porte");
    }
    if b.starts_with('¶') || b.starts_with("##") || h.starts_with('¶') || h.starts_with("##") {
        v.insert(7);
        return (v, "vis-à-vis");
    }
    if r.query.search(&format!("{h} {b}")) {
        v.insert(7);
    }
    if r.act_from.search(b) && r.act_to.search(b) {
        v.insert(1);
    }
    if r.measure.search(b) || r.measure_alone.search(b) || r.act_on_node.search(b) {
        v.insert(2);
    }
    if r.threshold.search(b) || r.lane_word.search(b) || r.perspective.search(b) || r.expected.search(b) {
        v.insert(3);
    }
    if b.starts_with('▽') && r.idea.count(b) >= 1 && !b.split_whitespace().next().unwrap_or("").contains(':') {
        v.insert(5);
    }
    if b.starts_with('△') {
        v.insert(1);
    }
    if r.skill.search(b) && !r.lane_word.search(b) {
        v.insert(8);
    }
    if r.fold.search(b) || b.contains('⟨') {
        v.insert(8);
    }
    if r.turn_line.search(b) {
        v.insert(7);
    }
    if r.exchange.search(h) || (r.content.search(b) && !r.act_on_node.search(b)) {
        v.insert(9);
    }
    let first_word = |g: &String| g.split_whitespace().next().map(str::to_string);
    if w0 == "moteur" && groups.iter().skip(1).any(|g| first_word(g).as_deref() == Some("voix")) {
        v.insert(4);
    }
    let in_places = groups.iter().skip(1).any(|g| first_word(g).is_some_and(|w| PLACES.contains(&w.as_str())));
    if (in_places || matches!(w0, "dépôt" | "depot" | "magasin")) && v.is_empty() {
        v.insert(8);
    }
    if matches!(w0, "chœur" | "choeur" | "main") {
        v.insert(6);
    }
    if v.is_empty() && !groups.is_empty() && b.is_empty() && w0.contains('.') && matches!(w0.split('.').next(), Some("moteur" | "trinity" | "cœur")) {
        v.insert(4);
    }
    let w0 = w0.split('/').next().unwrap_or("");
    if v.is_empty() && !groups.is_empty() && b.is_empty() && SCOPES.contains(&w0) {
        v.insert(if groups.len() == 1 { 9 } else { 8 });
    }
    if v.is_empty() {
        (v, "PATTERN_UNREALISED")
    } else {
        (v, "")
    }
}

/// `⇆([a-z0-9-]*/?t[0-9]+)\S*\s+(?:\S+\s+)?(Ⓣ[a-z0-9-]+)`: the act's identifier and its Idea, the
/// first such pair in the line.
fn act_and_idea(body: &str) -> Option<(String, String)> {
    let cs: Vec<char> = body.chars().collect();
    let name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    for s in 0..cs.len() {
        if cs[s] != '⇆' {
            continue;
        }
        let start = s + 1;
        let run = cs[start..].iter().take_while(|c| name(**c)).count();
        // the longest prefix of the run that is followed by `/?t[0-9]+`, digits greedy
        let mut found = None;
        'p: for p in (0..=run).rev() {
            for slash in [true, false] {
                let mut k = start + p;
                if slash {
                    if cs.get(k) != Some(&'/') {
                        continue;
                    }
                    k += 1;
                }
                if cs.get(k) != Some(&'t') {
                    continue;
                }
                let d = cs[k + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                if d > 0 {
                    let j = k + 1 + d;
                    found = Some((cs[start..j].iter().collect::<String>(), j));
                    break 'p;
                }
            }
        }
        let Some((id, mut j)) = found else { continue };
        while j < cs.len() && !cs[j].is_whitespace() {
            j += 1;
        }
        let ws = cs[j..].iter().take_while(|c| c.is_whitespace()).count();
        if ws == 0 {
            continue;
        }
        j += ws;
        let idea_at = |k: usize| -> Option<String> {
            if cs.get(k) != Some(&'Ⓣ') {
                return None;
            }
            let n = cs[k + 1..].iter().take_while(|c| name(**c)).count();
            (n > 0).then(|| cs[k..k + 1 + n].iter().collect())
        };
        // one word between first (the optional group is greedy), then none
        let mut k = j;
        while k < cs.len() && !cs[k].is_whitespace() {
            k += 1;
        }
        let ws2 = cs[k..].iter().take_while(|c| c.is_whitespace()).count();
        if k > j && ws2 > 0 {
            if let Some(i) = idea_at(k + ws2) {
                return Some((id, i));
            }
        }
        if let Some(i) = idea_at(j) {
            return Some((id, i));
        }
    }
    None
}

/// `re.sub(r'«[^»]*»', '', g)`.
fn strip_insts(g: &str) -> String {
    let mut out = String::new();
    let mut rest = g;
    while let Some(a) = rest.find('«') {
        match rest[a..].find('»') {
            Some(b) => {
                out.push_str(&rest[..a]);
                rest = &rest[a + b + '»'.len_utf8()..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// Every drawn line's realisation (`realiser.py::analyse`): (line, vignettes, tag).
pub fn realised(text: &str) -> Vec<(usize, BTreeSet<u8>, &'static str)> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut i = 0;
    while i < lines.len() && !lines[i].trim().is_empty() {
        i += 1;
    }
    let mut rows = Vec::new();
    let (mut outside, mut head, mut groups) = (false, String::new(), Vec::<String>::new());
    let mut seen: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for (n0, raw) in lines.iter().enumerate().skip(i) {
        let n = n0 + 1;
        let line = raw.trim_end();
        if line.trim().is_empty() {
            outside = false;
            continue;
        }
        if line.trim() == "[hors-dessin]" {
            outside = true;
            rows.push((n, BTreeSet::new(), "résidu"));
            continue;
        }
        let body: String;
        if line.starts_with('[') {
            // ^((?:\s*\[[^\]]*\])+)(.*)$, and the groups with their «…» taken out
            let cs: Vec<char> = line.chars().collect();
            let mut k = 0;
            let mut gs = Vec::new();
            loop {
                let mut j = k;
                while j < cs.len() && cs[j].is_whitespace() {
                    j += 1;
                }
                if cs.get(j) != Some(&'[') {
                    break;
                }
                let Some(e) = cs[j + 1..].iter().position(|c| *c == ']') else { break };
                gs.push(cs[j + 1..j + 1 + e].iter().collect::<String>());
                k = j + 2 + e;
            }
            head = cs[..k].iter().collect();
            groups = gs.iter().map(|g| strip_insts(g)).collect();
            body = cs[k..].iter().collect();
        } else if line.starts_with('¶') || line.starts_with("##") || line.starts_with('→') {
            let (v, tag) = classify(line, "", &[]);
            rows.push((n, if outside { BTreeSet::new() } else { v }, if outside { "hors-dessin" } else { tag }));
            continue;
        } else {
            body = line.to_string();
        }
        let (mut v, tag) = classify(&head, &body, &groups);
        if !outside {
            if let Some((act, idea)) = act_and_idea(&body) {
                if seen.get(&idea).is_some_and(|a| *a != act) {
                    v.insert(6);
                }
                seen.insert(idea, act);
            }
        }
        let tag = if outside && (!v.is_empty() || tag == "PATTERN_UNREALISED") { "hors-dessin" } else { tag };
        rows.push((n, if outside { BTreeSet::new() } else { v }, tag));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_closed_at_144() {
        let c = constructions();
        assert_eq!(c.len(), 144);
        assert!(c.iter().enumerate().all(|(k, x)| x.n as usize == k + 1), "numbered as D.6");
        let _ = compiled();
        let _ = rx();
    }

    #[test]
    fn a_line_finds_its_constructions() {
        // under ⇒: since the oracle v29 (4.1.f), a machine carries a person's measure under ⇒ only
        let e = employed("\n[trinity ⇒ cœur par mtls]\n Ⓨa ⇆t1:3 Ⓣi ✓h\n");
        assert!(e.contains(&1) && e.contains(&2) && e.contains(&5) && e.contains(&10), "{e:?}");
        assert!(e.contains(&136), "vignette 1: Ⓨ ⇆ Ⓣ");
        assert!(e.contains(&144), "vignette 9: an exchange");
    }
}
