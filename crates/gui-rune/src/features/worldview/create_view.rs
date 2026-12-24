//! The new-instance dialog.

use rune::{El, ScrollSpec, col, row, spacer};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Kit, TextArea};
use vrcx_0_application::game::InstanceLaunchMode;

use super::create::{self, change};
use super::create_model::{ACCESS_TYPES, Form, REGIONS};
use super::widgets::{caption, input, note, select, small, tipped};

use crate::i18n;
use crate::state::State;

/// Most languages or vibes one room takes.
const PICKS: usize = 3;

fn word(key: &str) -> String {
    i18n::display(&format!("dialog.new_instance.{key}"))
}

/// The form, for text boxes: they are only drawn while there is one.
fn form(s: &mut State) -> &mut Form {
    s.features.worldview.create.get_or_insert_with(Form::default)
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(draft) = s.features.worldview.create.as_ref() else {
        return;
    };
    let title = if draft.self_invite {
        i18n::display(if s.store.connection.game_running {
            "dialog.world.actions.new_instance_and_open_ingame"
        } else {
            "dialog.world.actions.new_instance_and_self_invite"
        })
    } else {
        word("header")
    };
    let mut body = col().key("world-create-form").w_full().gap(10.0);
    let tabs = [(false, "normal"), (true, "legacy")].into_iter().map(|(legacy, key)| {
        crate::ui::chip(k, &format!("create-{key}"), &word(key), draft.legacy == legacy, move |s, _| {
            form(s).legacy = legacy;
        })
    });
    body = body.child(row().gap(4.0).children(tabs));
    if !draft.ready {
        body = body.child(rune_kit::Spinner::new().build(k));
    } else if draft.legacy {
        body = legacy(s, k, layer, draft, body);
    } else {
        body = normal(s, k, layer, draft, body);
    }
    let scroll = col().key("world-create-scroll").w_full().shrink().min_h(0.0).max_h(crate::ui::DIALOG_BODY).scroll(ScrollSpec::default()).child(body);
    let content = col().w_full().shrink().min_h(0.0).gap(10.0).px(16.0).pb(16.0).child(scroll).child(footer(s, k, draft));
    Dialog::new("world-create", title)
        .open(true)
        .width(480.0)
        .fit()
        .child(content)
        .on_close(create::close)
        .build(k, layer);
}

fn access(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let options = ACCESS_TYPES
        .iter()
        .map(|(value, key)| ((*value).to_owned(), word(&format!("access_type_{key}"))))
        .collect();
    select(s, k, layer, "create-access", &word("access_type"), &draft.access, options, |s, value| {
        change(s, |form| form.access = value.to_owned());
    })
}

fn region(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let options =
        REGIONS.iter().map(|(value, key)| ((*value).to_owned(), word(&format!("region_{key}")))).collect();
    select(s, k, layer, "create-region", &word("region"), &draft.region, options, |s, value| {
        change(s, |form| form.region = value.to_owned());
    })
}

fn group(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let mut block = col().w_full().gap(10.0);
    if draft.groups.is_empty() {
        block = block.child(input(k, "create-group-id", &word("group_id"), &draft.group_id, |s| {
            &mut form(s).group_id
        }));
    } else {
        let mut options: Vec<(String, String)> = draft.groups.clone();
        let chosen = draft.group_id.text.clone();
        if !chosen.is_empty() && options.iter().all(|(id, _)| *id != chosen) {
            options.insert(0, (chosen.clone(), chosen.clone()));
        }
        block = block.child(select(s, k, layer, "create-group", &word("group"), &chosen, options, |s, value| {
            change(s, |form| form.group_id = rune::TextEdit::new(value.to_owned()));
        }));
    }
    let options = ["public", "plus", "members"]
        .iter()
        .map(|value| ((*value).to_owned(), word(&format!("group_access_type_{value}"))))
        .collect();
    block = block.child(select(
        s,
        k,
        layer,
        "create-group-access",
        &word("group_access_type"),
        &draft.group_access,
        options,
        |s, value| change(s, |form| form.group_access = value.to_owned()),
    ));
    block.child(check(k, "create-age-gate", &i18n::display("dialog.world.label.age_gate"), draft.age_gate, |s| {
        change(s, |form| form.age_gate = !form.age_gate);
    }))
}

fn check(k: &Kit, key: &str, label: &str, on: bool, toggle: fn(&mut State)) -> El {
    Checkbox::new(on).label(label.to_owned()).on_toggle(toggle).build(k).key(key.to_owned())
}

