//! The top of the panel: picture, name, author, badges, platforms and links.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Dialog, Kit};

use super::model::{Avatar, field};
use super::performance::{Analysis, PLATFORMS, megabytes};
use super::widgets::{link, note, tag, value};
use super::{actions, menu};
use crate::avatarperformance::Platform;
use crate::entitydialog::Kind;
use crate::features::avatars::{rank_colour, rank_label};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;

const BADGES: usize = 5;

pub fn view(s: &State, k: &Kit, layer: &mut Vec<El>, avatar: &Avatar, wide: bool) -> El {
    let facts = [
        names(s, k, avatar),
        badges(s, k, avatar),
        platforms(s, k, avatar),
        menu::bar(s, k, layer, avatar),
    ];
    let mut head = col().key("avatar-head").w_full().gap(8.0);
    head = if wide {
        // The full page has room for them beside the picture.
        let beside = col().grow(1.0).min_w(280.0).gap(8.0).children(facts);
        let top = row().w_full().flex_wrap().items_start().gap(16.0);
        head.child(top.child(picture(s, k, avatar, wide)).child(beside))
    } else {
        head.child(picture(s, k, avatar, wide)).children(facts)
    };
    let row_ = &avatar.row;
    if !row_.description.is_empty() && row_.description != row_.name {
        head = head.child(value(k, &row_.description).color(k.c.text_muted));
    }
    if !s.features.avatarview.local.error.is_empty() {
        head = head.child(note(k, &s.features.avatarview.local.error).color(k.c.danger.fg));
    }
    head.child(links(k, avatar))
}

fn picture(s: &State, k: &Kit, avatar: &Avatar, wide: bool) -> El {
    let height = if wide { 300.0 } else { 170.0 };
    let base = el().key("avatar-picture");
    // The full page keeps the 4:3 that uploads are cropped to.
    let base = if wide { base.w(400.0) } else { base.w_full() };
    let base = base
        .h(height)
        .clip_rounded(10.0)
        .fill(k.c.surface_raised);
    let url = avatar.row.picture();
    let full = if avatar.row.image_url.is_empty() {
        url.to_owned()
    } else {
        avatar.row.image_url.clone()
    };
    match s.ui.images.get(&s.backend, url, 512.0) {
        Some(pixels) => base
            .role("button")
            .label(avatar.row.name.clone())
            .on_press(move |s: &mut State| s.features.avatarview.preview = Some(full.clone()))
            .child(el().w_full().h(height).pixels_fit(&pixels, SurfaceFit::Fill)),
        None => base
            .center()
            .child(rune::icon(&icons::PERSON_STANDING, 32.0).color(k.c.text_muted)),
    }
}

/// The picture or a gallery image at its full size.
pub fn preview(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let view = &s.features.avatarview;
    let (Some(url), Some(avatar)) = (&view.preview, &view.avatar) else {
        return;
    };
    let picture = match s.ui.images.get(&s.backend, url, 1024.0) {
        Some(pixels) => el().w_full().h(480.0).pixels_fit(&pixels, SurfaceFit::Fit),
        None => el()
            .w_full()
            .h(480.0)
            .center()
            .child(rune_kit::Spinner::new().build(k)),
    };
    Dialog::new("avatar-preview", avatar.row.name.clone())
        .open(true)
        .width(720.0)
        .fit()
        .child(el().w_full().px(16.0).pb(16.0).child(picture))
        .on_close(|s: &mut State| s.features.avatarview.preview = None)
        .build(k, layer);
}

fn names(s: &State, k: &Kit, avatar: &Avatar) -> El {
    let name = avatar.row.name.clone();
    let mut title = row().w_full().gap(6.0).items_center().child(
        text(name.clone())
            .font(k.ty.body_medium)
            .color(k.c.text_base)
            .wrap()
            .min_w(0.0)
            .shrink()
            .key("avatar-name")
            .role("button")
            .label(name.clone())
            .help(i18n::display("common.actions.copy"))
            .on_press_tx(move |s: &mut State, tx| {
                actions::copy(s, tx, &name, "common.actions.copied");
            }),
    );
    if !avatar.row.is_public() {
        title = title.child(
            rune::icon(&icons::LOCK, 14.0)
                .color(k.c.text_muted)
        );
    }
    let (author, author_name) = (avatar.row.author_id.clone(), avatar.row.author_name.clone());
    let shown = [&author_name, &author]
        .into_iter()
        .find(|it| !it.is_empty())
        .cloned()
        .unwrap_or_else(|| i18n::display("deep_link.import_collection.unknown_author"));
    let mut block = col().w_full().gap(2.0).items_start().child(title);
    if author.is_empty() {
        block = block.child(note(k, &shown));
    } else {
        block = block.child(link(k, "avatar-author", shown, move |s, tx| {
            crate::shell::inspect(s, Kind::User, &author, &author_name, tx);
        }));
    }
    let memo = &s.features.avatarview.local.memo_saved;
    if !memo.is_empty() {
        block = block.child(note(k, memo));
    }
    block
}

