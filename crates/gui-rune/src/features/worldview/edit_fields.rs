//! The author's three forms: details, warnings and settings, video domains.

use rune::{El, TextEdit, col, row};
use rune_kit::{Checkbox, Kit, TextArea, TextInput};

use super::edit::Open;
use super::owner_model::{
    AVATAR_SCALING, CONTENT_OPTIONS, DEBUG, DEFAULT_CONTENT, Details, FOCUS_VIEW, THIRD_PERSON, Tags,
};
use super::widgets::{caption, input, note, small};
use crate::i18n;
use crate::state::State;

// What each text box writes to. A box is only drawn while its dialog is open.
macro_rules! field {
    ($name:ident, $variant:ident($draft:ident) => $path:expr) => {
        fn $name(s: &mut State) -> &mut TextEdit {
            let forms = &mut s.features.worldview.forms;
            match forms.open.as_mut() {
                Some(Open::$variant($draft)) => $path,
                _ => &mut forms.spare,
            }
        }
    };
}
field!(name_box, Details(draft) => &mut draft.name);
field!(description_box, Details(draft) => &mut draft.description);
field!(capacity_box, Details(draft) => &mut draft.capacity);
field!(recommended_box, Details(draft) => &mut draft.recommended);
field!(youtube_box, Details(draft) => &mut draft.youtube);
field!(author_box, Tags(draft) => &mut draft.author);
field!(content_box, Tags(draft) => &mut draft.content);

fn domain_box<const AT: usize>(s: &mut State) -> &mut TextEdit {
    let forms = &mut s.features.worldview.forms;
    match forms.open.as_mut() {
        Some(Open::Domains(list)) if AT < list.len() => &mut list[AT],
        _ => &mut forms.spare,
    }
}

/// Text boxes take plain functions, so the list has this many places.
/// A text box takes a plain function, so there is one per row: far more rows than an
/// author would type.
macro_rules! boxes {
    ($($row:literal)*) => { boxes!(@ [$($row)*] [0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15]) };
    (@ [$($row:literal)*] $cols:tt) => { boxes!(@rows [] [$($row)*] $cols) };
    (@rows [$($done:expr,)*] [$row:literal $($rest:literal)*] [$($col:literal)*]) => {
        boxes!(@rows [$($done,)* $(domain_box::<{ $row * 16 + $col }> as TextBox,)*] [$($rest)*] [$($col)*])
    };
    (@rows [$($done:expr,)*] [] $cols:tt) => { [$($done),*] };
}
type TextBox = fn(&mut State) -> &mut TextEdit;
const DOMAINS: [TextBox; 128] = boxes!(0 1 2 3 4 5 6 7);

pub fn details(k: &Kit, draft: &Details) -> El {
    col()
        .key("world-edit-details")
        .w_full()
        .gap(8.0)
        .child(input(k, "edit-name", &i18n::display("dialog.world.info.name"), &draft.name, name_box))
        .child(caption(k, &i18n::display("dialog.world.info.description")))
        .child(
            TextArea::new(&draft.description)
                .label(i18n::display("dialog.world.info.description"))
                .rows(4)
                .on_edit(description_box)
                .build(k)
                .key("edit-description")
                .w_full(),
        )
        .child(input(k, "edit-capacity", &i18n::display("dialog.world.info.capacity"), &draft.capacity, capacity_box))
        .child(input(
            k,
            "edit-recommended",
            &i18n::display("dialog.world.label.recommended_capacity"),
            &draft.recommended,
            recommended_box,
        ))
        .child(input(
            k,
            "edit-youtube",
            &i18n::display("dialog.world.label.youtube_preview"),
            &draft.youtube,
            youtube_box,
        ))
}

/// Changes the tags draft.
fn with_tags(s: &mut State, change: impl FnOnce(&mut Tags)) {
    if let Some(Open::Tags(draft)) = s.features.worldview.forms.open.as_mut() {
        change(draft);
    }
}

/// A box for a tag; `inverted` boxes are ticked while the tag is absent.
fn tag_box(k: &Kit, draft: &Tags, tag: &'static str, label: &str, inverted: bool) -> El {
    Checkbox::new(draft.has(tag) != inverted)
        .label(label.to_owned())
        .on_toggle(move |s: &mut State| with_tags(s, |draft| draft.toggle(tag)))
        .build(k)
        .key(format!("tag-{tag}"))
}

pub fn tags(k: &Kit, draft: &Tags) -> El {
    let action = |key: &str| i18n::display(&format!("dialog.world.action.{key}"));
    let mut body = col()
        .key("world-edit-tags")
        .w_full()
        .gap(6.0)
        .child(tag_box(k, draft, AVATAR_SCALING, &action("enable_avatar_scaling"), true))
        .child(tag_box(k, draft, FOCUS_VIEW, &action("enable_focus_view"), true))
        .child(tag_box(k, draft, THIRD_PERSON, &action("enable_third_person_view"), true))
        .child(
            Checkbox::new(draft.props_move_players)
                .label(action("allow_props_to_modify_player_movement"))
                .on_toggle(|s: &mut State| with_tags(s, |d| d.props_move_players = !d.props_move_players))
                .build(k)
                .key("tag-player-movement"),
        )
        .child(tag_box(k, draft, DEBUG, &action("enable_debugging"), false))
        .child(input(k, "edit-author-tags", &i18n::display("dialog.world.label.author_tags"), &draft.author, author_box))
        .child(caption(k, &i18n::display("dialog.world.label.content_tags")));
    for tag in CONTENT_OPTIONS {
        body = body.child(tag_box(k, draft, tag, &super::model::content_label(tag), false));
    }
    body = body
        .child(input(
            k,
            "edit-content",
            &i18n::display("dialog.world.label.raw_content_tags"),
            &draft.content,
            content_box,
        ))
        .child(caption(k, &i18n::display("dialog.world.label.default_content_settings")));
    for (tag, key) in DEFAULT_CONTENT {
        body = body.child(tag_box(k, draft, tag, &i18n::display(key), true));
    }
    body
}

pub fn domains(k: &Kit, list: &[TextEdit]) -> El {
    let label = i18n::display("dialog.world.label.allowed_domain");
    let mut body = col().key("world-edit-domains").w_full().gap(6.0);
    for (at, edit) in list.iter().take(DOMAINS.len()).enumerate() {
        body = body.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    TextInput::new(edit)
                        .label(label.clone())
                        .on_edit(DOMAINS[at])
                        .build(k)
                        .key(format!("domain-{at}"))
                        .grow(1.0),
                )
                .child(small(k, format!("domain-remove-{at}"), i18n::display("common.actions.remove"), move |s, _| {
                    if let Some(Open::Domains(list)) = s.features.worldview.forms.open.as_mut() {
                        if at < list.len() {
                            list.remove(at);
                        }
                    }
                })),
        );
    }
    // More than there are boxes for are kept as they are.
    for edit in list.iter().skip(DOMAINS.len()) {
        body = body.child(note(k, &edit.text));
    }
    if list.len() < DOMAINS.len() {
        body = body.child(small(k, "domain-add", i18n::display("dialog.world.action.add_domain"), |s, _| {
            if let Some(Open::Domains(list)) = s.features.worldview.forms.open.as_mut() {
                list.push(TextEdit::default());
            }
        }));
    }
    body
}

