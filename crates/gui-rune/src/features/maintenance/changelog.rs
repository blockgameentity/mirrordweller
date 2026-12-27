//! The changelog dialog, and the news that a new version has just started.

use std::collections::HashMap;

use rune::{El, col, row, text};
use rune_kit::{ButtonVariant, Kit, Markdown, Spinner};
use serde_json::Value;

use super::changelog_model::{self as model, Release, Version};
use super::common::{self, Frame, button, words};
use super::notice::Notice;
use crate::i18n;
use crate::state::State;

const RELEASES: &str = "https://api.github.com/repos/Map1en/VRCX-0/releases";
const PAGE: usize = 30;
const LIMIT: usize = 10;
const PAGES: usize = 3;
pub(super) const AUTO_OPEN: &str = "VRCX_showPostUpdateChangelogToast";
const SEEN: &str = "VRCX_seenPostUpdateChangelogVersion";
const LAST_STARTED: &str = "VRCX_lastStartedVersion";

#[derive(Debug, Clone, Default)]
pub(super) struct Changelog {
    pub releases: Vec<Release>,
    pub loading: bool,
    pub error: Option<String>,
    /// The version to show, when not the newest.
    pub target: Option<String>,
    pub language: Option<String>,
    generation: u64,
}

fn data(s: &mut State) -> &mut Changelog {
    &mut s.features.maintenance.changelog
}

pub(super) fn display_version(version: &str) -> String {
    Version::parse(version).map_or_else(|| version.trim().to_owned(), |v| v.canonical())
}

/// Opens the dialog on `version`.
pub(super) fn view(s: &mut State, version: String) {
    mark_seen(s, version.clone());
    s.features.maintenance.notices.remove(super::notice::CHANGELOG);
    s.ui.open = Some("maintenance:changelog".into());
    s.features.maintenance.loaded = Some("changelog".into());
    load(s, Some(version));
}

pub(super) fn load(s: &mut State, target: Option<String>) {
    let asked = target.as_deref().unwrap_or(crate::VERSION);
    let channel = Version::parse(asked).map_or("stable", |version| version.channel());
    let log = data(s);
    log.generation += 1;
    log.loading = true;
    log.error = None;
    log.releases.clear();
    log.target = target;
    let generation = log.generation;
    s.backend.call(
        "app__external_api_github_releases_get",
        move |host| async move { fetch(&host, channel).await },
        move |s, result, _tx| {
            let log = data(s);
            if log.generation != generation {
                return;
            }
            log.loading = false;
            match result {
                Ok(releases) => log.releases = releases,
                Err(error) => log.error = Some(error),
            }
        },
    );
}

async fn fetch(host: &crate::backend::Host, channel: &str) -> Result<Vec<Release>, String> {
    let mut releases = Vec::new();
    for page in 1..=PAGES {
        let headers =
            HashMap::from([("Accept".to_owned(), "application/vnd.github+json".to_owned())]);
        let url = format!("{RELEASES}?per_page={PAGE}&page={page}");
        let response = host
            .external_api()
            .github_releases(url, headers)
            .await
            .map_err(|error| error.to_string())?;
        let response = serde_json::to_value(response).map_err(|error| error.to_string())?;
        let status = response["status"].as_u64().unwrap_or(200);
        if status != 200 {
            return Err(format!("GitHub release request failed ({status})."));
        }
        let data = match &response["data"] {
            Value::String(body) => {
                serde_json::from_str(body).map_err(|error| error.to_string())?
            }
            other => other.clone(),
        };
        if let Some(message) = data["message"].as_str() {
            return Err(message.to_owned());
        }
        releases.extend(model::releases(&data, channel));
        let more = data.as_array().is_some_and(|all| all.len() >= PAGE);
        if releases.len() >= LIMIT || !more {
            break;
        }
    }
    releases.truncate(LIMIT);
    Ok(releases)
}

/// After an update: opens the changelog, or offers it.
pub(super) fn check_startup(s: &mut State) {
    s.backend.blocking(
        "appConfigListValues",
        |host| {
            let [auto, last, seen] = common::read_config(host, [AUTO_OPEN, LAST_STARTED, SEEN])?;
            let (last, seen) = (last.unwrap_or_default(), seen.unwrap_or_default());
            let show = model::announces(crate::VERSION, &last, &seen);
            if !show && last.trim() != crate::VERSION {
                common::write_config(host, vec![(LAST_STARTED, crate::VERSION.to_owned())])?;
            }
            // Stored as a bool; absent means on.
            Ok::<_, String>((show, auto.as_deref() != Some("false")))
        },
        |s, result, _tx| match result {
            Ok((false, _)) => {}
            Ok((true, true)) => view(s, crate::VERSION.to_owned()),
            Ok((true, false)) => {
                let version = crate::VERSION.to_owned();
                s.features.maintenance.notices.show(Notice::Changelog { version });
            }
            Err(error) => tracing::warn!(%error, "could not check for a new version's notes"),
        },
    );
}

