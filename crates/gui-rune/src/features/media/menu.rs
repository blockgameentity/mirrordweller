//! Menus: the right click on a picture, the viewer's "More", and where a
//! picture was taken.

use rune::{El, PointerPress, el, row};
use rune_kit::{
    Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem,
    context_menu,
};

use super::state::Meta;
use super::{actions, print, print_view, share_view, viewer};
use crate::i18n::{self, display};
use crate::state::State;
use crate::ui::icons;

/// The picture that was right-clicked.
#[derive(Debug, Clone)]
pub struct Open {
    pub path: String,
    pub at: PointerPress,
}

fn item(label: String, act: impl Fn(&mut State, &mut rune::Tx) + 'static) -> MenuItem {
    MenuItem::new(label).on_select_tx(move |s: &mut State, tx| {
        s.features.media.menu = None;
        s.ui.open = None;
        act(s, tx);
    })
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(open) = &s.features.media.menu else { return };
    if s.route != crate::state::Route::ScreenshotMetadata {
        return;
    }
    let path = open.path.clone();
    let favorite = s.features.media.library.favorites.paths.contains(&path);
    let p = || path.clone();
    let (show, select, star, copy, printed, copy_print, folder, share, export, delete) =
        (p(), p(), p(), p(), p(), p(), p(), p(), p(), p());
    let menu = context_menu("media-menu", el().size(0.0, 0.0), Some(open.at))
        .on_close(|s: &mut State| s.features.media.menu = None)
        .item(item(display("common.actions.open"), move |s, tx| viewer::open(s, &show, tx)).icon(&icons::MAXIMIZE2))
        .item(item(display("common.actions.select"), move |s, _| {
            super::grid::toggle(s, &select, false);
        }).icon(&icons::CHECK))
        .item(item(
            display(if favorite {
                "dialog.screenshot_metadata.unfavorite"
            } else {
                "dialog.screenshot_metadata.favorite"
            }),
            move |s, _| actions::set_favorite(s, &star, !favorite),
        ).icon(if favorite { &icons::STAR_OFF } else { &icons::STAR }))
        .separator()
        .item(item(display("dialog.screenshot_metadata.copy_image"), move |s, _| {
            actions::copy_image(s, &copy);
        }).icon(&icons::COPY))
        .item(item(i18n::t("ui.media.print", "Print\u{2026}"), move |s, _| {
            print_view::open(s, vec![printed.clone()]);
        }).icon(&icons::RECEIPT))
        .item(item(i18n::t("ui.media.copy_print", "Copy as print"), move |s, _| {
            print::copy(s, &copy_print);
        }).icon(&icons::COPY))
        .item(item(i18n::t("ui.media.send", "Send\u{2026}"), move |s, _| {
            share_view::open(s, vec![share.clone()], None);
        }).icon(&icons::SEND))
        .item(item(display("view.tools.gallery_selection.export_zip"), move |s, tx| {
            actions::export(s, vec![export.clone()], false, tx);
        }).icon(&icons::ARCHIVE))
        .item(item(display("dialog.screenshot_metadata.open_folder"), move |s, _| {
            actions::open_folder(s, &folder);
        }).icon(&icons::FOLDER_OPEN))
        .separator()
        .item(item(display("dialog.screenshot_metadata.delete_file"), move |s, _| {
            super::delete::confirm_delete(s, &delete);
        }).icon(&icons::TRASH2));
    menu.build(k, layer);
}

/// The viewer's less common actions.
pub fn more(s: &State, k: &Kit, layer: &mut Vec<El>, path: &str, missing: bool) -> El {
    const ID: &str = "viewer-more";
    let label = display("common.actions.more_actions");
    let trigger = IconButton::new(&icons::ELLIPSIS)
        .label(label)
        .variant(IconButtonVariant::Ghost)
        .disabled(missing)
        .on_press(|s: &mut State| s.ui.toggle(ID))
        .build(k)
        .key(ID);
    let vrc_plus = actions::is_vrc_plus(s);
    let uploading = s.features.media.detail.uploading;
    let (upload, copy_print, share, export, wipe) = (
        path.to_owned(),
        path.to_owned(),
        path.to_owned(),
        path.to_owned(),
        path.to_owned(),
    );
    let mut upload_item =
        item(display("dialog.screenshot_metadata.upload"), move |s, _| actions::upload(s, &upload)).icon(&icons::UPLOAD);
    if !vrc_plus || uploading {
        upload_item = upload_item.disabled(true);
    }
    Menu::new(ID)
        .trigger(trigger)
        .open(s.ui.is_open(ID))
        .on_close(|s: &mut State| s.ui.open = None)
        .item(upload_item)
        .item(item(i18n::t("ui.media.copy_print", "Copy as print"), move |s, _| {
            print::copy(s, &copy_print);
        }).icon(&icons::COPY))
        .item(item(i18n::t("ui.media.send", "Send\u{2026}"), move |s, _| {
            share_view::open(s, vec![share.clone()], None);
        }).icon(&icons::SEND))
        .item(item(display("view.tools.gallery_selection.export_zip"), move |s, tx| {
            actions::export(s, vec![export.clone()], false, tx);
        }).icon(&icons::ARCHIVE))
        .separator()
        .item(item(display("dialog.screenshot_metadata.delete_metadata"), move |s, _| {
            super::delete::confirm_delete_metadata(s, &wipe);
        }).icon(&icons::TRASH2))
        .build(k, layer)
}

/// Join or self-invite, when the picture names an instance.
/// The instance the picture was taken in.
pub fn location(meta: &Meta) -> Option<String> {
    let location = if meta.instance.starts_with("wrld_") {
        meta.instance.clone()
    } else {
        format!("{}:{}", meta.world_id, meta.instance)
    };
    (!meta.instance.is_empty() && location.contains(':')).then_some(location)
}

pub fn instance(s: &State, k: &Kit, meta: &Meta) -> Option<El> {
    let location = location(meta).filter(|_| !s.store.me().is_empty())?;
    let (launch, invite) = (location.clone(), location);
    let small = |label: String, key: &str| {
        Button::new(label)
            .variant(ButtonVariant::Neutral)
            .control_size(ControlSize::Small)
            .help(launch.clone())
            .on_press_tx({
                let location = invite.clone();
                let is_launch = key == "viewer-launch";
                move |s: &mut State, tx| {
                    if is_launch {
                        crate::features::invites::launch(s, &location, tx);
                    } else {
                        let me = vec![s.store.me().to_owned()];
                        crate::features::invites::invite_to_instance(s, &location, me, tx);
                    }
                }
            })
            .build(k)
            .key(key.to_owned())
    };
    Some(
        row()
            .gap(6.0)
            .pt(4.0)
            .pb(4.0)
            .flex_wrap()
            .child(small(crate::i18n::display("dialog.launch.header"), "viewer-launch"))
            .child(small(display("dialog.launch.self_invite"), "viewer-invite")),
    )
}
