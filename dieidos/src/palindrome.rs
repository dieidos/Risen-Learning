//! **The palindrome: the Reversibility between two parties** (Langage 6.4). What one party does, the other can bring
//! back: a mirror, a round trip. The Langage names the pair,
//! it computes nothing.
//!
//! The parties are told apart as the grammar already does it: a person is `humain h` (the header's
//! [`crate::Speaker::Human`]), every other party is an Agent (Ⓨ, a machine by its name). Three kinds of pair, so
//! three words, in French and in English, the last word of a line:
//!
//! | pair | French | English |
//! |---|---|---|
//! | Agent facing Agent | `palindrome:agent-agent` | `palindrome:agent-agent` |
//! | Human facing Agent | `palindrome:humain-agent` | `palindrome:human-agent` |
//! | Human facing Human | `palindrome:humain-humain` | `palindrome:human-human` |
//!
//! The same at the keyboard; the word is kept as written, so the round trip is exact.

use serde::{Deserialize, Serialize};

/// The word's prefix.
pub const PREFIX: &str = "palindrome:";

/// One of the two parties: a person or an Agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Party {
    Human,
    Agent,
}

/// The three pairs the Reversibility is between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pair {
    /// Agent facing Agent.
    AgentAgent,
    /// Human facing Agent.
    HumanAgent,
    /// Human facing Human.
    HumanHuman,
}

/// The language a pair is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tongue {
    Fr,
    En,
}

impl Pair {
    pub const ALL: [Pair; 3] = [Pair::AgentAgent, Pair::HumanAgent, Pair::HumanHuman];

    /// Its two parties, in the order the word writes them.
    pub fn parties(self) -> (Party, Party) {
        match self {
            Pair::AgentAgent => (Party::Agent, Party::Agent),
            Pair::HumanAgent => (Party::Human, Party::Agent),
            Pair::HumanHuman => (Party::Human, Party::Human),
        }
    }

    /// The pair of two parties, whatever their order.
    pub fn of(a: Party, b: Party) -> Pair {
        match (a, b) {
            (Party::Agent, Party::Agent) => Pair::AgentAgent,
            (Party::Human, Party::Human) => Pair::HumanHuman,
            _ => Pair::HumanAgent,
        }
    }

    /// The pair as written after the prefix: `humain-agent`, `human-agent`…
    pub fn name(self, t: Tongue) -> &'static str {
        match (self, t) {
            (Pair::AgentAgent, _) => "agent-agent",
            (Pair::HumanAgent, Tongue::Fr) => "humain-agent",
            (Pair::HumanAgent, Tongue::En) => "human-agent",
            (Pair::HumanHuman, Tongue::Fr) => "humain-humain",
            (Pair::HumanHuman, Tongue::En) => "human-human",
        }
    }

    /// The whole word: `palindrome:humain-agent`.
    pub fn word(self, t: Tongue) -> String {
        format!("{PREFIX}{}", self.name(t))
    }

    /// The pair a name writes (`humain-agent`, `human-agent`…), in either language.
    pub fn from_name(s: &str) -> Option<Pair> {
        Pair::ALL.into_iter().find(|p| p.name(Tongue::Fr) == s || p.name(Tongue::En) == s)
    }

    /// The pair a whole word writes (`palindrome:humain-agent`).
    pub fn from_word(w: &str) -> Option<Pair> {
        w.strip_prefix(PREFIX).and_then(Pair::from_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_pairs_both_ways_in_both_languages() {
        for p in Pair::ALL {
            for t in [Tongue::Fr, Tongue::En] {
                assert_eq!(Pair::from_word(&p.word(t)), Some(p));
            }
            let (a, b) = p.parties();
            assert_eq!(Pair::of(a, b), p);
            assert_eq!(Pair::of(b, a), p);
        }
        assert_eq!(Pair::from_word("palindrome:agent-humain"), None, "the person first");
        assert_eq!(Pair::from_word("palindrome:"), None);
    }
}
