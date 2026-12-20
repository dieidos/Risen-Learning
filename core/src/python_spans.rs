//! Where each Python function of a file starts and ends, read from its text: what `scip-python` does not give. Nothing
//! runs. One reading for every language of the SDK that has no Python parser of its own.

/// The last line of each logical line, its first line and its indent; whether it opens a function.
struct Logical {
    start: i32,
    end: i32,
    indent: usize,
    function: bool,
}

/// Each function's first and last line, from 0, as Python's own parser gives them. Empty when a string or a bracket
/// never closes: left out of the graph, never invented.
pub fn python_spans(text: &str) -> Vec<(i32, i32)> {
    let Some(lines) = logical(text) else { return Vec::new() };
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.function)
        .map(|(i, l)| {
            let body = lines[i + 1..].iter().take_while(|b| b.indent > l.indent).last();
            (l.start, body.map_or(l.end, |b| b.end))
        })
        .collect()
}

/// The word of a name at the start of `rest`.
fn word(rest: &[char]) -> String {
    rest.iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect()
}

/// `def`, or `async def`.
fn opens_function(rest: &[char]) -> bool {
    match word(rest).as_str() {
        "def" => true,
        "async" => {
            let after: Vec<char> = rest[5..].iter().copied().skip_while(|c| matches!(c, ' ' | '\t')).collect();
            word(&after) == "def"
        }
        _ => false,
    }
}

fn logical(text: &str) -> Option<Vec<Logical>> {
    let text: Vec<char> = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n").chars().collect();
    let mut out: Vec<Logical> = Vec::new();
    let (mut i, mut line, mut depth, mut indent) = (0, 0i32, 0usize, 0usize);
    let mut open = false; // inside a logical line
    while i < text.len() {
        let c = text[i];
        match c {
            '\n' => {
                line += 1;
                if depth == 0 {
                    (open, indent) = (false, 0);
                }
                i += 1;
                continue;
            }
            '\\' if text.get(i + 1) == Some(&'\n') => {
                line += 1;
                i += 2;
                continue;
            }
            '#' => {
                while i < text.len() && text[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            ' ' | '\t' | '\u{c}' => {
                if !open {
                    indent = match c {
                        ' ' => indent + 1,
                        '\t' => indent / 8 * 8 + 8,
                        _ => 0,
                    };
                }
                i += 1;
                continue;
            }
            _ => {}
        }
        if !open {
            out.push(Logical { start: line, end: line, indent, function: opens_function(&text[i..]) });
            open = true;
        }
        match c {
            '"' | '\'' => {
                let triple = text.get(i + 1) == Some(&c) && text.get(i + 2) == Some(&c);
                i += if triple { 3 } else { 1 };
                loop {
                    match *text.get(i)? {
                        '\\' => {
                            line += i32::from(text.get(i + 1) == Some(&'\n'));
                            i += 2;
                        }
                        '\n' if !triple => return None,
                        '\n' => {
                            line += 1;
                            i += 1;
                        }
                        q if q == c && (!triple || (text.get(i + 1) == Some(&c) && text.get(i + 2) == Some(&c))) => {
                            i += if triple { 3 } else { 1 };
                            break;
                        }
                        _ => i += 1,
                    }
                }
            }
            '(' | '[' | '{' => {
                depth += 1;
                i += 1;
            }
            ')' | ']' | '}' => {
                depth = depth.checked_sub(1)?;
                i += 1;
            }
            _ => i += 1,
        }
        out.last_mut()?.end = line;
    }
    (depth == 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::python_spans;

    #[test]
    fn functions_end_with_their_last_statement() {
        let text = "@cached\ndef a(x,\n      y=')'):\n    \"\"\"one\ntwo: def no()\n\"\"\"\n    def inner(): return 1\n\n    # said\n    return [\n  1]\n\n\nclass Box:\n    async  def b(self):\n        pass\n\nx = 'def c():'\n";
        assert_eq!(python_spans(text), vec![(1, 10), (6, 6), (14, 15)]);
    }

    #[test]
    fn a_text_that_never_closes_gives_nothing() {
        assert!(python_spans("def a():\n    return (1\n").is_empty());
        assert!(python_spans("def a():\n    return 'x\n").is_empty());
    }
}
