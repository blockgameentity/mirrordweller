//! Named buttons of a page: each its own beside the title, or all in one menu on a phone and when they are many.

use std::rc::Rc;

use rune::{El, Icon, Tx};
use rune_kit::{Button, ButtonVariant, Kit, Menu, MenuItem};

use super::detail::more_button;
use super::measure::phone;
use crate::state::State;

type Press = Rc<dyn Fn(&mut State, &mut Tx)>;

/// Something a page offers that is not about one row of it.
pub struct HeadAction {
    key: &'static str,
    label: String,
    icon: Option<&'static Icon>,
    press: Press,
}

impl HeadAction {
    #[must_use]
    pub fn new(key: &'static str, label: String, press: impl Fn(&mut State, &mut Tx) + 'static) -> Self {
        Self { key, label, icon: None, press: Rc::new(press) }
    }

    #[must_use]
    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// More than this many labels in a row read as a wall of buttons.
const ROOM: usize = 2;

/// `menu` names the menu that holds them on a phone, or when they are many.
#[must_use]
pub fn head_actions(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    menu: &'static str,
    actions: Vec<HeadAction>,
) -> Vec<El> {
    if !phone() && actions.len() <= ROOM {
        return actions
            .into_iter()
            .map(|HeadAction { key, label, icon, press }| {
                let mut button = Button::new(label)
                    .variant(ButtonVariant::Neutral)
                    .on_press_tx(move |s: &mut State, tx| press(s, tx));
                if let Some(icon) = icon {
                    button = button.icon(icon);
                }
                button.build(k).key(key)
            })
            .collect();
    }
    if actions.is_empty() {
        return Vec::new();
    }
    let mut list = Menu::new(menu)
        .trigger(more_button(k, format!("{menu}-button"), menu))
        .open(s.ui.is_open(menu))
        .on_close(|s: &mut State| s.ui.open = None);
    for HeadAction { key, label, icon, press } in actions {
        let mut item = MenuItem::new(label).key(key).on_select_tx(move |s: &mut State, tx| {
            s.ui.open = None;
            press(s, tx);
        });
        if let Some(icon) = icon {
            item = item.icon(icon);
        }
        list = list.item(item);
    }
    vec![list.build(k, layer)]
}
