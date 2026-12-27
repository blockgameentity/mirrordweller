//! Which activity reaches each place that can notify: one dialog for all seven.

use rune::{El, Tx, col, row, text};
use rune_kit::Kit;
use vrcx_0_application_activity::notification::{
    ActivityFilterProfile, NotificationActivityFilterProfiles, NotificationActivityFiltersSetInput,
};
use vrcx_0_application_activity::{
    ActivityFavoriteGroupKeys, ActivityRule, ActivityScope, ActivityTypeDefinition,
    NotificationSurface, activity_type_definitions,
};

use super::{Open, dialog};
use crate::features::settings::rows;
use crate::i18n;
use crate::state::State;
use crate::ui;

const GROUP_INSTANCE: &str = "group.instanceOpened";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Wrist,
    Vr,
    Hmd,
    Desktop,
    Widget,
    Webhook,
    Tts,
}

impl Surface {
    fn host(self) -> NotificationSurface {
        match self {
            Self::Wrist => NotificationSurface::Wrist,
            Self::Vr => NotificationSurface::ExternalOverlay,
            Self::Hmd => NotificationSurface::Hmd,
            Self::Desktop => NotificationSurface::Desktop,
            Self::Widget => NotificationSurface::DesktopWidget,
            Self::Webhook => NotificationSurface::Webhook,
            Self::Tts => NotificationSurface::Tts,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Self::Wrist => "wrist_feed_notifications",
            Self::Vr => "vr_notifications",
            Self::Hmd => "hmd_notifications",
            Self::Desktop => "desktop_notifications",
            Self::Widget => "desktop_widget",
            Self::Webhook => "webhook_notifications",
            Self::Tts => "tts_notifications",
        }
    }

    fn recommended(self, definition: &ActivityTypeDefinition) -> ActivityScope {
        match self {
            Self::Wrist => definition.wrist_default_scope,
            Self::Vr | Self::Hmd => definition.alert_default_scope,
            Self::Desktop => definition.desktop_default_scope,
            Self::Widget => definition.widget_default_scope,
            Self::Tts => definition.tts_default_scope,
            Self::Webhook => ActivityScope::Off,
        }
    }