fn content_label(name: &str) -> String {
    match name {
        "content_horror" | "content_gore" | "content_violence" | "content_adult"
        | "content_sex" => i18n::display(&format!("dialog.world.tags.{name}")),
        other => other.trim_start_matches("content_").to_owned(),
    }
}

fn badge_labels(s: &State, avatar: &Avatar) -> Vec<String> {
    let mut labels = Vec::new();
    if s.features.avatarview.local.blocked {
        labels.push(i18n::display("dialog.avatar.error.blocked"));
    }
    let content = avatar.row.vrc_tags.iter().filter(|it| it.starts_with("content_"));
    labels.extend(content.map(|it| content_label(it)));
    if let Some(version) = avatar.impostor() {
        let word = i18n::display("dialog.avatar.tags.impostor");
        labels.push(if version.is_empty() {
            word
        } else {
            format!("{word} v{version}")
        });
    }
    if avatar.is_fallback() {
        labels.push(i18n::display("dialog.avatar.tags.fallback"));
    }
    if avatar.is_marketplace() {
        labels.push(i18n::display("dialog.avatar.tags.marketplace"));
    }
    labels
}

fn badges(s: &State, k: &Kit, avatar: &Avatar) -> El {
    let labels = badge_labels(s, avatar);
    let more = labels.len().saturating_sub(BADGES);
    let mut line = row()
        .key("avatar-badges")
        .w_full()
        .flex_wrap()
        .gap(4.0)
        .children(labels.iter().take(BADGES).map(|label| tag(k, label)));
    if more > 0 {
        let rest = labels[BADGES..].join(", ");
        line = line.child(
            tag(k, &format!("+{more}"))
                .key("avatar-badges-more")
                .help(rest),
        );
    }
    line
}

/// Each platform it was built for, with its rank and download size.
fn platforms(s: &State, k: &Kit, avatar: &Avatar) -> El {
    let stats = &s.features.avatarview.performance;
    let rows = PLATFORMS.iter().filter_map(|(platform, name, label)| {
        let built = avatar
            .packages()
            .iter()
            .any(|package| field(package, "platform") == *name);
        if !built {
            return None;
        }
        let rank = match platform {
            Platform::Pc => &avatar.row.pc_rank,
            Platform::Android => &avatar.row.android_rank,
            Platform::Ios => &avatar.row.ios_rank,
        };
        let size = match stats.get(*platform) {
            Some(Analysis::Ready(json)) => megabytes(json, "fileSize"),
            _ => None,
        };
        let mut line = row()
            .w_full()
            .gap(8.0)
            .child(text(*label).font(k.ty.small_medium).color(k.c.text_base).w(56.0))
            .child(text(rank_label(rank)).font(k.ty.small).color(rank_colour(k, rank)));
        if let Some(size) = size {
            line = line
                .child(rune::spacer())
                .child(text(size).font(k.ty.small).color(k.c.text_muted));
        }
        Some(line)
    });
    col()
        .key("avatar-platforms")
        .w_full()
        .max_w(400.0)
        .gap(2.0)
        .children(rows)
}

/// The ID and the addresses, each with its copy button.
fn links(k: &Kit, avatar: &Avatar) -> El {
    let id = avatar.row.id.clone();
    let url = crate::vrchatweburls::avatar_url(&id);
    let mut line = row().key("avatar-links").w_full().flex_wrap().gap(12.0);
    let copied = id.clone();
    line = line.child(link(
        k,
        "avatar-copy-id",
        i18n::display("dialog.avatar.info.copy_id"),
        move |s, tx| actions::copy(s, tx, &copied, "common.actions.copied"),
    ));
    if !url.is_empty() {
        let open = url.clone();
        line = line
            .child(link(
                k,
                "avatar-website",
                i18n::display("common.actions.view_on_website"),
                move |s, tx| actions::open_url(s, tx, &open),
            ))
            .child(link(
                k,
                "avatar-copy-url",
                i18n::display("dialog.avatar.info.copy_url"),
                move |s, tx| actions::copy(s, tx, &url, "common.actions.copied"),
            ));
    }
    if avatar.row.release_status == "public" {
        let address = crate::vrcxdeeplinks::avatar_deep_link(&id);
        line = line.child(
            link(
                k,
                "avatar-copy-vrcx",
                i18n::display("dialog.avatar.info.copy_vrcx_url"),
                move |s, tx| actions::copy(s, tx, &address, "common.actions.copied"),
            )
            .help(i18n::display("dialog.avatar.info.vrcx_url_description")),
        );
    }
    let id_line = text(id).font(k.ty.mono).color(k.c.text_muted).wrap().w_full();
    col().w_full().gap(4.0).child(id_line).child(line)
}
