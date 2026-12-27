//! The About dialog and the licence notices inside it.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{ButtonVariant, Kit, TextInput};

use super::about;
use super::changelog::display_version;
use super::common::{self, Frame, button, str_at, words};
use crate::state::State;

const SUPPORT: [(&str, &str, &str); 3] = [
    ("about-sponsors", "GitHub Sponsors", "https://github.com/sponsors/Map1en"),
    ("about-kofi", "Ko-fi", "https://ko-fi.com/map1en_"),
    ("about-ifdian", "爱发电", "https://ifdian.net/a/map1en_"),
];

fn person(s: &State, k: &Kit, login: &str, avatar: &str, url: String) -> El {
    let face = match s.ui.images.get(&s.backend, avatar, 24.0) {
        Some(pixels) => el()
            .size(24.0, 24.0)
            .radius(12.0)
            .pixels_fit(&pixels, SurfaceFit::Fill),
        None => el().size(24.0, 24.0).radius(12.0).fill(k.c.surface_raised),
    };
    row()
        .key(format!("about-person-{login}"))
        .w(144.0)
        .role("button")
        .label(login.to_owned())
        .gap(6.0)
        .px(6.0)
        .py(4.0)
        .items_center()
        .radius(6.0)
        .hover_fill(k.c.hover)
        .on_press_tx(move |s: &mut State, tx| about::open_profile(s, tx, &url))
        .child(face)
        .child(text(login.to_owned()).font(k.ty.ui).color(k.c.text_base).truncate())
}

fn page(s: &State, k: &Kit) -> Vec<El> {
    let data = &s.features.maintenance.about;
    let mut body = vec![
        text(format!(
            "{} {} · {}",
            crate::TITLE,
            display_version(crate::VERSION),
            about::platform()
        ))
        .font(k.ty.body_medium)
        .color(k.c.text_base),
        common::note(k, words("view.about.tagline")),
        common::heading(k, words("view.about.contributors")),
    ];
    match &data.contributors {
        None => body.push(common::loading(k)),
        Some(Err(())) => body.push(common::note(k, words("view.about.contributors_error"))),
        Some(Ok(people)) => body.push(
            row().key("about-people").w_full().gap(4.0).flex_wrap().children(people.iter().map(|one| {
                person(
                    s,
                    k,
                    str_at(one, "login"),
                    str_at(one, "avatar_url"),
                    str_at(one, "html_url").to_owned(),
                )
            })),
        ),
    }
    body.push(common::note(k, words("view.about.thanks")));
    body.push(common::heading(k, words("support_vrcx.title")));
    body.push(
        row()
            .w_full()
            .gap(16.0)
            .flex_wrap()
            .children(SUPPORT.map(|(key, label, url)| common::link(k, key, label, url))),
    );
    let license = common::link(
        k,
        "about-license",
        &words("view.about.license_line"),
        "https://github.com/blockgameentity/mirrordweller/blob/master/LICENSE",
    );
    let notices = crate::ui::text_link(
        k,
        "about-licences",
        &words("app_menu.open_source_licenses"),
        about::show_licences,
    );
    body.push(crate::ui::divider(k));
    body.push(row().w_full().gap(16.0).flex_wrap().child(license).child(notices));
    body
}

fn licences(s: &State, k: &Kit) -> Vec<El> {
    let data = &s.features.maintenance.about;
    let manifest = match &data.manifest {
        None => return vec![common::note(k, words("dialog.open_source.loading"))],
        Some(Err(())) => return vec![common::note(k, words("dialog.open_source.unavailable"))],
        Some(Ok(manifest)) => manifest,
    };
    let search = TextInput::new(&data.search).leading_icon(&crate::ui::icons::SEARCH)
        .label(words("dialog.open_source.search_placeholder"))
        .placeholder(words("dialog.open_source.search_placeholder"))
        .width(None)
        .on_edit(|s: &mut State| &mut s.features.maintenance.about.search)
        .build(k)
        .key("licence-search");
    let shown = about::matching(manifest, &data.search.text);
    let mut list = col().w_full().max_h(160.0).scroll(Default::default());
    if shown.is_empty() {
        list = list.child(common::note(k, words("dialog.open_source.no_results")));
    }
    for entry in &shown {
        let id = str_at(entry, "id").to_owned();
        let version = str_at(entry, "version");
        let version = if version.is_empty() {
            words("dialog.open_source.no_version")
        } else {
            version.to_owned()
        };
        let pick = id.clone();
        let mut line = row()
            .key(format!("licence-{id}"))
            .w_full()
            .px(8.0)
            .py(4.0)
            .gap(8.0)
            .radius(6.0)
            .hover_fill(k.c.hover)
            .on_press(move |s: &mut State| {
                s.features.maintenance.about.selected = pick.clone();
            })
            .child(text(str_at(entry, "name")).font(k.ty.ui).color(k.c.text_base).truncate().grow(1.0))
            .child(
                text(format!("{version} · {}", str_at(entry, "license")))
                    .font(k.ty.ui)
                    .color(k.c.text_muted)
                    .truncate()
                    .shrink(),
            );
        if data.selected == id {
            line = line.fill(k.c.layer_01);
        }
        list = list.child(line);
    }
    let mut body = vec![search, list];
    let selected = shown.iter().find(|entry| str_at(entry, "id") == data.selected);
    let Some(entry) = selected else {
        body.push(common::note(k, words("dialog.open_source.select_package")));
        return body;
    };
    let mut links = row().w_full().gap(16.0).flex_wrap();
    for (key, label) in [
        ("projectUrl", "dialog.open_source.open_project"),
        ("licenseUrl", "dialog.open_source.open_license_url"),
    ] {
        let url = str_at(entry, key);
        if !url.is_empty() {
            links = links.child(common::link(k, key, &words(label), url));
        }
    }
    body.push(links);
    let notice = about::notice_text(manifest, entry);
    body.push(common::note(
        k,
        if notice.is_empty() {
            words("dialog.open_source.notice_unavailable")
        } else {
            notice
        },
    ));
    let path = str_at(manifest, "noticePath");
    if !path.is_empty() {
        let prefix = words("dialog.open_source.notice_location_prefix");
        body.push(common::note(k, format!("{prefix} {path}")));
    }
    body
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let licensing = s.features.maintenance.about.licences;
    let (title, body, footer) = if licensing {
        let back = button(
            k,
            "about-back",
            &crate::i18n::display("common.actions.back"),
            ButtonVariant::Neutral,
            |s, _tx| s.features.maintenance.about.licences = false,
        );
        (words("dialog.open_source.header"), licences(s, k), vec![back])
    } else {
        (words("app_menu.about"), page(s, k), Vec::new())
    };
    Frame {
        name: "notices",
        title,
        detail: None,
        width: 560.0,
        body,
        footer,
        close: Some(&common::closes),
    }
    .build(k, layer);
}
