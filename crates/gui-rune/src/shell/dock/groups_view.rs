//! How the groups tab draws its rows.

use rune::{El, col, el, icon, row, spacer, text};
use rune_kit::Kit;

use super::groups::Row;
use super::open_instance::OpenInstance;
use crate::entitydialog::Kind as Entity;
use crate::i18n;
use crate::shell::slice::{self, Context, Target};
use crate::state::State;
use crate::ui::{self, icons};

/// How large a heading draws its group.
const FACE: f32 = 26.0;
/// How large a row draws its world.
const PICTURE: (f32, f32) = (44.0, 32.0);

/// Folds or unfolds one group, and remembers it.
fn toggle_group(s: &mut State, id: &str) {
    let ids = slice::edit(s, |sh| {
        if !sh.collapsed.remove(id) {
            sh.collapsed.insert(id.to_owned());
        }
        sh.collapsed.iter().cloned().collect::<Vec<_>>()
    });
    crate::shell::config::set_list(s, super::prefs::COLLAPSED_GROUPS, &ids);
}

/// A group's own picture, as it is known everywhere else.
fn face(s: &State, k: &Kit, group: &str) -> El {
    let url = slice::read(s, |sh| super::groups_data::icon_of(sh, group));
    crate::ui::group_icon(s, k, &url, FACE)
}

/// A group: its picture and name open it, the arrow at the end folds its instances.
fn header(s: &State, k: &Kit, key: &str, (group, name): (&str, &str), count: usize, open: bool) -> El {
    let (id, title) = (group.to_owned(), name.to_owned());
    let who = row()
        .key(format!("{key}-view"))
        .role("button")
        .label(name.to_owned())
        .help(i18n::t("ui.dock.view_group", "View group"))
        .grow(1.0)
        .w(0.0)
        .h(36.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::Group, &id, &title, tx);
        })
        .child(face(s, k, group))
        .child(text(name.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink().min_w(0.0));
    let line = row().key(key.to_owned()).w_full().pt(4.0).items_center().child(who);
    // A group with nothing open has nothing to fold.
    if count == 0 {
        return line;
    }
    let id = group.to_owned();
    let fold = row()
        .key(format!("{key}-fold"))
        .role("button")
        .label(format!("{name}, {count}"))
        .expanded(open)
        .h(28.0)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press(move |s: &mut State| toggle_group(s, &id))
        .child(text(count.to_string()).font(k.ty.small_medium).color(k.c.text_muted))
        .child(ui::motion::chevron(open, 14.0, k.c.icon_muted));
    line.child(fold)
}

fn picture(s: &State, k: &Kit, url: &str) -> El {
    let base = el().size(PICTURE.0, PICTURE.1).clip_rounded(6.0).fill(k.c.surface_raised);
    match s.ui.images.get(&s.backend, url, PICTURE.0) {
        Some(pixels) => base.pixels_fit(&pixels, rune::SurfaceFit::Fill),
        None => base.center().child(icon(&icons::GLOBE, 14.0).color(k.c.icon_muted)),
    }
}

/// The heading names the group, so a row is about the place: the world, who may
/// enter and how full it is.
fn instance_row(s: &State, k: &Kit, key: String, instance: &OpenInstance) -> El {
    let world = super::groups_data::world_name(s, instance);
    let line = slice::read(s, |sh| super::text::entry(sh, &instance.location));
    let (line, count) = (line.join(" · "), instance.head_count());
    let (id, title) = (instance.world_id.clone(), world.clone());
    let location = instance.location.clone();
    row()
        .key(key)
        .role("button")
        .label(format!("{world}, {line}, {count}"))
        .w_full()
        .h(44.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| {
            crate::shell::inspect(s, Entity::World, &id, &title, tx);
        })
        .on_secondary_press(move |s: &mut State, at, _tx| {
            let target = Target::Instance(location.clone());
            slice::edit(s, |sh| sh.context = Some(Context { target, at }));
        })
        .child(picture(s, k, &instance.picture))
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .child(text(world).font(k.ty.ui_medium).color(k.c.text_base).truncate())
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .children(crate::ui::location_flag(k, &instance.location))
                        .child(text(line).font(k.ty.small).color(k.c.text_muted).truncate().shrink().min_w(0.0))
                        .children(instance.age_gated.then(|| crate::ui::age_mark(k, "instance-age".to_owned()))),
                ),
        )
        .child(text(count).font(k.ty.small).color(if instance.full() { k.c.text_faint } else { k.c.text_muted }))
}

pub(super) fn draw(s: &State, k: &Kit, item: &Row) -> El {
    match item {
        Row::Section { title, .. } => row()
            .key(item.key())
            .w_full()
            .h(30.0)
            .px(8.0)
            .items_center()
            .child(text(title.clone()).font(k.ty.small_medium).color(k.c.text_faint)),
        Row::Collection { name, count, .. } => row()
            .key(item.key())
            .w_full()
            .h(26.0)
            .px(12.0)
            .items_center()
            .child(text(name.clone()).font(k.ty.small).color(k.c.text_muted).truncate())
            .child(spacer())
            .child(text(count.to_string()).font(k.ty.small).color(k.c.text_faint)),
        Row::Header { key, group, name, count, open } => {
            header(s, k, key, (group, name), *count, *open)
        }
        Row::Instance { key, instance } => instance_row(s, k, key.clone(), instance),
        Row::Message(message) => row()
            .key("message")
            .w_full()
            .padding(12.0)
            .justify_center()
            .child(text(message.clone()).font(k.ty.ui).color(k.c.text_muted).wrap()),
    }
}