    fn of(self, profiles: &NotificationActivityFilterProfiles) -> &ActivityFilterProfile {
        match self {
            Self::Wrist => &profiles.wrist,
            Self::Vr => &profiles.vr,
            Self::Hmd => &profiles.hmd,
            Self::Desktop => &profiles.desktop,
            Self::Widget => &profiles.widget,
            Self::Webhook => &profiles.webhook,
            Self::Tts => &profiles.tts,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Data {
    pub profiles: Option<NotificationActivityFilterProfiles>,
    pub draft: Option<ActivityFilterProfile>,
    pub category: usize,
    /// Saved group collections as `(key, name)`.
    pub collections: Vec<(String, String)>,
    pub failed: Option<String>,
}

pub fn load(s: &mut State) {
    s.backend.blocking(
        "appNotificationActivityFiltersGet",
        |host| {
            let collections = host
                .local_data()
                .saved_group_favorites_snapshot()
                .map_err(|error| error.to_string())?
                .collections
                .into_iter()
                .map(|c| (format!("group:{}", c.id), c.name))
                .collect::<Vec<_>>();
            Ok::<_, String>((host.notification_activity_filter_profiles(), collections))
        },
        |s, result, _tx| {
            let data = &mut s.features.settings.custom.filters;
            match result {
                Ok((profiles, collections)) => {
                    if let (Open::Filters(surface), None) =
                        (&s.features.settings.custom.open, &data.draft)
                    {
                        data.draft = Some(surface.of(&profiles).clone());
                    }
                    data.profiles = Some(profiles);
                    data.collections = collections;
                    data.failed = None;
                }
                Err(error) => data.failed = Some(error),
            }
        },
    );
}

pub fn open(s: &mut State, surface: Surface) {
    let data = &mut s.features.settings.custom.filters;
    data.category = 0;
    data.draft = data.profiles.as_ref().map(|profiles| surface.of(profiles).clone());
    s.features.settings.custom.open = if surface == Surface::Wrist {
        Open::Wrist
    } else {
        Open::Filters(surface)
    };
    if s.features.settings.custom.filters.profiles.is_none() {
        load(s);
    }
}

/// The word the settings files use for an enum value.
fn name<T: serde::Serialize>(value: T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        _ => String::new(),
    }
}

fn rule_of(surface: Surface, draft: &ActivityFilterProfile, def: &ActivityTypeDefinition) -> ActivityRule {
    draft.types.get(&name(def.key)).cloned().unwrap_or_else(|| ActivityRule {
        scope: surface.recommended(def),
        favorite_group_keys: ActivityFavoriteGroupKeys::All,
    })
}

fn set_rule(s: &mut State, key: &str, rule: ActivityRule) {
    if let Some(draft) = &mut s.features.settings.custom.filters.draft {
        draft.types.insert(key.to_owned(), rule);
    }
}

/// Picking "selected" for group instances needs a collection to start from.
fn scoped(key: &str, mut rule: ActivityRule, scope: ActivityScope, collections: &[(String, String)]) -> ActivityRule {
    rule.scope = scope;
    if key == GROUP_INSTANCE && scope == ActivityScope::SelectedFavorites {
        match collections.first() {
            Some((first, _)) => {
                rule.favorite_group_keys = ActivityFavoriteGroupKeys::Selected(vec![first.clone()]);
            }
            None => {
                rule.scope = ActivityScope::Off;
                rule.favorite_group_keys = ActivityFavoriteGroupKeys::All;
            }
        }
    }
    rule
}

/// Adds or removes one group; none left means all, or off for group instances.
fn toggled(key: &str, mut rule: ActivityRule, group: &str) -> ActivityRule {
    let mut chosen = match &rule.favorite_group_keys {
        ActivityFavoriteGroupKeys::All => Vec::new(),
        ActivityFavoriteGroupKeys::Selected(keys) => keys.clone(),
    };
    match chosen.iter().position(|known| known == group) {
        Some(at) => {
            chosen.remove(at);
        }
        None => chosen.push(group.to_owned()),
    }
    if chosen.is_empty() {
        if key == GROUP_INSTANCE {
            rule.scope = ActivityScope::Off;
        }
        rule.favorite_group_keys = ActivityFavoriteGroupKeys::All;
    } else {
        rule.favorite_group_keys = ActivityFavoriteGroupKeys::Selected(chosen);
    }
    rule
}

/// What a kind of notification is called.
pub(super) fn event_name(key: &str) -> String {
    match key {
        GROUP_INSTANCE => i18n::display("saved_group_favorites.notification_type"),
        _ => i18n::t(&format!("dialog.wrist_feed_notifications.types.{}", key.replace('.', "_")), key),
    }
}

fn scope_label(key: &str, scope: ActivityScope) -> String {
    match (key, scope) {
        (GROUP_INSTANCE, ActivityScope::AllFavorites) => {
            i18n::t("saved_group_favorites.scope_all", "All saved groups")
        }
        (GROUP_INSTANCE, ActivityScope::SelectedFavorites) => {
            i18n::t("saved_group_favorites.scope_selected", "Chosen collections")
        }
        _ => i18n::display(&format!("dialog.wrist_feed_notifications.scopes.{}", name(scope))),
    }
}

fn save(s: &mut State, _tx: &mut Tx) {
    let Some(filters) = s.features.settings.custom.filters.draft.clone() else { return };
    let surface = match s.features.settings.custom.open {
        Open::Filters(surface) => surface,
        Open::Wrist => Surface::Wrist,
        _ => return,
    };
    let input = NotificationActivityFiltersSetInput { surface: surface.host(), filters };
    s.backend.blocking(
        "appNotificationActivityFiltersSet",
        move |host| {
            host.set_notification_activity_filters(input).map_err(|error| error.to_string())
        },
        |s, result, _tx| match result {
            Ok(_) => {
                s.features.settings.custom.open = Open::None;
                s.ui.toasts.success(i18n::display("common.settings_saved"));
                load(s);
            }
            Err(error) => s.ui.toasts.error(error),
        },
    );
}

pub fn overlay(s: &State, k: &Kit, layer: &mut Vec<El>, surface: Surface) {
    let data = &s.features.settings.custom.filters;
    let words = surface.words();
    let title = i18n::display(&format!("dialog.{words}.title"));
    let mut body =
        vec![rows::note(k, &i18n::display(&format!("dialog.{words}.description")))];
    let Some(draft) = &data.draft else {
        body.push(match &data.failed {
            Some(error) => rows::note(k, error),
            None => rune_kit::Spinner::new().build(k),
        });
        dialog(k, layer, "settings-filters", title, 620.0, body);
        return;
    };
    let definitions = activity_type_definitions();
    let mut categories = Vec::new();
    for def in &definitions {
        if !categories.contains(&def.category) {
            categories.push(def.category);
        }
    }
    let selected = data.category.min(categories.len().saturating_sub(1));
    let tabs: Vec<String> = categories
        .iter()
        .map(|category| {
            i18n::display(&format!(
                "dialog.wrist_feed_notifications.categories.{}.label",
                name(category)
            ))
        })
        .collect();
    // Too many for one line of a dialog in most languages.
    let chips = tabs.iter().enumerate().map(|(index, label)| {
        ui::chip(k, &format!("filter-category-{index}"), label, index == selected, move |s, _tx| {
            s.features.settings.custom.filters.category = index;
            s.ui.open = None;
        })
    });
    body.push(row().key("filter-categories").w_full().gap(4.0).flex_wrap().children(chips));
    let current = categories.get(selected).copied();
    if let Some(category) = current {
        body.push(rows::note(
            k,
            &i18n::display(&format!(
                "dialog.wrist_feed_notifications.categories.{}.description",
                name(category)
            )),
        ));
    }
    let friend_groups = super::social::group_options(s);
    let mut popups = Vec::new();
    let mut list = Vec::new();
    for def in definitions.iter().filter(|def| Some(def.category) == current) {
        list.push(type_rows(s, k, &mut popups, surface, draft, def, &friend_groups));
    }
    body.push(
        col()
            .key("filter-types")
            .w_full()
            .max_h(320.0)
            .padding(1.0) // Room for the outline of the drop-downs.
            .gap(4.0)
            .scroll(rune::ScrollSpec::default())
            .children(list),
    );
    body.push(
        row()
            .w_full()
            .gap(8.0)
            .child(rows::button(k, "filters-reset", &i18n::display("common.actions.reset"), move |s, _tx| {
                let types = activity_type_definitions()
                    .iter()
                    .map(|def| {
                        let rule = ActivityRule {
                            scope: surface.recommended(def),
                            favorite_group_keys: ActivityFavoriteGroupKeys::All,
                        };
                        (name(def.key), rule)
                    })
                    .collect();
                s.features.settings.custom.filters.draft =
                    Some(ActivityFilterProfile { version: 1, types });
            }))
            .child(rune::spacer())
            .child(rows::primary(k, "filters-save", &i18n::display("common.actions.save"), save)),
    );
    dialog(k, layer, "settings-filters", title, 620.0, body);
    // Open menus go above the dialog, so after it.
    layer.append(&mut popups);
}

fn type_rows(
    s: &State,
    k: &Kit,
    layer: &mut Vec<El>,
    surface: Surface,
    draft: &ActivityFilterProfile,
    def: &ActivityTypeDefinition,
    friend_groups: &[(String, String)],
) -> El {
    let key = name(def.key);
    let rule = rule_of(surface, draft, def);
    let collections = &s.features.settings.custom.filters.collections;
    let label = event_name(&key);
    let items = def
        .allowed_scopes
        .iter()
        .map(|scope| (name(scope), scope_label(&key, *scope)))
        .collect();
    let (chosen_key, chosen_rule) = (key.clone(), rule.clone());
    let available = collections.clone();
    let allowed = def.allowed_scopes.clone();
    let select = rows::select(k, s, layer, &format!("scope:{key}"), &label, items, &name(rule.scope), move |s, picked, _tx| {
        if let Some(scope) = allowed.iter().find(|scope| name(**scope) == picked) {
            set_rule(s, &chosen_key, scoped(&chosen_key, chosen_rule.clone(), *scope, &available));
        }
    });
    let head = row()
        .w_full()
        .gap(12.0)
        .items_center()
        .child(text(label).font(k.ty.ui).color(k.c.text_base).grow(1.0).wrap())
        .child(select);
    let groups = (rule.scope == ActivityScope::SelectedFavorites).then(|| {
        let options = if key == GROUP_INSTANCE { collections.as_slice() } else { friend_groups };
        if options.is_empty() {
            let empty = if key == GROUP_INSTANCE {
                "saved_group_favorites.notification_empty"
            } else {
                "dialog.wrist_feed_notifications.favorite_groups.empty"
            };
            return rows::note(k, &i18n::display(empty));
        }
        let all = rule.favorite_group_keys == ActivityFavoriteGroupKeys::All;
        let everything = (key != GROUP_INSTANCE).then(|| {
            let (key, rule) = (key.clone(), rule.clone());
            let label = i18n::display("dialog.wrist_feed_notifications.favorite_groups.all_groups");
            ui::chip(k, &format!("all:{key}"), &label, all, move |s, _tx| {
                let mut rule = rule.clone();
                rule.favorite_group_keys = ActivityFavoriteGroupKeys::All;
                set_rule(s, &key, rule);
            })
        });
        let chips = options.iter().map(|(group, shown)| {
            let on = matches!(&rule.favorite_group_keys, ActivityFavoriteGroupKeys::Selected(keys) if keys.contains(group));
            let (key, rule, group) = (key.clone(), rule.clone(), group.clone());
            ui::chip(k, &format!("{key}:{group}"), shown, on, move |s, _tx| {
                set_rule(s, &key, toggled(&key, rule.clone(), &group));
            })
        });
        row().gap(4.0).flex_wrap().children(everything).children(chips)
    });
    col().w_full().gap(4.0).py(4.0).child(head).children(groups)
}

#[cfg(test)]
#[path = "filters_tests.rs"]
mod tests;
