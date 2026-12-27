//! A picture or item opened large, with zoom, its details and a download.

use std::sync::Arc;

use rune::{El, Image, ImageCache, Key, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Spinner};

use super::state::Item;
use crate::inventory::Source;
use super::{intake, state::Place};
use crate::features::media::zoom;
use crate::i18n;
use crate::state::State;

#[derive(Debug, Clone)]
pub struct Viewer {
    pub title: String,
    pub note: String,
    pub badges: Vec<String>,
    pub url: String,
    pub image: Option<Image>,
    pub failed: bool,
    /// The picture fills the window.
    pub full: bool,
    pub ticket: u64,
}

/// What to try to show, best first: a decoration's animation may be a video,
/// which leaves the still picture VRChat sends beside it.
fn candidates(preview: &str, image: &str) -> Vec<String> {
    let mut out: Vec<String> = [preview, image].map(str::to_owned).into();
    out.retain(|url| !url.is_empty());
    out.dedup();
    out
}

/// The item's name, else what it is.
pub fn called(place: Place, item: &Item) -> String {
    if !item.title.is_empty() {
        return item.title.clone();
    }
    let tagged = |tag: &str| {
        let tags = item.raw.get("tags").and_then(|tags| tags.as_array());
        tags.is_some_and(|tags| tags.iter().any(|t| t == tag))
    };
    match place {
        Place::Stock(..) if tagged("sticker") => i18n::display("dialog.gallery_icons.sticker"),
        Place::Stock(..) => i18n::display("dialog.gallery_icons.emoji"),
        Place::Files(_) => i18n::t("ui.gallery.picture", "Picture"),
    }
}

/// The details' second line: an emoji's or sticker's id is only shown here.
fn note(place: Place, item: &Item) -> String {
    if place.stock_tab().is_some_and(|tab| tab.source == Source::File) {
        item.id.clone()
    } else {
        item.note.clone()
    }
}

pub fn open(s: &mut State, place: Place, item: &Item) {
    s.features.gallery.tickets += 1;
    let ticket = s.features.gallery.tickets;
    s.features.gallery.zoom.reset();
    let urls = candidates(&item.preview, &item.image);
    let url = urls.first().cloned().unwrap_or_default();
    s.features.gallery.viewer = Some(Viewer {
        title: called(place, item),
        note: note(place, item),
        badges: item.badges.clone(),
        url,
        image: item.stand_in.clone(),
        failed: urls.is_empty() && item.stand_in.is_none(),
        // Gallery pictures open over the window; items show their details.
        full: matches!(place, Place::Files(_)),
        ticket,
    });
    if urls.is_empty() {
        return;
    }
    s.backend.call(
        "app__get_image_url",
        move |host| async move {
            for url in urls {
                let Ok(path) = host.media().cached_image(&url).await else { continue };
                let Ok(bytes) = tokio::fs::read(path).await else { continue };
                if intake::sniff(&bytes).is_some() {
                    let app = host.app().clone();
                    let cache = ImageCache::new(Arc::new(move || app.update(|_s, _tx| {})));
                    return Ok((url, cache.load(bytes)));
                }
            }
            Err("no still picture".to_owned())
        },
        move |s, result: Result<(String, Image), String>, _tx| {
            let Some(viewer) = &mut s.features.gallery.viewer else { return };
            if viewer.ticket != ticket {
                return;
            }
            match result {
                Ok((url, image)) => {
                    // Download takes what is on screen.
                    viewer.url = url;
                    viewer.image = Some(image);
                }
                Err(_) => viewer.failed = true,
            }
        },
    );
}

fn close(s: &mut State) {
    s.features.gallery.viewer = None;
}

