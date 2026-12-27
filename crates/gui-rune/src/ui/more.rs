//! The end of a list that is not all here: reaching it brings the rest.

use rune::{El, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Spinner};

use crate::state::State;

/// Goes last in a list with more to come and calls `load` as it comes into view.
/// `have` counts what is here: with more of it, a foot still in view asks again.
/// After an `error` nothing is asked for until the user says so.
#[must_use]
pub fn more(
    k: &Kit,
    key: &str,
    have: usize,
    error: Option<&str>,
    load: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let foot = col().w_full().py(10.0).gap(6.0).items_center();
    if let Some(error) = error.filter(|error| !error.is_empty()) {
        let retry = Button::new(crate::i18n::display("device_login.retry"))
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .on_press_tx(load)
            .build(k)
            .key(format!("{key}-retry"));
        return foot
            .key(format!("{key}-failed"))
            .child(text(error.to_owned()).font(crate::ui::small_print(k)).color(k.c.danger.fg).wrap())
            .child(retry);
    }
    foot.key(format!("{key}-{have}"))
        .on_visible(move |s: &mut State, seen, tx| {
            if seen {
                load(s, tx);
            }
        })
        .child(row().child(Spinner::new().build(k)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime, ScrollSpec, el};

    fn view(s: &State, _: &mut rune::Cx<State>) -> El {
        let k = crate::ui::kit(s);
        let have = s.features.worldview.visits_more;
        let rows = (0..have).map(|at| el().key(format!("row-{at}")).w_full().h(40.0));
        let foot = (have < 30).then(|| more(&k, "more", have, None, |s, _| s.features.worldview.visits_more += 1));
        col().key("list").w_full().h(200.0).scroll(ScrollSpec::default()).child(
            col().w_full().children(rows).children(foot),
        )
    }

    #[test]
    fn a_list_fills_the_view_and_stops_until_it_is_scrolled() {
        let mut rt = Runtime::new(State::default(), view, [300.0, 200.0].into(), Env::new(true, 1.0));
        for at in 0..60 {
            rt.frame(f64::from(at) * 0.1);
        }
        let have = rt.state.features.worldview.visits_more;
        assert!((4..=7).contains(&have), "{have} rows for a view of five");
    }
}
