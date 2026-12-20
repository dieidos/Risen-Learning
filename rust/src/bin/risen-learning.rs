//! `risen-learning`: the Map of a project folder, and the sign-in, from the command line. The same words and the same exit
//! codes as the Python and npm packages' own command.
//!
//!     cargo install risen-learning --features secure-store
//!     risen-learning map

use risen_learning::project::{anticipate, run, unavailable, Asked};
use risen_learning::{Client, Error};

const USAGE: &str = "risen-learning map [folder] [--save] [--accept [FOLDER/ …]] [--refuse DOOR …] [--level module|function] [--list]
risen-learning map simulate [folder]
risen-learning map anticipate [folder] --without X … | --only X … [--run]
risen-learning login [--browser] [--endpoint <url>]
risen-learning logout [--endpoint <url>]

  folder     the project's folder (default: here)
  --save     what is seen now becomes the committed Map (.risen-learning/): commit it with the code
  --accept   the doors proposed become doors: all of them, or those of these folders
  --refuse   these proposed doors are not doors; a FOLDER/ refuses every door in it
  --level    module (by default), or down to each function nothing reaches
  --list     list every door proposed, not only their count by folder
  --without  without the trials X ran in (a probed function's name, or a trial's label)
  --only     only the trials X ran in
  --run      run the project's tests first (cargo test)

Exit codes of map: 0 everything holds; 1 a rule is broken; 2 a Choice waits for a person; 3 the code could not be read.";

/// How many words an option takes.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    None,
    One,
    Some,
    Any,
}

type Options = &'static [(&'static str, Takes)];
const MAP: Options = &[("save", Takes::None), ("list", Takes::None), ("accept", Takes::Any), ("refuse", Takes::Some), ("level", Takes::One)];
const ANTICIPATE: Options = &[("without", Takes::Some), ("only", Takes::Some), ("run", Takes::None)];
const SIGN_IN: Options = &[("browser", Takes::None), ("endpoint", Takes::One)];
const SIGN_OUT: Options = &[("endpoint", Takes::One)];

/// What was typed: the words without an option, then each option with its own.
#[derive(Debug, Default)]
struct Typed {
    words: Vec<String>,
    options: Vec<(&'static str, Vec<String>)>,
}

impl Typed {
    fn read(argv: &[String], options: Options) -> Result<Typed, String> {
        let mut typed = Typed::default();
        let mut at = argv.iter().peekable();
        while let Some(word) = at.next() {
            let Some(option) = word.strip_prefix('-') else {
                typed.words.push(word.clone());
                continue;
            };
            let (name, own) = option.strip_prefix('-').unwrap_or("").split_once('=').map_or((option.trim_start_matches('-'), None), |(n, v)| (n, Some(v)));
            let Some(&(name, takes)) = options.iter().find(|(known, _)| *known == name) else { return Err(format!("unknown option: {word}")) };
            let mut words: Vec<String> = own.map(str::to_owned).into_iter().collect();
            let most = match takes {
                _ if own.is_some() => 0,
                Takes::None => 0,
                Takes::One => 1,
                Takes::Some | Takes::Any => usize::MAX,
            };
            while words.len() < most {
                let Some(next) = at.next_if(|next| !next.starts_with('-')) else { break };
                words.push(next.clone());
            }
            if takes == Takes::None && !words.is_empty() {
                return Err(format!("--{name} takes no value"));
            }
            if matches!(takes, Takes::One | Takes::Some) && words.is_empty() {
                return Err(format!("--{name}: a value is missing"));
            }
            typed.options.retain(|(known, _)| *known != name);
            typed.options.push((name, words));
        }
        Ok(typed)
    }

    fn of(&self, name: &str) -> Option<&Vec<String>> {
        self.options.iter().find(|(known, _)| *known == name).map(|(_, words)| words)
    }

    fn first(&self, name: &str) -> Option<&str> {
        self.of(name).and_then(|words| words.first()).map(String::as_str)
    }

