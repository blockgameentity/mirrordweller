//! The note export dialog: what differs, what is left out and how far a run is.

use std::borrow::Cow;

use rune::{El, TextEdit, Tx, col, el, row, spacer, text};
use rune_kit::{ButtonVariant, IconButton, Kit, Progress, TextArea};

use super::frame::{Frame, button_if, note, warning, words};
use super::notes::{self, LIMIT, Row};
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::{Friend, Load};
use crate::ui::{self, icons};

const ROW: f32 = 150.0;
const WARN: usize = 230;

fn edit_of<'a>(s: &'a mut State, id: &str) -> &'a mut TextEdit {
    let data = &mut s.features.tooldialogs.notes;
    match data.rows.iter().position(|row| row.id == id) {
        Some(index) => &mut data.rows[index].memo,
        // The row left the list while its field still had the keyboard.
        None => &mut data.spare,
    }
}

fn row_view(s: &State, k: &Kit, item: &Row) -> El {
    let data = &s.features.tooldialogs.notes;
    let skipped = data.skipped.contains(&item.id);
    let friend = s.store.roster.friends.get(&item.id).cloned().unwrap_or_else(|| Friend {
        id: item.id.clone(),
        name: item.name.clone(),
        icon_url: item.icon.clone(),
        ..Friend::default()
    });
    let length = item.memo.text.chars().count();
    let color = if length >= LIMIT {
        k.c.danger.fg
    } else if length >= WARN {
        k.c.warning.fg
    } else {
        k.c.text_faint
    };
    let skip_label = words(if skipped {
        "dialog.note_export.include"
    } else {
        "table.import.skip_export"
    });
    let toggle = item.id.clone();
    let mut skip = IconButton::new(if skipped { &icons::ROTATE_CCW } else { &icons::X })
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .label(skip_label.clone())
        .help(skip_label)
        .disabled(data.running)
        .on_press(move |s: &mut State| {
            let set = &mut s.features.tooldialogs.notes.skipped;
            if !set.remove(&toggle) {
                set.insert(toggle.clone());
            }
        })
        .build(k)
        .key(format!("note-skip:{}", item.id));
    if skipped {
        skip = skip.color(k.c.text_accent);
    }
    let (open, title) = (item.id.clone(), item.name.clone());
    let mut name = text(item.name.clone())
        .key(format!("note-name:{}", item.id))
        .font(k.ty.ui_medium)
        .color(if skipped { k.c.text_faint } else { k.c.text_base });
    if !data.running {
        name = name.role("button").on_press_tx(move |s: &mut State, tx: &mut Tx| {
            super::close(s);
            crate::shell::inspect(s, Kind::User, &open, &title, tx);
        });
    }
    let current = item.current.trim();
    let before = if current.is_empty() {
        String::new()
    } else {
        crate::i18n::labelled(words("dialog.note_export.current_note"), current.replace('\n', " "))
    };
    let id = item.id.clone();
    let field = TextArea::new(&item.memo)
        .label(item.name.clone())
        .rows(2)
        .width(None)
        .disabled(data.running || skipped)
        .on_edit(move |s: &mut State| edit_of(s, &id))
        .on_change({
            let id = item.id.clone();
            move |s: &mut State, _tx: &mut Tx| {
                let edit = edit_of(s, &id);
                let tidy = notes::tidy(&edit.text);
                if tidy != edit.text {
                    *edit = TextEdit::new(tidy);
                }
            }
        })
        .build(k)
        .key(format!("note-memo:{}", item.id));

    row()
        .w_full()
        .h(ROW)
        .px(4.0)
        .py(6.0)
        .gap(10.0)
        .items_start()
        .child({
            let shown = item.id.clone();
            el().key(format!("note-face:{}", item.id))
                .role("button")
                .child(ui::avatar(s, k, &friend, 36.0))
                .on_press(move |s: &mut State| {
                    s.features.tooldialogs.notes.picture = Some(shown.clone());
                })
        })
        .child(
            col()
                .grow(1.0)
                .shrink()
                .w(0.0)
                .gap(3.0)
                .child(row().w_full().gap(6.0).items_center().child(name).child(spacer()).child(skip))
                .child(field)
                .child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(text(before.clone()).font(k.ty.small).color(k.c.text_muted).truncate().help(before).grow(1.0).w(0.0))
                        .child(text(format!("{length}/{LIMIT}")).font(k.ty.small).color(color)),
                ),
        )
}

