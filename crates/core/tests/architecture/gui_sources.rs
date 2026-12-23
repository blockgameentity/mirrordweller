//! The production code of the Rune interface, ready for lexical scans.

use crate::support::{identifier_end, rust_sources_below, workspace_file};

pub(crate) const ROOT: &str = "crates/gui-rune/src";

pub(crate) struct Source {
    /// Path below `crates/gui-rune/src`.
    pub file: String,
    pub text: String,
    /// `text` with comments, literals and test modules blanked, byte for byte.
    pub code: String,
}

impl Source {
    pub fn new(file: &str, text: &str) -> Self {
        Self {
            file: file.to_string(),
            text: text.to_string(),
            code: without_test_modules(mask(text)),
        }
    }

    /// The source line holding byte `index`.
    pub fn line(&self, index: usize) -> &str {
        let start = self.text.as_bytes()[..index]
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |position| position + 1);
        self.text[start..].lines().next().unwrap_or_default().trim()
    }
}

pub(crate) fn production_sources() -> Vec<Source> {
    let root = workspace_file(ROOT);
    rust_sources_below(ROOT)
        .into_iter()
        .filter_map(|path| {
            let file = path
                .strip_prefix(&root)
                .expect("gui source lives below its root")
                .to_string_lossy()
                .replace('\\', "/");
            let name = file.rsplit('/').next().unwrap_or_default();
            if file.contains("tests/") || name.ends_with("tests.rs") || name.contains("_tests") {
                return None;
            }
            let text = std::fs::read_to_string(&path).expect("read gui source");
            Some(Source::new(&file, &text))
        })
        .collect()
}

/// Where `needle` occurs as a whole path or method call, not inside a longer name.
pub(crate) fn occurrences(code: &str, needle: &str) -> Vec<usize> {
    let word = |byte: u8| byte == b'_' || byte.is_ascii_alphanumeric();
    let bytes = code.as_bytes();
    code.match_indices(needle)
        .map(|(index, _)| index)
        .filter(|&index| {
            let end = index + needle.len();
            let open_start = needle.starts_with('.') || index == 0 || !word(bytes[index - 1]);
            let open_end = !word(bytes[end - 1]) || bytes.get(end).is_none_or(|next| !word(*next));
            open_start && open_end
        })
        .collect()
}

/// The index just past the bracket closing the one at `open`.
pub(crate) fn closing(code: &str, open: usize) -> usize {
    let mut depth = 0_u32;
    for (offset, byte) in code.as_bytes()[open..].iter().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return open + offset + 1;
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// The name and start of the innermost function body around `index`.
pub(crate) fn enclosing_function(code: &str, index: usize) -> Option<(&str, usize)> {
    occurrences(code, "fn ")
        .into_iter()
        .rev()
        .filter(|&at| at < index)
        .find_map(|at| {
            let name = &code[at + 3..][..identifier_end(&code[at + 3..])];
            let open = body_or_end(code, at)?;
            let inside = code.as_bytes()[open] == b'{' && index < closing(code, open);
            (!name.is_empty() && inside).then_some((name, open))
        })
}

/// The `{` or `;` ending the signature at `at`, past any `;` in `[u8; 4]`.
fn body_or_end(code: &str, mut at: usize) -> Option<usize> {
    while at < code.len() {
        match code.as_bytes()[at] {
            b'{' | b';' => return Some(at),
            b'(' | b'[' => at = closing(code, at),
            _ => at += 1,
        }
    }
    None
}

/// Blanks comments and string and character literals, keeping offsets and lines.
fn mask(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        let rest = &bytes[index..];
        let length = if rest.starts_with(b"//") {
            rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len())
        } else if rest.starts_with(b"/*") {
            text[index + 2..].find("*/").map_or(rest.len(), |at| at + 4)
        } else if let Some(length) = raw_string(bytes, index) {
            length
        } else if rest[0] == b'"' {
            quoted(rest, b'"')
        } else if rest[0] == b'\'' && is_char_literal(&text[index + 1..]) {
            quoted(rest, b'\'')
        } else {
            index += 1;
            continue;
        };
        for byte in &mut out[index..index + length] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
        index += length;
    }
    String::from_utf8(out).expect("whole literals are blanked")
}

fn raw_string(bytes: &[u8], index: usize) -> Option<usize> {
    if bytes[index] != b'r' {
        return None;
    }
    let hashes = bytes[index + 1..]
        .iter()
        .take_while(|b| **b == b'#')
        .count();
    if bytes.get(index + 1 + hashes) != Some(&b'"') {
        return None;
    }
    let end = format!("\"{}", "#".repeat(hashes));
    let body = index + 2 + hashes;
    let length = bytes[body..]
        .windows(end.len())
        .position(|window| window == end.as_bytes())
        .map_or(bytes.len() - index, |at| body + at + end.len() - index);
    Some(length)
}

fn quoted(rest: &[u8], quote: u8) -> usize {
    let mut at = 1;
    while at < rest.len() {
        match rest[at] {
            b'\\' => at += 2,
            byte if byte == quote => return at + 1,
            _ => at += 1,
        }
    }
    rest.len()
}

/// Tells `'a'` and `'\n'` from a lifetime.
fn is_char_literal(after: &str) -> bool {
    let mut characters = after.chars();
    match characters.next() {
        Some('\\') => true,
        Some(_) => characters.next() == Some('\''),
        None => false,
    }
}

/// Blanks the bodies of `#[cfg(test)] mod name { .. }`.
fn without_test_modules(mut code: String) -> String {
    for marker in ["#[cfg(test)]", "#[cfg(all(test"] {
        let mut from = 0;
        while let Some(at) = code[from..].find(marker).map(|at| at + from) {
            from = at + marker.len();
            let Some(end) = code[from..].find(['{', ';']).map(|end| end + from) else {
                break;
            };
            if code.as_bytes()[end] == b'{' && !occurrences(&code[from..end], "mod").is_empty() {
                let close = closing(&code, end);
                let blank: String = code[at..close]
                    .bytes()
                    .map(|byte| if byte == b'\n' { '\n' } else { ' ' })
                    .collect();
                code.replace_range(at..close, &blank);
            }
        }
    }
    code
}

#[test]
fn gui_scans_skip_comments_literals_and_test_modules() {
    let source = Source::new(
        "a.rs",
        "// std::fs::read\nlet a = (\"std::fs::\", r#\"Command::new(\"#, '\"', \"é\");\n\
         #[cfg(test)]\nmod early;\nfn live<'a>() {}\n#[cfg(test)]\nmod tests {\n    fn t() { std::fs::write(); }\n}\n",
    );
    assert_eq!(source.code.len(), source.text.len());
    assert!(source.code.contains("fn live<'a>() {}"));
    assert!(occurrences(&source.code, "std::fs::").is_empty());
    assert!(occurrences(&source.code, "Command::new(").is_empty());
}