pub(super) fn mark_seen(s: &mut State, version: String) {
    s.backend.blocking(
        "appConfigSetValues",
        move |host| {
            common::write_config(host, vec![(SEEN, version.clone()), (LAST_STARTED, version)])
        },
        |_s, result, _tx| {
            if let Err(error) = result {
                tracing::warn!(%error, "could not record that the changelog was seen");
            }
        },
    );
}

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let log = &s.features.maintenance.changelog;
    let mut body = Vec::new();
    let notes: Vec<_> = log.releases.iter().map(|r| (r, model::notes(r))).collect();
    let mut languages: Vec<&str> = Vec::new();
    for (_, note) in &notes {
        for entry in &note.entries {
            if !languages.contains(&entry.lang.as_str()) {
                languages.push(&entry.lang);
            }
        }
    }
    let wanted = log.language.clone().unwrap_or_else(|| crate::i18n::language().to_owned());
    let language = model::preferred(&languages, &wanted);
    if languages.len() > 1 {
        let items = languages
            .iter()
            .map(|code| ((*code).to_owned(), model::language_name(code).to_owned()))
            .collect();
        let label = words("dialog.change_log.language");
        body.push(row().w_full().child(rune::spacer()).child(common::select(
            s,
            k,
            layer,
            ("changelog-language", &label, 160.0),
            (items, language),
            |s, code, _tx| data(s).language = Some(code),
        )));
    }
    if log.loading {
        body.push(Spinner::new().build(k));
        body.push(common::note(k, words("dialog.change_log.loading")));
    } else if let Some(error) = &log.error {
        body.push(common::warning(
            k,
            format!("{} {error}", words("dialog.change_log.failed_to_load")),
        ));
        body.push(common::actions([button(
            k,
            "changelog-retry",
            &words("common.action.retry"),
            ButtonVariant::Neutral,
            |s, _tx| {
                let target = data(s).target.clone();
                load(s, target);
            },
        )]));
    } else if notes.is_empty() {
        body.push(common::note(k, words("dialog.change_log.empty")));
    }
    // A requested older version comes first.
    let target = log.target.as_deref().and_then(Version::parse);
    let mut ordered: Vec<_> = notes.iter().collect();
    ordered.sort_by_key(|(release, _)| target.as_ref() != Some(&release.version));
    let running = Version::parse(crate::VERSION);
    for (release, note) in ordered {
        body.push(section(k, release, note, language, running.as_ref() == Some(&release.version)));
    }
    if !log.releases.is_empty() {
        body.push(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(text(words("dialog.change_log.older_releases")).font(k.ty.small).color(k.c.text_muted))
                .child(common::link(
                    k,
                    "changelog-older",
                    &words("dialog.change_log.view_on_github"),
                    "https://github.com/Map1en/VRCX-0/releases",
                )),
        );
    }
    let support = [
        common::link(
            k,
            "changelog-sponsor",
            &words("dialog.change_log.support_development"),
            "https://github.com/sponsors/Map1en",
        ),
        common::link(
            k,
            "changelog-star",
            &words("dialog.change_log.star_on_github"),
            "https://github.com/Map1en/VRCX-0",
        ),
    ];
    body.push(crate::ui::divider(k));
    body.push(common::note(k, words("dialog.change_log.support_description")));
    body.push(row().w_full().gap(16.0).flex_wrap().children(support));
    Frame {
        name: "changelog",
        title: words("dialog.change_log.header"),
        detail: None,
        width: 720.0,
        body,
        footer: Vec::new(),
        close: Some(&common::closes),
    }
    .build(k, layer);
}

fn section(k: &Kit, release: &Release, notes: &model::Notes, language: &str, running: bool) -> El {
    let version = release.version.canonical();
    let published = i18n::moment::written_day(&release.published_at);
    let mut head = row()
        .gap(8.0)
        .items_center()
        .child(text(version.clone()).font(rune::TextStyle::new(17.0, 650.0)).color(k.c.text_base))
        .child(text(published).font(k.ty.small).color(k.c.text_muted));
    if running {
        let current = i18n::display("dialog.change_log.current_version");
        head = head.child(text(current).font(k.ty.small_medium).color(k.c.text_accent));
    }
    let entry = notes
        .entries
        .iter()
        .find(|entry| entry.lang == language)
        .or_else(|| notes.entries.first());
    let markdown = |source: &str| {
        Markdown::new(source.to_owned())
            .hard_breaks(true)
            .selectable(true)
            .on_link_tx(|s: &mut State, url: &str, tx: &mut rune::Tx| common::open_url(s, tx, url))
            .build(k)
    };
    let mut out = col().key(format!("release:{version}")).w_full().gap(6.0).pb(12.0).child(head);
    if !notes.note.is_empty() {
        out = out.child(common::boxed(k, [markdown(&notes.note)]));
    }
    match entry.filter(|entry| !entry.markdown.is_empty()) {
        Some(entry) => out.child(markdown(&entry.markdown)),
        None => out.child(common::note(k, words("dialog.change_log.empty"))),
    }
}
