//! The reports the user has sent to VRChat.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_kit::{ButtonVariant, Dialog, Kit};
use serde_json::Value;

use crate::entitydialog::Kind as Entity;
use crate::features::groups::host::{self, first, str_of, when};
use crate::features::groups::widgets::{button, choices, dialog_body, note, picture, words};
use crate::i18n;
use crate::state::State;
use crate::store::Load;
use crate::ui::{self, icons};

pub const DIALOG: &str = "tool:moderation-reports";

const KINDS: [&str; 5] = ["all", "user", "world", "avatar", "group"];

#[derive(Debug, Clone, Default)]
pub struct Reports {
    pub closed: bool,
    /// Index into the type filter.
    pub kind: usize,
    pub rows: Vec<Value>,
    pub has_next: bool,
    pub generation: u64,
    pub load: Load,
}

pub fn load(s: &mut State, more: bool) {
    let me = s.store.me().to_owned();
    let reports = &mut s.features.groups.reports;
    if more && (!reports.has_next || reports.load == Load::Loading) {
        return;
    }
    if !more {
        reports.generation += 1;
        reports.rows.clear();
        reports.has_next = false;
    }
    reports.load = Load::Loading;
    let generation = reports.generation;
    let (closed, kind) = (reports.closed, KINDS[reports.kind.min(4)]);
    let offset = i32::try_from(reports.rows.len()).unwrap_or(i32::MAX);
    s.backend.call(
        "app__vrchat_moderation_reports_get",
        move |host| async move {
            let kind = match kind {
                "all" => None,
                other => Some(host::input(Value::from(other))?),
            };
            let response = host.vrchat_remote().moderation_reports(me, offset, closed, kind).await;
            host::unwrap(response)
        },
        move |s, result: Result<Value, String>, _| {
            if s.features.groups.reports.generation != generation {
                return;
            }
            match result {
                Ok(body) => apply(s, body),
                Err(error) if more => {
                    s.features.groups.reports.load = Load::Ready;
                    s.ui.toasts.error(error);
                }
                Err(error) => s.features.groups.reports.load = Load::Failed(error),
            }
        },
    );
}

pub fn apply(s: &mut State, body: Value) {
    let reports = &mut s.features.groups.reports;
    reports.has_next = body["hasNext"] == true;
    for row in host::list(body, "results") {
        if !reports.rows.iter().any(|known| known["id"] == row["id"]) {
            reports.rows.push(row);
        }
    }
    reports.load = Load::Ready;
}

fn close(s: &mut State) {
    s.ui.open = None;
    s.features.groups.reports = Reports::default();
}

fn entry(s: &State, k: &Kit, report: &Value) -> El {
    let kind = str_of(report, "type");
    let content = str_of(report, "contentId").to_owned();
    let mut name = str_of(report, "contentName").to_owned();
    if name.is_empty() {
        name = content.clone();
    }
    let (entity, label_key) = match kind {
        "user" => (Some(Entity::User), "view.search.user.header"),
        "avatar" => (Some(Entity::Avatar), "view.search.avatar.header"),
        "world" => (Some(Entity::World), "view.search.world.header"),
        "group" => (Some(Entity::Group), "view.search.group.header"),
        _ => (None, ""),
    };
    let type_label = if label_key.is_empty() { kind.to_owned() } else { i18n::display(label_key) };
    let detail = [
        when(first(report, &["created", "createdAt"])),
        type_label,
        str_of(report, "reason").to_owned(),
    ]
    .into_iter()
    .filter(|it| !it.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    let radius = if kind == "user" { 20.0 } else { 8.0 };
    let url = str_of(report, "contentThumbnailImageUrl");
    let description = str_of(report, "description");
    let mut middle = col().grow(1.0).w(0.0).child(words(k, &name, &detail).w_full().grow(0.0));
    if !description.is_empty() {
        middle = middle.child(text(description.to_owned()).font(k.ty.small).color(k.c.text_base).truncate());
    }
    let title = name.clone();
    let mut line = row()
        .key(format!("report-{}", str_of(report, "id")))
        .role("button")
        .label(title)
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(10.0)
        .items_center()
        .radius(8.0)
        .hover_fill(k.c.hover)
        .child(el().shrink().child(picture(s, k, url, 40.0, radius, &icons::FLAG)))
        .child(middle)
        .on_press_tx(move |s: &mut State, tx| {
            if let Some(entity) = entity.filter(|_| !content.is_empty()) {
                close(s);
                crate::shell::inspect(s, entity, &content, &name, tx);
            }
        });
    if !description.is_empty() {
        line = line.help(description.to_owned());
    }
    line
}

pub fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let reports = &s.features.groups.reports;
    let states = [
        i18n::display("dialog.moderation_reports.status_open"),
        i18n::display("dialog.moderation_reports.status_closed"),
    ];
    let kinds: Vec<String> = KINDS
        .iter()
        .map(|kind| i18n::display(&format!("dialog.moderation_reports.type_filter.{kind}")))
        .collect();
    let filters = row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .child(
            choices(k, "report-states", states.into(), Some(usize::from(reports.closed)), |s, at, _| {
                    s.features.groups.reports.closed = at == 1;
                    load(s, false);
            }),
        )
        .child(
            choices(k, "report-kinds", kinds, Some(reports.kind), |s, at, _| {
                    s.features.groups.reports.kind = at;
                    load(s, false);
            }),
        );
    let mut list = col().key("reports-list").w_full().h(360.0).scroll(ScrollSpec::default());
    for report in &reports.rows {
        list = list.child(entry(s, k, report));
    }
    if reports.rows.is_empty() {
        match &reports.load {
            Load::Ready => {
                let key = if reports.closed {
                    "dialog.moderation_reports.empty_closed"
                } else {
                    "dialog.moderation_reports.empty_open"
                };
                list = list.child(ui::empty(k, &icons::FLAG, &i18n::display(key), "", None));
            }
            Load::Failed(error) => {
                let failed = i18n::display("dialog.moderation_reports.failed_to_load");
                let retry = button(k, "reports-retry", &i18n::display("common.action.retry"), ButtonVariant::Neutral, |s, _| {
                    load(s, false);
                });
                list = list.child(note(k, &format!("{failed}: {error}"))).child(retry);
            }
            other => list = list.children(ui::loading(k, other, |s, _| load(s, false))),
        }
    } else if reports.has_next {
        let label = i18n::display("common.load_more");
        let more = button(k, "reports-more", &label, ButtonVariant::Neutral, |s, _| load(s, true))
            .disabled(reports.load == Load::Loading);
        list = list.child(row().w_full().justify_center().py(8.0).child(more));
    }
    Dialog::new("moderation-reports", i18n::display("dialog.moderation_reports.header"))
        .open(true)
        .description(i18n::display("dialog.moderation_reports.description"))
        .width(640.0)
        .fit()
        .child(dialog_body("reports-body", col().w_full().gap(10.0).child(filters).child(list)))
        .on_close(close)
        .build(k, layer);
}