/// Chips of which at most `limit` are on.
fn picks(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    name: &str,
    (options, chosen): (Vec<(String, String)>, &[String]),
    limit: usize,
    list: fn(&mut Form) -> &mut Vec<String>,
) -> El {
    let mut chips = row().w_full().gap(4.0).flex_wrap();
    for (value, label) in options {
        let on = chosen.contains(&value);
        let key = format!("{name}-{value}");
        let translated = s.features.worldview.rooms.translated.get(&value).cloned();
        let label = translated.as_ref().map_or(label, |(word, _)| word.clone());
        let chip = crate::ui::chip(k, &key, &label, on, move |s, _| {
            change(s, |form| {
                let list = list(form);
                match list.iter().position(|it| *it == value) {
                    Some(at) => {
                        list.remove(at);
                    }
                                        None if list.len() < limit => list.push(value.clone()),
                    None => {}
                }
            });
        });
        chips = chips.child(match translated {
            Some((_, translation)) => tipped(s, k, layer, &key, chip, &translation),
            None => chip,
        });
    }
    chips
}


/// One of VRChat's categories; the first stands until another is picked.
fn categories(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let options = s.features.worldview.rooms.categories.clone();
    let chosen = options.iter().find(|(id, _)| *id == draft.category).or_else(|| options.first());
    let mut chips = row().w_full().gap(4.0).flex_wrap();
    for (value, label) in &options {
        let key = format!("create-category-{value}");
        let translated = s.features.worldview.rooms.translated.get(value);
        let label = translated.map_or(label, |(word, _)| word);
        let on = chosen.is_some_and(|(id, _)| id == value);
        let value = value.clone();
        let chip = crate::ui::chip(k, &key, label, on, move |s, _| {
            change(s, |form| form.category = value.clone());
        });
        chips = chips.child(match translated {
            Some((_, translation)) => tipped(s, k, layer, &key, chip, translation),
            None => chip,
        });
    }
    chips
}

/// The chosen languages, and a list to add from while there is room.
fn languages(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form) -> El {
    let chosen = draft
        .languages
        .iter()
        .map(|code| (code.clone(), format!("{} ✕", crate::trust::language_display_name(code))))
        .collect();
    let label = i18n::t("ui.worldview.languages_pick", "Languages (up to 3)");
    let chips = picks(s, k, layer, "create-language", (chosen, &draft.languages), PICKS, |form| &mut form.languages);
    let mut block = col().w_full().gap(4.0).child(caption(k, &label)).child(chips);
    if draft.languages.len() < PICKS {
        let add = i18n::t("ui.worldview.add_language", "Add a language");
        let options = std::iter::once((String::new(), "…".to_owned()))
            .chain(crate::trust::fallback_language_options()
            .into_iter()
            .filter(|(code, _)| !draft.languages.contains(code)))
            .collect();
        block = block.child(select(s, k, layer, "create-language-add", &add, "", options, |s, code| {
            if !code.is_empty() {
                change(s, |form| form.languages.push(code.to_owned()));
            }
        }));
    }
    block
}

fn normal(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form, mut body: El) -> El {
    let rooms = &s.features.worldview.rooms;
    body = body.child(access(s, k, layer, draft));
    body = body.child(input(k, "create-name", &word("display_name"), &draft.display_name, |s| {
        &mut form(s).display_name
    }));
    let mut presets = row().w_full().gap(4.0).flex_wrap();
    for (at, preset) in draft.presets.iter().enumerate() {
        let (used, gone) = (preset.clone(), preset.clone());
        presets = presets.child(
            row()
                .gap(2.0)
                .child(small(k, format!("preset-{at}"), preset.clone(), move |s, _| {
                    change(s, |form| form.display_name = rune::TextEdit::new(used.clone()));
                }))
                .child(small(k, format!("preset-remove-{at}"), "✕", move |s, _| {
                    change(s, |form| form.presets.retain(|it| *it != gone));
                })),
        );
    }
    let name = draft.display_name.text.trim();
    if !name.is_empty() && !draft.presets.iter().any(|it| it == name) {
        let label = i18n::t("ui.worldview.save_preset", "Save as preset");
        presets = presets.child(small(k, "preset-add", label, |s, _| change(s, Form::add_preset)));
    }
    body = body.child(presets);
    let count = draft.description.text.chars().count();
    body = body
        .child(caption(k, &format!("{} ({count}/256)", word("description"))))
        .child(
            TextArea::new(&draft.description)
                .label(word("description"))
                .rows(3)
                .on_edit(|s| &mut form(s).description)
                .build(k)
                .key("create-description")
                .w_full(),
        );
    if !rooms.categories.is_empty() {
        body = body.child(caption(k, &word("category"))).child(categories(s, k, layer, draft));
    }

    body = body.child(languages(s, k, layer, draft));
    if !rooms.vibes.is_empty() {
        body = body
            .child(caption(k, &word("vibes")))
            .child(note(k, &word("vibes_hint")))
            .child(picks(s, k, layer, "create-vibe", (rooms.vibes.clone(), &draft.vibes), PICKS, |form| &mut form.vibes));

    }
    body = body.child(region(s, k, layer, draft));
    if draft.access == "group" {
        body = body.child(group(s, k, layer, draft));
        let mut options = vec![(String::new(), word("minimum_avatar_performance_none"))];
        for value in ["Poor", "Medium", "Good"] {
            let key = format!("minimum_avatar_performance_{}", value.to_lowercase());
            options.push((value.to_owned(), word(&key)));
        }
        let label = word("minimum_avatar_performance");
        body = body.child(select(s, k, layer, "create-performance", &label, &draft.performance, options, |s, value| {
            change(s, |form| form.performance = value.to_owned());
        }));
        if draft.group_access == "members" {
            body = body.child(input(k, "create-roles", &i18n::display("dialog.world.label.role_ids"), &draft.role_ids, |s| {
                &mut form(s).role_ids
            }));
        }
        let queue = i18n::display("dialog.world.label.queue_enabled");
        body = body.child(check(k, "create-queue", &queue, draft.queue, |s| {
            change(s, |form| form.queue = !form.queue);
        }));
    }
    body
}

