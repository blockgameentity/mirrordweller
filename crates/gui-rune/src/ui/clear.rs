//! The clear button of a search field, only while there is something to clear.

use rune_kit::TextInput;

pub trait ClearWhen {
    #[must_use]
    fn clear_when_filled(self, text: &str) -> Self;
}

impl ClearWhen for TextInput {
    fn clear_when_filled(self, text: &str) -> Self {
        if text.is_empty() { self } else { self.clear_button() }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// `.build(k)` wraps a field in a box, and a box silently ignores these: the field
    /// then looks right but takes no typing. They belong before `.build(k)`.
    fn check(dir: &Path, wrong: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                check(&path, wrong);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                let code = std::fs::read_to_string(&path).unwrap();
                let late = code.split(".build(k)").skip(1).any(|after| {
                    let next = after.trim_start();
                    [".on_edit(", ".on_submit(", ".on_change("].iter().any(|hook| next.starts_with(hook))
                });
                if late {
                    wrong.push(path.display().to_string());
                }
            }
        }
    }

    #[test]
    fn text_fields_are_bound_before_they_are_built() {
        let mut wrong = Vec::new();
        check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut wrong);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
