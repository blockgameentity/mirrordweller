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
    fn bound_late(code: &str) -> bool {
        code.split(".build(k)").skip(1).any(|after| {
            let next = after.trim_start();
            [".on_edit(", ".on_submit(", ".on_change("].iter().any(|hook| next.starts_with(hook))
        })
    }

    /// Without a width of its own the control has a fixed one, whatever its words need:
    /// seven tabs were one letter each.
    fn cut_short(code: &str) -> bool {
        code.split(concat!("SegmentedControl", "::new(")).skip(1).any(|after| {
            let control = after.split(".build(").next().unwrap_or_default();
            !control.contains(".fit()") && !control.contains(".width(")
        })
    }

    /// A scrolling body cuts off what stands on its edge: the outline of a field that comes
    /// first loses its top. It needs a little room there.
    fn shaved(code: &str) -> bool {
        let lines: Vec<&str> = code.lines().map(str::trim).collect();
        code.contains(concat!("Dialog", "::new("))
            && lines.iter().enumerate().any(|(at, line)| {
                let chain = lines[at + 1..].iter().take_while(|next| next.starts_with(['.', '/']));
                let to_scroll: Vec<_> = chain.take_while(|next| !next.starts_with(".child")).collect();
                *line == ".px(16.0)"
                    && to_scroll.iter().any(|next| next.starts_with(".scroll("))
                    && !to_scroll.iter().any(|next| next.starts_with(".pt(") || next.starts_with(".py("))
            })
    }

    fn check(dir: &Path, bad: fn(&str) -> bool, wrong: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                check(&path, bad, wrong);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                let code = std::fs::read_to_string(&path).unwrap();
                if bad(&code) {
                    wrong.push(path.display().to_string());
                }
            }
        }
    }

    #[test]
    fn text_fields_are_bound_before_they_are_built() {
        let mut wrong = Vec::new();
        check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), bound_late, &mut wrong);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn the_first_field_of_a_dialog_keeps_its_top_edge() {
        assert!(shaved(concat!("Dialog", "::new(a)\n.px(16.0)\n.pb(16.0)\n.scroll(x)")));
        let mut wrong = Vec::new();
        check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), shaved, &mut wrong);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn segmented_controls_are_as_wide_as_their_words() {
        let mut wrong = Vec::new();
        check(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), cut_short, &mut wrong);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
