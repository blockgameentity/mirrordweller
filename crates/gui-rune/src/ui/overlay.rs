//! Toasts and the one confirm dialog every feature shares.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{El, Tx, row, spacer};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Toast, ToastRegion};

use super::icons;
use crate::state::State;

/// How long a toast stays.
pub const TOAST_LIFE: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: u64,
    pub tone: Tone,
    pub title: String,
    pub until: Instant,
}

/// Short news about something the user just did.
#[derive(Debug, Clone, Default)]
pub struct Toasts {
    items: Vec<Item>,
    next: u64,
}

impl Toasts {
    pub fn info(&mut self, title: impl Into<String>) {
        self.push(Tone::Info, title.into());
    }

    pub fn success(&mut self, title: impl Into<String>) {
        self.push(Tone::Success, title.into());
    }

    /// Say what failed and what to do about it.
    pub fn error(&mut self, title: impl Into<String>) {
        self.push(Tone::Error, title.into());
    }

    /// The toasts still on screen, oldest first.
    pub fn visible(&self) -> impl Iterator<Item = &Item> {
        let now = Instant::now();
        self.items.iter().filter(move |item| item.until > now)
    }

    fn push(&mut self, tone: Tone, title: String) {
        let now = Instant::now();
        self.items.retain(|item| item.until > now && item.title != title);
        if self.items.len() >= 4 {
            self.items.remove(0);
        }
        self.next += 1;
        self.items.push(Item { id: self.next, tone, title, until: now + TOAST_LIFE });
    }

    fn dismiss(&mut self, id: u64) {
        self.items.retain(|item| item.id != id);
    }
}

type Act = Arc<dyn Fn(&mut State, &mut Tx) + Send + Sync>;

/// A question before something that cannot be undone.
#[derive(Clone)]
pub struct Confirm {
    title: String,
    detail: String,
    action: String,
    danger: bool,
    act: Act,
}

impl fmt::Debug for Confirm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Confirm").field("title", &self.title).finish()
    }
}

impl Confirm {
    /// `action` names what the button does ("Unfriend", not "OK").
    pub fn new(
        title: impl Into<String>,
        detail: impl Into<String>,
        action: impl Into<String>,
        act: impl Fn(&mut State, &mut Tx) + Send + Sync + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            action: action.into(),
            danger: false,
            act: Arc::new(act),
        }
    }

    /// Marks the action as one that destroys something.
    #[must_use]
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// Draws the confirm dialog and the toasts over everything else.
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if let Some(confirm) = &s.ui.confirm {
        let act = Rc::new(Arc::clone(&confirm.act));
        let variant = if confirm.danger { ButtonVariant::Danger } else { ButtonVariant::Contrast };
        let buttons = row()
            .w_full()
            .gap(8.0)
            .child(spacer())
            .child(
                Button::new("Cancel")
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut State| s.ui.confirm = None)
                    .build(k)
                    .key("confirm-cancel"),
            )
            .child(
                Button::new(confirm.action.clone())
                    .variant(variant)
                    .on_press_tx(move |s: &mut State, tx| {
                        s.ui.confirm = None;
                        act(s, tx);
                    })
                    .build(k)
                    .key("confirm-action"),
            );
        Dialog::new("confirm", confirm.title.clone())
            .open(true)
            .description(confirm.detail.clone())
            .width(420.0)
            .child(buttons)
            .on_close(|s: &mut State| s.ui.confirm = None)
            .build(k, layer);
    }
    let mut region = ToastRegion::new();
    let mut any = false;
    for item in s.ui.toasts.visible() {
        any = true;
        let id = item.id;
        let (icon, color) = match item.tone {
            Tone::Info => (&icons::INFO, k.c.icon_base),
            Tone::Success => (&icons::CIRCLE_CHECK, k.c.success.icon),
            Tone::Error => (&icons::CIRCLE_ALERT, k.c.danger.icon),
        };
        region = region.toast(
            Toast::new(format!("toast-{id}"), item.title.clone())
                .lead(rune::icon(icon, 16.0).color(color))
                .on_close(move |s: &mut State| s.ui.toasts.dismiss(id))
                .build(k),
        );
    }
    if any {
        layer.push(region.build(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_toast_replaces_itself_and_the_oldest_makes_room() {
        let mut toasts = Toasts::default();
        for title in ["a", "b", "b", "c", "d", "e"] {
            toasts.info(title);
        }
        let titles: Vec<_> = toasts.visible().map(|item| item.title.as_str()).collect();
        assert_eq!(titles, ["b", "c", "d", "e"]);
    }
}