/// The location the legacy tab shows, and whose it is.
fn built(s: &State, draft: &Form) -> String {
    draft.legacy_location(&s.features.worldview.id, s.store.me())
}

fn legacy(s: &State, k: &Kit, layer: &mut Vec<El>, draft: &Form, mut body: El) -> El {
    body = body.child(access(s, k, layer, draft)).child(region(s, k, layer, draft));
    body = body.child(input(k, "create-instance-name", &word("instance_id"), &draft.instance_name, |s| {
        &mut form(s).instance_name
    }));
    if !matches!(draft.access.as_str(), "public" | "group") {
        let label = i18n::display("dialog.world.label.user_id");
        body = body.child(input(k, "create-user-id", &label, &draft.user_id, |s| &mut form(s).user_id));
    }
    if draft.access == "group" {
        body = body.child(group(s, k, layer, draft));
    }
    if matches!(draft.access.as_str(), "invite" | "friends") {
        let label = i18n::display("dialog.world.label.strict");
        body = body.child(check(k, "create-strict", &label, draft.strict, |s| {
            change(s, |form| form.strict = !form.strict);
        }));
    }
    let location = built(s, draft);
    let url = legacy_url(&location);
    body.child(caption(k, &i18n::display("dialog.world.label.location")))
        .child(note(k, &location))
        .child(caption(k, &word("url")))
        .child(note(k, &url))
        .child(small(k, "create-copy-url", i18n::display("dialog.world.info.copy_url"), move |s, tx| {
            super::actions::copy(s, tx, &url, "dialog.world.success.instance_url_copied");
        }))
}

fn legacy_url(location: &str) -> String {
    let parsed = crate::location::parse_location(location);
    crate::vrchatweburls::launch_url(crate::vrchatweburls::LaunchUrl {
        world_id: &parsed.world_id,
        instance_id: &parsed.instance_id,
        short_name: &parsed.short_name,
    })
}

fn footer(s: &State, k: &Kit, draft: &Form) -> El {
    let mut bar = row().w_full().gap(6.0).items_center().flex_wrap();
    if !draft.legacy {
        bar = bar.child(small(k, "create-reset", word("reset_defaults"), |s, _| {
            let me = s.store.me().to_owned();
            change(s, |form| form.reset(&me));
        }));
    }
    bar = bar.child(spacer()).child(
        Button::new(i18n::display("common.actions.cancel"))
            .variant(ButtonVariant::Neutral)
            .on_press(create::close)
            .build(k)
            .key("create-cancel"),
    );
    if !draft.legacy {
        let label = word(if draft.self_invite { "create_and_invite" } else { "create_instance" });
        return bar.child(
            Button::new(label)
                .variant(ButtonVariant::Contrast)
                .disabled(!draft.ready || draft.submitting)
                .on_press_tx(create::submit)
                .build(k)
                .key("create-submit"),
        );
    }
    let location = built(s, draft);
    let act = |key: &str, label: String, run: fn(&mut State, &str, &mut rune::Tx)| {
        let target = location.clone();
        Button::new(label)
            .variant(ButtonVariant::Neutral)
            .on_press_tx(move |s: &mut State, tx| run(s, &target, tx))
            .build(k)
            .key(key.to_owned())
    };
    bar = bar.child(act("create-self-invite", i18n::display("dialog.world.label.self_invite"), |s, at, _| {
        create::legacy(s, at, InstanceLaunchMode::SelfInviteOnly);
    }));
    // A friends or invite room in someone else's name is theirs to invite to.
    let owner = draft.user_id.text.trim();
    let theirs = matches!(draft.access.as_str(), "friends" | "invite") && !owner.is_empty() && owner != s.store.me();
    if !theirs {
        bar = bar.child(act("create-invite", i18n::display("dialog.world.action.invite"), |s, at, tx| {
            create::remember(s);
            crate::features::invites::invite_to_instance(s, at, Vec::new(), tx);
        }));
    }
    if s.store.connection.game_running {
        bar = bar.child(act("create-open", i18n::display("dialog.world.action.open_in_game"), |s, at, _| {
            create::legacy(s, at, InstanceLaunchMode::OpenOnly);
        }));
    }
    bar.child(act("create-launch", i18n::display("dialog.world.action.launch"), |s, at, tx| {
        create::remember(s);
        create::close(s);
        crate::features::invites::launch(s, at, tx);
    }))
}
