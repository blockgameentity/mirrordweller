//! The sidebar's right-click menu.

use rune::{El, PointerPress};
use rune_kit::{Kit, Menu, MenuItem};

use super::layout::DASHBOARD_PREFIX;
use super::{activate, current, customize, save};
use crate::i18n;
use crate::shell::dock::self_menu::close;
use crate::state::State;
use crate::ui::icons;

/// The right-click menu of the sidebar, on a pin or on empty space.
pub fn context_menu(s: &State, k: &Kit, layer: &mut Vec<El>, key: &str, at: PointerPress) {
    let (layout, _) = current(s);
    let pinned = layout.keys().contains(key);
    let unseen_any = s.notification_unseen > 0 || !s.notified_keys.is_empty();
    let key = key.to_owned();
    crate::shell::dock::self_menu::at("shell-nav-menu", at, k, layer, |mut menu: Menu| {
        menu = menu.item(
            MenuItem::new(i18n::display("nav_menu.mark_all_read"))
                .icon(&icons::CHECK_CHECK)
                .disabled(!unseen_any)
                .on_select_tx(|s: &mut State, tx| {
                    close(s);
                    crate::shell::topbar::mark_all_read(s, tx);
                }),
        );
        if key.starts_with(DASHBOARD_PREFIX) {
            let target = key.clone();
            menu = menu.item(
                MenuItem::new(i18n::display("nav_menu.edit_dashboard"))
                    .icon(&icons::PENCIL)
                    .on_select_tx(move |s: &mut State, tx| {
                        close(s);
                        activate(s, &target, tx);
                        crate::features::dashboard::edit(s);
                    }),
            );
        }
        if pinned {
            let target = key.clone();
            menu = menu.item(
                MenuItem::new(i18n::display("nav_menu.custom_nav.unpin_from_nav"))
                    .icon(&icons::PIN_OFF)
                    .on_select(move |s: &mut State| {
                        close(s);
                        let (mut layout, _) = current(s);
                        layout.hide(&target);
                        save(s, &layout);
                        s.ui.toasts.success(i18n::display("nav_menu.custom_nav.unpinned"));
                    }),
            );
        }
        menu.separator().item(
            MenuItem::new(i18n::display("nav_menu.custom_nav.header"))
                .icon(&icons::SLIDERS_HORIZONTAL)
                .on_select(|s: &mut State| {
                    close(s);
                    customize::open(s);
                }),
        )
    });
}
