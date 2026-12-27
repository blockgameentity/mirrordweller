//! Which badges show on the profile.

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Dialog, Kit, SegmentedControl, Spinner};
use serde_json::{Value, json};

use super::{host, model, widgets};
use crate::i18n;
use crate::state::State;
use crate::ui::icons;
use crate::vrchatendpoint::convert_file_url_to_image_url;

fn picture(badge: &Value) -> &str {
    ["badgeImageUrl", "imageUrl", "iconUrl", "image"]
        .iter()
        .map(|key| model::text(badge, key))
        .find(|url| !url.is_empty())
        .unwrap_or_default()
}

fn name(badge: &Value) -> &str {
    ["badgeName", "name", "badgeId", "id"]
        .iter()
        .map(|key| model::text(badge, key))
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

/// Shows or hides one badge; a hidden one is not showcased.
fn set_shown(s: &mut State, id: String, shown: bool) {
    let account = s.store.me().to_owned();
    let badge = id.clone();
    host::change(
        s,
        "app__vrchat_current_user_badge_update",
        i18n::display("message.badge.updated"),
        "dialog.user.toast.failed_to_update_badge",
        move |host| async move {
            let request = host::input(json!({
                "badgeId": id, "hidden": !shown, "showcased": shown,
            }))?;
            host::body(host.current_user_mutations().update_badge(request).await)?;
            host::refresh(&host).await;
            Ok(())
        },
        move |s, (), _tx| {
            let fields = json!({ "hidden": !shown, "showcased": shown });
            let me = &mut s.features.selfprofile;
            let own = s.store.session.as_mut().filter(|session| session.user_id == account);
            for user in [Some(&mut me.appearance), own.map(|session| &mut session.user)]
                .into_iter()
                .flatten()
            {
                let rows = user.get_mut("badges").and_then(Value::as_array_mut);
                for row in rows.into_iter().flatten() {
                    if model::text(row, "badgeId") == badge {
                        model::merge(row, &fields);
                    }
                }
            }
            host::fetch_appearance(s);
        },
    );
}

fn line(s: &State, k: &Kit, badge: &Value) -> El {
    let id = model::text(badge, "badgeId").to_owned();
    let shown = model::flag(badge, "showcased") && !model::flag(badge, "hidden");
    let endpoint = s.store.session.as_ref().map(|session| session.endpoint.as_str());
    let url = convert_file_url_to_image_url(Some(picture(badge)), "128", endpoint);
    let pixels = s.ui.images.get(&s.backend, &url, 32.0);
    let mut face = widgets::face(k, 32.0, pixels, SurfaceFit::Fit, &icons::IMAGE);
    if !url.is_empty() {
        let large = convert_file_url_to_image_url(Some(picture(badge)), "1024", endpoint);
        let title = name(badge).to_owned();
        face = face
            .key(format!("badge-picture-{id}"))
            .role("button")
            .label(title.clone())
            .on_press(move |s: &mut State| {
                s.features.selfprofile.editor.preview = Some((title.clone(), large.clone()));
            });
    }
    let mut words = col().grow(1.0).w(0.0).min_w(0.0).child(
        text(name(badge).to_owned()).font(k.ty.ui_medium).color(k.c.text_base).truncate(),
    );
    let about = model::text(badge, "badgeDescription");
    if !about.is_empty() {
        words = words.child(text(about.to_owned()).font(crate::ui::small_print(k)).color(k.c.text_muted).wrap());
    }
    let assigned = model::text(badge, "assignedAt");
    if !assigned.is_empty() {
        let day = i18n::moment::written_day(assigned);
        let label = i18n::display("dialog.user.badges.assigned");
        words = words.child(
            text(format!("{label} {day}")).font(crate::ui::small_print(k)).color(k.c.text_faint).wrap(),
        );
    }
    let labels =
        [i18n::display("dialog.user.badges.visible"), i18n::display("dialog.user.badges.hidden")];
    let choose = SegmentedControl::new(&labels, Some(usize::from(!shown)))
        .label(i18n::labelled(i18n::display("dialog.user.badges.visibility"), name(badge)))
        .fit()
        .on_pick(move |s: &mut State, index, _tx| {
            if (index == 0) != shown {
                set_shown(s, id.clone(), index == 0);
            }
        })
        .build(k)
        .key(format!("badge-choice-{}", model::text(badge, "badgeId")));
    let line = row().w_full().gap(12.0).py(4.0).child(face);
    if crate::ui::phone() {
        // Beside the words the choice would leave them hardly any room.
        line.items_start().child(words.gap(6.0).child(row().child(choose)))
    } else {
        line.items_center().child(words).child(choose)
    }
}

pub(super) fn view(s: &State, k: &Kit) -> El {
    let user = host::me(s);
    let rows: Vec<El> = model::array(&user, "badges")
        .iter()
        .filter(|badge| !model::text(badge, "badgeId").is_empty())
        .map(|badge| line(s, k, badge))
        .collect();
    if rows.is_empty() {
        return widgets::note(
            k,
            &i18n::t("ui.selfprofile.no_badges", "You have no badges yet. VRChat awards them."),
        );
    }
    col().w_full().gap(4.0).children(rows)
}

/// A badge's picture at its full size, over the editor.
pub(super) fn preview(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let Some((title, url)) = &s.features.selfprofile.editor.preview else {
        return;
    };
    let frame = el().key("badge-preview").w_full().h(320.0).shrink().min_h(0.0);
    let picture = match s.ui.images.get(&s.backend, url, 512.0) {
        Some(pixels) => frame.pixels_fit(&pixels, SurfaceFit::Fit),
        None => frame.center().child(Spinner::new().build(k)),
    };
    Dialog::new("selfprofile-badge", title.clone())
        .open(true)
        .width(400.0)
        .fit()
        .child(el().w_full().px(16.0).pb(16.0).child(picture))
        .on_close(|s: &mut State| s.features.selfprofile.editor.preview = None)
        .build(k, layer);
}
