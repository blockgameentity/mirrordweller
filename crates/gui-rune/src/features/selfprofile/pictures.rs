//! The profile icon and the banner: a file from the gallery, the avatar's
//! picture, or for the banner a solid colour.

use rune::{El, col, row, text};
use rune_kit::{Button, ButtonVariant, ColorPicker, Hsv, Kit};
use serde_json::{Value, json};

use super::model::{self, Chosen, MediaField};
use super::state::Listing;
use super::widgets::{self, Shape, Tile};
use super::{editor, host};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::vrchatendpoint::convert_file_url_to_image_url;

const ICON: Shape = Shape { phone: (4, 74.0), wide: (6, 82.0) };
const BANNER: Shape = Shape { phone: (2, 86.0), wide: (4, 72.0) };
/// How wide a picture is asked for.
const PIXELS: f32 = 160.0;

fn listing(s: &mut State, field: MediaField) -> &mut Listing {
    let editor = &mut s.features.selfprofile.editor;
    match field {
        MediaField::Icon => &mut editor.icons,
        MediaField::Banner => &mut editor.banners,
    }
}

fn fetch_one(s: &mut State, field: MediaField) {
    if matches!(listing(s, field).load, Load::Loading | Load::Ready) {
        return;
    }
    listing(s, field).load = Load::Loading;
    let tag = if field == MediaField::Icon { "icon" } else { "gallery" };
    host::load(
        s,
        "app__vrchat_media_files_get",
        move |host| async move {
            let params = host::input(json!({ "n": 100, "tag": tag }))?;
            host::body(host.vrchat_remote().media_files(params).await)
        },
        move |s, result: Result<Value, String>, _tx| {
            let into = listing(s, field);
            match result {
                Ok(files) => {
                    into.rows = files.as_array().cloned().unwrap_or_default();
                    into.rows.reverse();
                    into.load = Load::Ready;
                }
                Err(error) => into.load = Load::Failed(error),
            }
        },
    );
}

pub(super) fn fetch(s: &mut State) {
    fetch_one(s, MediaField::Icon);
    fetch_one(s, MediaField::Banner);
}

fn done(field: MediaField) -> String {
    i18n::display(match field {
        MediaField::Icon => "message.gallery.profile_icon_changed",
        MediaField::Banner => "message.gallery.profile_pic_changed",
    })
}

fn apply(s: &mut State, field: MediaField, file_id: &str) {
    let endpoint = s.store.session.as_ref().map(|session| session.endpoint.clone());
    let update = model::media_update(field, &endpoint.unwrap_or_default(), file_id);
    host::change_profile(s, update, done(field), "view.tools.toast.failed_to_update_profile_media");
}

fn apply_color(s: &mut State) {
    let hex = s.features.selfprofile.editor.banner_color.value().hex();
    host::change_profile(
        s,
        model::color_update(&hex),
        done(MediaField::Banner),
        "view.tools.toast.failed_to_update_profile_media",
    );
}

fn color_editor(s: &State, k: &Kit, current: &str) -> El {
    let me = &s.features.selfprofile;
    let color = &me.editor.banner_color;
    let picker = ColorPicker::new(color.value())
        .label(i18n::display("dialog.user.profile_edit.solid_color"))
        .size(220.0, 100.0)
        .on_change(|s: &mut State, hsv: Hsv, _tx| {
            s.features.selfprofile.editor.banner_color.hsv = Some(hsv);
        })
        .hex_field(&color.hex, |s: &mut State| &mut s.features.selfprofile.editor.banner_color.hex)
        .build(k)
        .key("banner-color");
    let apply = Button::new(i18n::display("dialog.user.profile_edit.apply_color"))
        .variant(ButtonVariant::Contrast)
        .disabled(me.busy || color.value().hex().eq_ignore_ascii_case(current))
        .on_press(apply_color)
        .build(k)
        .key("banner-color-apply");
    row().w_full().gap(12.0).items_end().flex_wrap().child(picker).child(apply)
}

fn tiles(s: &State, k: &Kit, user: &Value, field: MediaField) -> El {
    let me = &s.features.selfprofile;
    let chosen = Chosen::of(user, field);
    let banner = field == MediaField::Banner;
    let shape = if banner { BANNER } else { ICON };
    let size = shape.height();
    let plus = model::is_vrc_plus(user);
    let listing = if banner { &me.editor.banners } else { &me.editor.icons };

    let avatar_url = model::text(
        user,
        if banner { "currentAvatarImageUrl" } else { "currentAvatarThumbnailImageUrl" },
    );
    let endpoint = s.store.session.as_ref().map(|session| session.endpoint.as_str());
    let avatar_url = convert_file_url_to_image_url(Some(avatar_url), "512", endpoint);
    let mut avatar = Tile::new(
        format!("avatar-{field:?}"),
        i18n::display("dialog.user.profile_edit.avatar_image"),
        size,
    );
    avatar.caption = true;
    avatar.pixels = s.ui.images.get(&s.backend, &avatar_url, PIXELS);
    avatar.current = chosen.is_avatar();
    let mut all = vec![avatar.build(k, move |s, _tx| apply(s, field, ""))];

    if banner {
        let mut tile = Tile::new(
            "solid-color",
            i18n::display("dialog.user.profile_edit.solid_color"),
            size,
        );
        tile.caption = true;
        let color = me.editor.banner_color.value().to_color();
        tile.swatch = Some([color, color]);
        all.push(tile.build(k, |s, _tx| {
            let editor = &mut s.features.selfprofile.editor;
            editor.banner_editor = !editor.banner_editor;
        }));
    }

    let mut locked_any = false;
    for file in &listing.rows {
        let id = model::text(file, "id").to_owned();
        let locked = !plus && !model::usable_without_vrc_plus(field, file);
        locked_any |= locked;
        let label = i18n::display(if locked {
            "dialog.inventory.requires_vrc_plus"
        } else if banner {
            "dialog.gallery_icons.use_banner"
        } else {
            "dialog.gallery_icons.use_profile_icon"
        });
        let mut tile = Tile::new(format!("file-{field:?}-{id}"), label, size);
        tile.pixels = s.ui.images.get(&s.backend, model::file_url(file), PIXELS);
        tile.current = chosen.file_id == id;
        tile.locked = locked;
        all.push(tile.build(k, move |s, _tx| apply(s, field, &id)));
    }

    let mut body = col().w_full().gap(8.0);
    if locked_any {
        body = body.child(widgets::note(k, &i18n::display("dialog.inventory.requires_vrc_plus")));
    }
    if banner && me.editor.banner_editor {
        body = body.child(color_editor(s, k, &chosen.color));
    }
    body = body.child(widgets::grid(shape, all));
    body = match &listing.load {
        Load::Ready if listing.rows.is_empty() => body.child(widgets::note(
            k,
            &i18n::display("dialog.user.profile_media.empty_description"),
        )),
        Load::Ready => body,
        load => body.child(editor::waiting(k, load, move |s, _| fetch_one(s, field))),
    };
    let title = i18n::display(if banner {
        "dialog.user.profile_media.banner"
    } else {
        "dialog.user.profile_media.profile_icon"
    });
    let count = text(listing.rows.len().to_string()).font(k.ty.small).color(k.c.text_faint);
    widgets::block(k, &title, Some(count), body)
}

pub(super) fn view(s: &State, k: &Kit) -> El {
    let user = host::me(s);
    col()
        .w_full()
        .gap(16.0)
        .child(tiles(s, k, &user, MediaField::Icon))
        .child(tiles(s, k, &user, MediaField::Banner))
}
