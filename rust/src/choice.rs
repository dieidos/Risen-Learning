//! `use_choice`: the moment the agent passes to cooperation.
//!
//! Up to it, the agent codes alone, in the code. Where several ways on are possible, it leaves the code for the shared
//! Board: if a precedent says it is safe, it goes on alone; otherwise it raises its hand, and a Choice opens before the
//! people and the other agents. A person decides it, in the AI tool, never from the code.
//!
//! ```
//! use risen_learning::{use_choice, use_idea, ChoiceRefused};
//!
//! fn ship(country: Option<&str>) -> Result<String, ChoiceRefused> {
//!     if country.is_none() {
//!         use_choice("no country: which tax applies?")?; // the raised hand: nothing back, or a person's no
//!     }
//!     Ok("shipped".to_owned())
//! }
//! let delete = use_choice(use_idea(|user: String| format!("deleted {user}"))); // held until a person lets its caller in
//! assert!(delete.held());
//! let waiting = use_choice(()); // nothing: the Choices that wait, to read
//! # assert!(waiting.is_empty() && ship(None).is_ok());
//! ```
//!
//! **The raised hand gives nothing back**: with a precedent that says yes, the code goes on and no
//! Choice opens; with none (Silence), a Choice opens and the code goes on; with a precedent that says no, it is
//! `Err(ChoiceRefused)`, with the source of the refusal, for the function to stop with `?`. The precedents are read
//! again after 30 seconds, and kept in memory only; without a network it is Silence, so nothing is refused wrongly
//!. The words stay on this screen: the files and the Wall see only their fingerprint, unless a person
//! lets them.

use std::fmt;

use crate::ideas::{raise_hand, waiting, Choice, Idea};

/// The mark a raised hand leaves on its passage, and the nature of the Choice it opens.
pub const RAISED_HAND: &str = "raised_hand";

/// A person already said no to this raised hand: the call stops here. `source` is the point the
/// precedent was read at, the same on every machine of the team; the agent reads it, and the Choice in the AI tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceRefused {
    pub message: String,
    pub source: String,
}

impl fmt::Display for ChoiceRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ChoiceRefused {}

/// What `use_choice` reads: words (the raised hand), an Idea (held), or nothing, `()` (the Choices that wait).
pub trait Chosen {
    type Output;
    fn chosen(self) -> Self::Output;
}

impl Chosen for &str {
    type Output = Result<(), ChoiceRefused>;
    fn chosen(self) -> Self::Output {
        raise_hand(self)
    }
}

impl Chosen for String {
    type Output = Result<(), ChoiceRefused>;
    fn chosen(self) -> Self::Output {
        raise_hand(&self)
    }
}

impl<F> Chosen for Idea<F> {
    type Output = Idea<F>;
    fn chosen(self) -> Idea<F> {
        self.holding()
    }
}

impl Chosen for () {
    type Output = Vec<Choice>;
    fn chosen(self) -> Vec<Choice> {
        waiting()
    }
}

/// The raised hand (words, inside a probed function), the held function (an Idea), or the Choices that wait (`()`).
#[must_use = "a raised hand may be refused: stop with `?`"]
pub fn use_choice<C: Chosen>(what: C) -> C::Output {
    what.chosen()
}