fn list(s: &State, k: &Kit) -> El {
    let data = &s.features.tooldialogs.notes;
    let count = data.rows.len();
    let body = match &data.load {
        Load::Failed(error) => warning(k, error.clone()),
        Load::Ready if count > 0 => ui::rows(
            "note-rows",
            count,
            ROW,
            |s, index| {
                let rows = &s.features.tooldialogs.notes.rows;
                Cow::Borrowed(rows.get(index).map_or("", |row| row.id.as_str()))
            },
            {
                move |s: &State, index| {
                    let k = crate::ui::kit(s);
                    s.features
                        .tooldialogs
                        .notes
                        .rows
                        .get(index)
                        .map_or_else(el, |item| row_view(s, &k, item))
                }
            },
        ),
        Load::Ready => ui::empty(
            k,
            &icons::INBOX,
            &words("dialog.note_export.no_local_note_differences"),
            "",
            None,
        ),
        _ => return super::frame::waiting(k, 340.0),
    };
    // As many as the window has room for beside the words above and the buttons below.
    let room = (crate::shell::window_height(s) - 480.0).clamp(300.0, 750.0);
    let room = if count > 0 { room.min(ROW * count as f32) } else { 340.0 };
    el().key("note-list").w_full().h(room).shrink().min_h(60.0).child(body)
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.notes;
    let included = data.rows.iter().filter(|row| !data.skipped.contains(&row.id)).count();
    let busy = data.running || data.load == Load::Loading;

    let limits = (3..=8).map(|n| {
        let line = words(&format!("dialog.note_export.description{n}"));
        note(k, format!("\u{2022} {}", line.trim_start_matches(['-', '\u{2022}', ' '])))
    });
    let limits = col()
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .radius(8.0)
        .border(1.0, k.c.border_muted)
        .child(note(k, words("dialog.note_export.description2")))
        .children(limits);

    let mut export = words("dialog.note_export.export");
    if included > 0 {
        export = format!("{export} ({included})");
    }
    let mut body = vec![limits];
    let mut footer = Vec::new();
    if data.running {
        let fraction = data.done as f32 / data.total.max(1) as f32;
        body.push(
            row()
                .key("note-progress")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(el().grow(1.0).child(Progress::new(Some(fraction)).build(k).w_full()))
                .child(note_count(k, format!("{}/{}", data.done, data.total))),
        );
        footer.push(super::frame::button(
            k,
            "note-cancel",
            &words("dialog.note_export.cancel"),
            ButtonVariant::Neutral,
            notes::cancel,
        ));
    } else {
        footer.push(button_if(
            k,
            "note-refresh",
            &words("dialog.note_export.refresh"),
            ButtonVariant::Neutral,
            !busy,
            |s, _tx| notes::refresh(s),
        ));
        if !data.rows.is_empty() {
            footer.push(button_if(
                k,
                "note-export",
                &export,
                ButtonVariant::Contrast,
                !busy && included > 0,
                notes::start,
            ));
        }
    }
    if !data.error.is_empty() {
        body.push(
            row()
                .key("note-errors")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(warning(k, data.error.clone()).grow(1.0).shrink().w(0.0))
                .child(super::frame::button(
                    k,
                    "note-clear-errors",
                    &words("dialog.note_export.clear_errors"),
                    ButtonVariant::Neutral,
                    |s, _tx| s.features.tooldialogs.notes.error.clear(),
                )),
        );
    }
    body.push(list(s, k));
    Frame {
        key: "export-notes",
        title: words("dialog.note_export.header"),
        detail: Some(words("dialog.note_export.description1")),
        width: 720.0,
        body,
        footer,
    }
    .build(k, layer);
    super::notes_picture::dialog(s, k, layer);
}

fn note_count(k: &Kit, value: String) -> El {
    text(value).font(k.ty.small).color(k.c.text_muted)
}
