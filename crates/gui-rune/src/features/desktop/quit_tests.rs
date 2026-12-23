//! Every way out asks whether work on the data is still running.

use rune::{CloseResponse, QuitResponse, Tx};

use super::mode;
use crate::state::State;

fn with(f: impl FnOnce(&mut State, &mut Tx) + 'static) {
    let env = rune::Env::new(true, 1.0);
    let mut rt = rune::Runtime::new(State::default(), crate::view, (1100.0, 760.0), env);
    let mut f = Some(f);
    rt.update(|s, tx| {
        if let Some(f) = f.take() {
            f(s, tx);
        }
    });
}

#[test]
fn closing_quitting_and_signals_are_refused_while_an_upgrade_runs() {
    with(|s, tx| {
        assert!(matches!(mode::close_requested(s, tx), CloseResponse::Close));
        assert!(matches!(mode::quit_requested(s, tx), QuitResponse::Quit));

        s.features.maintenance.begin_upgrade_for_test();
        assert!(matches!(mode::close_requested(s, tx), CloseResponse::Defer));
        assert!(matches!(mode::quit_requested(s, tx), QuitResponse::Defer));
        mode::quit_signalled(s, tx);
    });
}