fn download(s: &mut State, tx: &mut Tx) {
    let Some(viewer) = &s.features.gallery.viewer else { return };
    let (url, title) = (viewer.url.clone(), viewer.title.clone());
    let stem: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == ' ' { c } else { '_' })
        .take(60)
        .collect();
    let name = if stem.trim().is_empty() { "picture".to_owned() } else { stem };
    let options = crate::features::desktop::dialog_options(
        "",
        Some(&format!("{name}.png")),
        &[(&crate::i18n::t("ui.shell.filter_images", "Images"), &["png", "jpg", "gif", "webp"])],
    );
    crate::features::desktop::save_file(tx, options, move |s: &mut State, path, _tx| {
        let Some(path) = path else { return };
        let url = url.clone();
        s.backend.call(
            "app__save_image",
            move |host| async move {
                let cached = host.media().cached_image(&url).await.map_err(|error| error.to_string())?;
                tokio::fs::copy(cached, path).await.map(drop).map_err(|error| error.to_string())
            },
            |s, result: Result<(), String>, _tx| match result {
                Ok(()) => s.ui.toasts.success(i18n::t("ui.gallery.saved", "Picture saved")),
                Err(error) => s.ui.toasts.error(error),
            },
        );
    });
}

pub fn overlays(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some(viewer) = &s.features.gallery.viewer else { return };
    if viewer.full {
        if let Some(image) = viewer.image.as_ref().filter(|image| image.is_ready()) {
            zoom::full_screen(
                k,
                layer,
                &s.features.gallery.zoom,
                |s: &mut State| &mut s.features.gallery.zoom,
                image,
                close,
                |s: &mut State, event, tx: &mut Tx| {
                    if event.key == Key::Text("s".into()) {
                        download(s, tx);
                        return true;
                    }
                    false
                },
            );
            layer.push(
                rune::el().pin(None, None, Some(16.0), Some(16.0)).child(
                    Button::new(i18n::t("ui.gallery.download", "Download"))
                        .variant(ButtonVariant::Contrast)
                        .on_press_tx(download)
                        .build(k)
                        .key("viewer-download-full"),
                ),
            );
            return;
        }
    }
    dialog(s, k, layer, viewer);
}

fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>, viewer: &Viewer) {
    use rune::{ScrollSpec, col, el, row, text};
    let shown = viewer.image.as_ref().filter(|image| image.is_ready() && image.error().is_none());
    let mut stage = el().w_full().h(360.0).center();
    stage = match shown {
        Some(image) => stage.child(zoom::pane(
            k,
            &s.features.gallery.zoom,
            |s: &mut State| &mut s.features.gallery.zoom,
            image,
        )),
        None if viewer.failed || viewer.image.as_ref().is_some_and(|i| i.error().is_some()) => stage
            .child(
                text(i18n::t("ui.gallery.no_preview", "This picture can't be shown here."))
                    .font(k.ty.ui)
                    .color(k.c.text_muted),
            ),
        None => stage.child(Spinner::new().build(k)),
    };
    let badges = viewer.badges.join(" \u{b7} ");
    let mut content = col()
        .px(16.0)
        .pt(2.0)
        .pb(12.0)
        .w_full()
        .gap(8.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(stage);
    for (words, color) in [(&badges, k.c.text_base), (&viewer.note, k.c.text_muted)] {
        if !words.is_empty() {
            content = content.child(text(words.clone()).font(k.ty.ui).color(color).wrap_anywhere());
        }
    }
    let buttons = row()
        .px(16.0)
        .pb(20.0)
        .w_full()
        .gap(8.0)
        .child(el().grow(1.0))
        .child(
            Button::new(i18n::t("ui.gallery.download", "Download"))
                .variant(ButtonVariant::Neutral)
                .disabled(viewer.url.is_empty())
                .on_press_tx(download)
                .build(k)
                .key("viewer-download"),
        )
        .child(
            Button::new(i18n::t("common.actions.close", "Close"))
                .variant(ButtonVariant::Contrast)
                .on_press(close)
                .build(k)
                .key("viewer-close"),
        );
    Dialog::new("gallery-viewer", viewer.title.clone())
        .open(true)
        .fit()
        .width(560.0)
        .child(content)
        .child(buttons)
        .on_close(close)
        .build(k, layer);
}

#[cfg(test)]
mod tests {
    use super::candidates;

    #[test]
    fn the_still_picture_stands_behind_the_animation() {
        assert_eq!(candidates("a.webm", "a.png"), ["a.webm", "a.png"]);
        assert_eq!(candidates("a.png", "a.png"), ["a.png"]);
        assert_eq!(candidates("a.webm", ""), ["a.webm"]);
        assert!(candidates("", "").is_empty());
    }
}