    fn folder(&self) -> Result<&str, String> {
        match self.words.as_slice() {
            [] => Ok("."),
            [folder] => Ok(folder),
            more => Err(format!("one folder, not {}: {}", more.len(), more.join(" "))),
        }
    }
}

fn map(argv: &[String]) -> Result<i32, String> {
    let (action, rest) = match argv.split_first() {
        Some((first, rest)) if first == "simulate" || first == "anticipate" => (first.as_str(), rest),
        _ => ("map", argv),
    };
    let say = &mut |line: &str| println!("{line}");
    let typed = Typed::read(rest, match action { "simulate" => &[], "anticipate" => ANTICIPATE, _ => MAP })?;
    let folder = typed.folder()?;
    let given = |name: &str| typed.of(name).cloned().unwrap_or_default();
    let done = if action == "anticipate" {
        if typed.of("without").or(typed.of("only")).is_none() {
            return Err("map anticipate: --without or --only".to_owned());
        }
        anticipate(folder, &given("only"), &given("without"), typed.of("run").is_some(), say)
    } else {
        let each_function = match typed.first("level") {
            None | Some("module") => false,
            Some("function") => true,
            Some(_) => return Err("--level: module or function".to_owned()),
        };
        let asked = Asked {
            accept: typed.of("accept").cloned(),
            refuse: given("refuse"),
            save: typed.of("save").is_some(),
            list: typed.of("list").is_some(),
            each_function,
            replay_only: action == "simulate",
        };
        run(folder, &asked, say)
    };
    Ok(done.unwrap_or_else(|error| {
        eprintln!("{}", unavailable(&error));
        3
    }))
}

/// 0 when it is done; 1 a refusal, said by its name.
fn done(told: Result<&str, Error>) -> i32 {
    match told {
        Ok(said) => {
            eprintln!("{said}");
            0
        }
        Err(refused) => {
            eprintln!("{refused}");
            1
        }
    }
}

fn login(argv: &[String]) -> Result<i32, String> {
    let typed = Typed::read(argv, SIGN_IN)?;
    Ok(done(Client::login(typed.first("endpoint"), Some(typed.of("browser").is_none())).map(|_| "Signed in.")))
}

fn logout(argv: &[String]) -> Result<i32, String> {
    let typed = Typed::read(argv, SIGN_OUT)?;
    Ok(done(risen_learning::project::sign_out(typed.first("endpoint"))
        .map(|erased| if erased { "Signed out: the kept sign-in is erased." } else { "No sign-in was kept here." })))
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let asks_help = argv.is_empty() || argv.iter().any(|word| word == "--help" || word == "-h");
    let told = match argv.first().map(String::as_str) {
        _ if asks_help => {
            println!("{USAGE}");
            Ok(0)
        }
        Some("map") => map(&argv[1..]),
        Some("login") => login(&argv[1..]),
        Some("logout") => logout(&argv[1..]),
        other => Err(format!("unknown command: {}", other.unwrap_or_default())),
    };
    std::process::exit(told.unwrap_or_else(|why| {
        eprintln!("{USAGE}\n{why}");
        2
    }));
}

#[cfg(test)]
mod tests {
    use super::{Typed, MAP};

    #[test]
    fn the_words_typed_are_read_as_in_the_other_languages() {
        let read = |line: &str| Typed::read(&line.split_whitespace().map(str::to_owned).collect::<Vec<_>>(), MAP);
        let typed = read(". --accept a/ b/ --save --level=function").unwrap();
        assert_eq!(typed.folder(), Ok("."));
        assert_eq!(typed.of("accept").unwrap(), &["a/", "b/"]);
        assert_eq!(typed.first("level"), Some("function"));
        assert!(read("--accept").unwrap().of("accept").unwrap().is_empty());
        assert_eq!(read("a b").unwrap().folder().unwrap_err(), "one folder, not 2: a b");
        for (line, why) in [("--nope", "unknown option: --nope"), ("--save=1", "--save takes no value"), ("--refuse", "--refuse: a value is missing")] {
            assert_eq!(read(line).unwrap_err(), why);
        }
    }
}
