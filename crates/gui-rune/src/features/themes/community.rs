//! Installing, updating, enabling and removing community themes, and the
//! user's own override.

use rune::Tx;
use vrcx_0_application::profile::CommunityThemeConfigureInput as Input;

use super::wire::{self, Community};
use super::{background, derive, load};
use crate::i18n;
use crate::state::State;
use crate::ui::Confirm;

/// One change to the community themes; `then` runs once it is applied.
fn configure(
    s: &mut State,
    input: Input,
    then: impl FnOnce(&mut State, &mut Tx) + Send + 'static,
) {
    s.features.themes.busy = true;
    s.backend.call(
        "app__community_theme_configure",
        move |host| async move {
            let projection =
                host.configure_community_theme(input).await.map_err(|e| e.to_string())?;
            wire::read::<Community>(projection)
        },
        move |s, result, tx| {
            s.features.themes.busy = false;
            match result {
                Ok(projection) => {
                    load::apply_community(s, projection);
                    s.ui.tray.revision += 1;
                    then(s, tx);
                }
                Err(error) => {
                    s.features.themes.error = Some(error.clone());
                    s.ui.toasts.error(error);
                }
            }
        },
    );
}

fn said(s: &mut State, key: &str) {
    s.ui.toasts.success(i18n::display(key));
}

pub fn install(s: &mut State, id: &str) {
    let theme_id = id.to_owned();
    background::stop_for_community(s);
    configure(s, Input::Install { theme_id: theme_id.clone() }, move |s, _tx| {
        said(s, "view.community_themes.toast.theme_enabled");
        s.backend.call(
            "app__community_theme_install_report",
            move |host| async move {
                let reported = host.report_community_theme_install(&theme_id).await;
                Ok::<_, String>((theme_id, reported))
            },
            |s, result, _tx| {
                if let Ok((id, true)) = result {
                    *s.features.themes.downloads.entry(id).or_default() += 1;
                }
            },
        );
    });
}

pub fn update(s: &mut State, id: &str) {
    let theme_id = id.to_owned();
    configure(s, Input::Update { theme_id: theme_id.clone() }, move |s, _tx| {
        let version = s.features.themes.community.as_ref().and_then(|c| {
            c.installed_themes.iter().find(|t| t.theme_id == theme_id).map(|t| t.version.clone())
        });
        s.ui.toasts.success(i18n::display_with(
            "view.community_themes.toast.theme_updated",
            &[("version", &version.unwrap_or_default())],
        ));
    });
}

pub fn enable(s: &mut State, id: Option<String>) {
    background::stop_for_community(s);
    configure(s, Input::Enable { theme_id: id }, |s, _tx| {
        said(s, "view.community_themes.toast.theme_enabled");
    });
}

pub fn disable(s: &mut State) {
    configure(s, Input::Disable, |s, _tx| said(s, "view.community_themes.toast.theme_disabled"));
}

/// Turns the theme off without a word, for switching the source.
pub fn disable_quietly(s: &mut State) {
    if derive::community_enabled(&s.features.themes) {
        configure(s, Input::Disable, |_, _| {});
    }
}

pub fn delete(s: &mut State, id: String) {
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.community_themes.confirm.delete_theme_title"),
            i18n::display("view.community_themes.confirm.delete_theme_description"),
            i18n::display("common.actions.delete"),
            move |s: &mut State, _tx| {
                configure(s, Input::Delete { theme_id: Some(id.clone()) }, |s, _tx| {
                    said(s, "view.community_themes.toast.theme_deleted");
                });
            },
        )
        .danger(),
    );
}

pub fn save_override(s: &mut State) {
    let css_text = s.features.themes.css.text.clone();
    s.features.themes.css_dirty = false;
    configure(s, Input::SetOverride { css_text }, |s, _tx| {
        said(s, "view.community_themes.toast.override_saved");
    });
}

pub fn disable_override(s: &mut State) {
    configure(s, Input::DisableOverride, |s, _tx| {
        said(s, "view.community_themes.toast.override_disabled");
    });
}

pub fn clear_override(s: &mut State) {
    s.ui.confirm = Some(
        Confirm::new(
            i18n::display("view.community_themes.confirm.clear_override_title"),
            i18n::display("view.community_themes.confirm.clear_override_description"),
            i18n::display("common.actions.clear"),
            |s: &mut State, _tx| {
                s.features.themes.css = rune::TextEdit::default();
                s.features.themes.css_dirty = false;
                configure(s, Input::SetOverride { css_text: String::new() }, |s, _tx| {
                    said(s, "view.community_themes.toast.override_cleared");
                });
            },
        )
        .danger(),
    );
}
