//! Toasts and the one confirm dialog every feature shares.

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rune::{El, Tx, row, spacer};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, ToastRegion};

use crate::state::State;

/// How long a toast stays.
pub const TOAST_LIFE: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: u64,
    pub tone: Tone,
    pub title: String,
    pub until: Instant,
    /// The one thing that can be done about it, such as taking it back.
    pub action: Option<Action>,
}

/// A button on a toast.
#[derive(Clone)]
pub struct Action {
    pub(super) label: String,
    pub(super) act: Act,
}

impl fmt::Debug for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Action").field("label", &self.label).finish()
    }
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

    /// News that takes the place of the toast `old`, so that quick steps don't pile up.
    pub fn info_instead(&mut self, old: u64, title: impl Into<String>) -> u64 {
        self.dismiss(old);
        self.push(Tone::Info, title.into());
        self.next
    }

    pub fn success(&mut self, title: impl Into<String>) {
        self.push(Tone::Success, title.into());
    }

    /// Something went through only in part.
    pub fn warning(&mut self, title: impl Into<String>) {
        self.push(Tone::Warning, title.into());
    }

    /// Say what failed and what to do about it.
    pub fn error(&mut self, title: impl Into<String>) {
        self.push(Tone::Error, title.into());
    }

    /// News with a button, for as long as `life`. Pressing it also takes the
    /// toast away. Unlike the others, two with the same title both stay.
    pub fn action(
        &mut self,
        title: impl Into<String>,
        label: impl Into<String>,
        life: Duration,
        act: impl Fn(&mut State, &mut Tx) + Send + Sync + 'static,
    ) {
        let action = Action { label: label.into(), act: Arc::new(act) };
        self.insert(Tone::Info, title.into(), life, Some(action));
    }

    /// A warning with a button that stays up; the id takes it down again.
    pub fn warning_action(
        &mut self,
        title: impl Into<String>,
        label: impl Into<String>,
        act: impl Fn(&mut State, &mut Tx) + Send + Sync + 'static,
    ) -> u64 {
        let action = Action { label: label.into(), act: Arc::new(act) };
        let day = Duration::from_secs(60 * 60 * 24);
        self.insert(Tone::Warning, title.into(), day, Some(action));
        self.next
    }

    /// The toasts still on screen, oldest first.
    pub fn visible(&self) -> impl Iterator<Item = &Item> {
        let now = Instant::now();
        self.items.iter().filter(move |item| item.until > now)
    }

    fn push(&mut self, tone: Tone, title: String) {
        let title = super::prose::news_words(&title);
        self.items.retain(|item| item.action.is_some() || item.title != title);
        self.insert(tone, title, TOAST_LIFE, None);
    }

    fn insert(&mut self, tone: Tone, title: String, life: Duration, action: Option<Action>) {
        let title = super::prose::news_words(&title);
        let now = Instant::now();
        self.items.retain(|item| item.until > now);
        if self.items.len() >= 4 {
            self.items.remove(0);
        }
        self.next += 1;
        self.items.push(Item { id: self.next, tone, title, until: now + life, action });
    }

    pub(crate) fn dismiss(&mut self, id: u64) {
        self.items.retain(|item| item.id != id);
    }
}

pub(super) type Act = Arc<dyn Fn(&mut State, &mut Tx) + Send + Sync>;

/// A question before something that cannot be undone.
#[derive(Clone)]
pub struct Confirm {
    title: String,
    pub(crate) detail: String,
    action: String,
    danger: bool,
    /// Something to read, with nothing to cancel.
    notice: bool,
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
            title: super::prose::heading_words(&title.into()),
            detail: detail.into(),
            action: action.into(),
            danger: false,
            notice: false,
            act: Arc::new(act),
        }
    }

    /// Something the user must read: one button that closes it.
    #[must_use]
    pub fn notice(title: impl Into<String>, detail: impl Into<String>) -> Self {
        let ok = crate::i18n::display("dialog.alertdialog.ok");
        Self { notice: true, ..Self::new(title, detail, ok, |_, _| {}) }
    }

    /// Marks the action as one that destroys something.
    #[must_use]
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// One stack at the bottom right, above the status bar: waiting cards, then news.
/// A modal panel draws it inside itself, so its buttons can still be pressed.
pub(crate) fn toasts(s: &State, k: &Kit) -> Option<El> {
    let mut region = ToastRegion::new();
    if crate::shell::is_phone(s) {
        // In the middle, and clear of the bars a thumb is after.
        let side = ((crate::shell::window_width(s) - super::toast::WIDTH) / 2.0).max(0.0);
        region = region.pin(None, None, Some(side), Some(crate::shell::phone_bars(s) + 12.0));
    }
    let cards = crate::features::maintenance::notice_cards(s, k);
    let mut any = !cards.is_empty();
    for card in cards {
        region = region.toast(card);
    }
    for item in s.ui.toasts.visible() {
        any = true;
        region = region.toast(super::toast::build(item, k));
    }
    any.then(|| region.build(k))
}

/// Draws the confirm dialog and the toasts over everything else.
pub fn build(s: &State, k: &Kit, layer: &mut Vec<El>) {
    if let Some(confirm) = &s.ui.confirm {
        let act = Rc::new(Arc::clone(&confirm.act));
        let variant = if confirm.danger { ButtonVariant::Danger } else { ButtonVariant::Contrast };
        let buttons = row()
            .w_full()
            .px(16.0)
            .pb(16.0)
            .gap(8.0)
            .child(spacer())
            .children((!confirm.notice).then(|| {
                Button::new(crate::i18n::display("common.actions.cancel"))
                    .variant(ButtonVariant::Neutral)
                    .on_press(|s: &mut State| s.ui.confirm = None)
                    .build(k)
                    .key("confirm-cancel")
            }))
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
            .fit()
            .child(buttons)
            .on_close(|s: &mut State| s.ui.confirm = None)
            .build(k, layer);
    }
    layer.extend(toasts(s, k));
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
