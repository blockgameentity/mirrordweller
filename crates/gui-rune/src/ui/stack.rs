//! Something opened over the page it came from.

use rune::{El, col, el};

/// `over`, where there is one, in the place of `under`. What is under stays as it is, unseen
/// and out of reach, so that going back finds every list where it was left.
#[must_use]
pub fn stacked(key: &str, under: El, over: Option<El>) -> El {
    let fill = |name: &str, child: El| {
        col()
            .key(format!("{key}-{name}"))
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .child(child.w_full().h_full())
    };
    let under = fill("under", under);
    let under = if over.is_some() { under.inert().a11y_hidden().opacity(0.0) } else { under };
    el().key(key.to_owned()).child(under).children(over.map(|over| fill("over", over)))
}
