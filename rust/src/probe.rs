//! The probes' fingerprints: a value never leaves this machine, only its salted fingerprint does.
//!
//! This module turns a Rust value into a *value tree* and hands it to the core (`core`, the same code under
//! Python, TypeScript and Rust), which decides its canonical bytes, its fingerprint and its shape. The same value gives
//! the same fingerprint in the three languages; the public vectors (`vectors/probe-fingerprints-v1.json`) prove it.
//!
//! ```
//! use risen_learning::probe::{fingerprint, shape, Salt};
//! let salt = Salt::from_hex("000102030405060708090a0b0c0d0e0f").unwrap();
//! assert_eq!(fingerprint(&3, &salt), fingerprint(&3.0, &salt)); // a whole float is that integer
//! assert_eq!(shape(&vec!["a", "b"]), "l[s]");
//! ```
//!
//! What a value becomes: `()` and `None` are nothing; `bool` a boolean; the integer types an integer; `f32` and `f64`
//! a float (a whole one is that integer); `str`, `String` and `char` text; [`Bytes`] bytes; slices, `Vec`, arrays and
//! tuples a sequence, in order; `BTreeMap` and `HashMap` a mapping (its order does not matter); `BTreeSet` and
//! `HashSet` a set; a `serde_json::Value` what it holds; [`Opaque`] only the kind you give it. Implement [`Probed`] for
//! your own types.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub use risen_learning_core::{Refused, Salt, Tree, MAX_DEPTH};

/// A value the probes can take the fingerprint of.
pub trait Probed {
    fn tree(&self) -> Tree;
    /// Whether this return says the call failed: `Err` does. A failed passage is not run again.
    fn failed(&self) -> bool {
        false
    }
}

/// The salted fingerprint of a value: 32 hex digits.
pub fn fingerprint<T: Probed + ?Sized>(value: &T, salt: &Salt) -> String {
    risen_learning_core::fingerprint(salt, &value.tree())
}

/// The shape of a value: its kinds, without any content.
pub fn shape<T: Probed + ?Sized>(value: &T) -> String {
    risen_learning_core::shape(&value.tree())
}

/// Bytes: a `Vec<u8>` or a `&[u8]` is otherwise a sequence of integers.
pub struct Bytes<'a>(pub &'a [u8]);

/// An object whose content is never read: only its kind is kept.
pub struct Opaque<'a>(pub &'a str);

impl Probed for Tree {
    fn tree(&self) -> Tree {
        self.clone()
    }
}

impl Probed for () {
    fn tree(&self) -> Tree {
        Tree::Nothing
    }
}

impl Probed for bool {
    fn tree(&self) -> Tree {
        Tree::Bool(*self)
    }
}

macro_rules! integers {
    ($($t:ty)*) => {$(
        impl Probed for $t {
            fn tree(&self) -> Tree {
                Tree::Int(self.to_string())
            }
        }
    )*};
}
integers!(i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize);

impl Probed for f64 {
    fn tree(&self) -> Tree {
        Tree::float(*self)
    }
}

impl Probed for f32 {
    fn tree(&self) -> Tree {
        Tree::float(f64::from(*self))
    }
}

impl Probed for str {
    fn tree(&self) -> Tree {
        Tree::Str(self.to_owned())
    }
}

impl Probed for String {
    fn tree(&self) -> Tree {
        Tree::Str(self.clone())
    }
}

impl Probed for char {
    fn tree(&self) -> Tree {
        Tree::Str(self.to_string())
    }
}

impl Probed for Bytes<'_> {
    fn tree(&self) -> Tree {
        Tree::Bytes(self.0.to_vec())
    }
}

impl Probed for Opaque<'_> {
    fn tree(&self) -> Tree {
        Tree::Opaque(self.0.to_owned())
    }
}

impl<T: Probed + ?Sized> Probed for &T {
    fn tree(&self) -> Tree {
        (**self).tree()
    }
}

impl<T: Probed + ?Sized> Probed for Box<T> {
    fn tree(&self) -> Tree {
        (**self).tree()
    }
}

impl<T: Probed> Probed for Option<T> {
    fn tree(&self) -> Tree {
        self.as_ref().map_or(Tree::Nothing, Probed::tree)
    }
}

/// A function that may fail: `Err` is a failed passage, kept by the kind of its error, never by its content.
impl<T: Probed, E> Probed for Result<T, E> {
    fn tree(&self) -> Tree {
        match self {
            Ok(value) => value.tree(),
            Err(_) => Tree::Opaque(std::any::type_name::<E>().to_owned()),
        }
    }
    fn failed(&self) -> bool {
        self.is_err()
    }
}

impl<T: Probed> Probed for [T] {
    fn tree(&self) -> Tree {
        Tree::List(self.iter().map(Probed::tree).collect())
    }
}

impl<T: Probed> Probed for Vec<T> {
    fn tree(&self) -> Tree {
        self.as_slice().tree()
    }
}

impl<T: Probed, const N: usize> Probed for [T; N] {
    fn tree(&self) -> Tree {
        self.as_slice().tree()
    }
}

macro_rules! tuples {
    ($(($($name:ident $index:tt),+))*) => {$(
        impl<$($name: Probed),+> Probed for ($($name,)+) {
            fn tree(&self) -> Tree {
                Tree::List(vec![$(self.$index.tree()),+])
            }
        }
    )*};
}
tuples!((A 0) (A 0, B 1) (A 0, B 1, C 2) (A 0, B 1, C 2, D 3) (A 0, B 1, C 2, D 3, E 4) (A 0, B 1, C 2, D 3, E 4, F 5));

impl<K: Probed, V: Probed> Probed for BTreeMap<K, V> {
    fn tree(&self) -> Tree {
        Tree::Map(self.iter().map(|(k, v)| (k.tree(), v.tree())).collect())
    }
}

impl<K: Probed, V: Probed, S> Probed for HashMap<K, V, S> {
    fn tree(&self) -> Tree {
        Tree::Map(self.iter().map(|(k, v)| (k.tree(), v.tree())).collect())
    }
}

impl<T: Probed> Probed for BTreeSet<T> {
    fn tree(&self) -> Tree {
        Tree::Map(self.iter().map(|item| (item.tree(), Tree::Nothing)).collect())
    }
}

impl<T: Probed, S> Probed for HashSet<T, S> {
    fn tree(&self) -> Tree {
        Tree::Map(self.iter().map(|item| (item.tree(), Tree::Nothing)).collect())
    }
}

impl Probed for serde_json::Value {
    fn tree(&self) -> Tree {
        use serde_json::Value;
        match self {
            Value::Null => Tree::Nothing,
            Value::Bool(b) => Tree::Bool(*b),
            Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
                (Some(i), _, _) => Tree::Int(i.to_string()),
                (_, Some(u), _) => Tree::Int(u.to_string()),
                (_, _, f) => Tree::float(f.unwrap_or(f64::NAN)),
            },
            Value::String(s) => Tree::Str(s.clone()),
            Value::Array(items) => Tree::List(items.iter().map(Probed::tree).collect()),
            Value::Object(entries) => Tree::Map(entries.iter().map(|(k, v)| (Tree::Str(k.clone()), v.tree())).collect()),
        }
    }
}
