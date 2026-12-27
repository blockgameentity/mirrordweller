//! A location written out: region, access, group, and whether it is closed.

use rune::{El, col, text};
use rune_kit::Kit;

use super::super::actions;
use crate::accesstype::AccessType;
use crate::location::parse_location;
use crate::state::State;
use crate::ui::icons;
use crate::i18n;

/// Whether the preference hides what this age-restricted instance is.
pub fn restricted(s: &State, location: &str) -> bool {
    !s.features.sessions.prefs.show_age_gated && parse_location(location).age_gate
}

fn access(location: &str, show_number: bool) -> String {
    let parsed = parse_location(location);
    if parsed.instance_id.is_empty() {
        return String::new();
    }
    let kind = AccessType::parse(&parsed.access_type_name)
        .map_or_else(|| parsed.access_type_name.clone(), |kind| kind.label().to_owned());
    let mut parts = vec![kind];
    if show_number {
        parts.push(format!("#{}", parsed.instance_name));
    }
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

/// The hover text of a world name while its instance number is not shown.
pub fn number_help(s: &State, location: &str) -> Option<String> {
    let parsed = parse_location(location);
    let shown = s.features.sessions.prefs.show_instance_id;
    (!shown && !parsed.instance_name.is_empty()).then(|| {
        format!("{}: #{}", i18n::display("dialog.new_instance.instance_id"), parsed.instance_name)
    })
}

fn mark(k: &Kit, icon: &'static rune::Icon, help: &str, key: String) -> El {
    let help = i18n::display(help);
    col()
        .key(key)
        .size(14.0, 14.0)
        .center()
        .help(help.clone())
        .label(help)
        .child(rune::icon(icon, 12.0).color(k.c.icon_muted))
}

/// The words and marks that follow a world's name.
pub fn details(s: &State, k: &Kit, location: &str, group_name: &str, key: &str) -> Vec<El> {
    let mut out: Vec<El> = flag(k, location, key).into_iter().collect();
    out.extend(words(s, k, location, group_name, key));
    out.extend(marks(s, k, location, key));
    out
}

pub fn flag(k: &Kit, location: &str, key: &str) -> Option<El> {
    crate::ui::location_flag(k, location).map(|flag| flag.key(format!("sessions-region-{key}")))
}

/// Who could come in, and whose group it was.
pub fn words(s: &State, k: &Kit, location: &str, group_name: &str, key: &str) -> Vec<El> {
    let slice = &s.features.sessions;
    let small = |value: String| text(value).font(k.ty.small).color(k.c.text_muted).truncate();
    let mut out = Vec::new();
    let words = access(location, slice.prefs.show_instance_id);
    if !words.is_empty() {
        out.push(small(words).shrink().min_w(0.0));
    }
    if !group_name.is_empty() {
        let (target, name) = (location.to_owned(), group_name.to_owned());
        let shown = if out.is_empty() { group_name.to_owned() } else { format!("· {group_name}") };
        let lead = if out.is_empty() { 0.0 } else { -4.0 };
        let mut link = small(shown)
            // The dot stands between the words, not beside the second.
            .ml(lead)
            .key(format!("sessions-group-link-{key}"))
            .shrink()
            .min_w(0.0);
        if parse_location(location).group_id.is_some() {
            link = link
                .role("button")
                .label(group_name.to_owned())
                .radius(4.0)
                .hover_fill(k.c.hover)
                .on_press_tx(move |s: &mut State, tx| actions::open_group(s, &target, &name, tx));
        }
        out.push(link);
    }
    out
}

/// Whether it is for adults, closed or locked.
pub fn marks(s: &State, k: &Kit, location: &str, key: &str) -> Vec<El> {
    let mut out = Vec::new();
    if parse_location(location).age_gate {
        out.push(crate::ui::age_mark(k, format!("sessions-age-{key}")));
    }
    if s.store.closed.contains(location) {
        out.push(mark(
            k,
            &icons::TRIANGLE_ALERT,
            "dialog.user.info.instance_closed",
            format!("sessions-closed-{key}"),
        ));
    }
    if location.contains("~strict") {
        out.push(col().size(14.0, 14.0).center().child(rune::icon(&icons::LOCK, 12.0).color(k.c.icon_muted)));
    }
    out
}

/// What stands in for the name and details of a hidden instance.
pub fn hidden(k: &Kit, key: &str) -> El {
    let help = i18n::display("dialog.user.info.instance_age_restricted_tooltip");
    rune::row()
        .key(format!("sessions-restricted-{key}"))
        .gap(4.0)
        .items_center()
        .min_w(0.0)
        .help(help)
        .child(rune::icon(&icons::LOCK, 13.0).color(k.c.icon_muted))
        .child(
            text(i18n::display("dialog.user.info.instance_age_restricted"))
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .truncate(),
        )
}
