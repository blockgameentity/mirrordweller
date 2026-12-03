use super::*;

impl Chat {
    /// `openSession`: the session becomes active and its title is remembered.
    pub fn open_session(&mut self, id: &str) {
        if self.sessions.iter().any(|session| session.id == id) {
            self.active = id.to_owned();
        }
    }

    /// `sendMessage`: the draft goes to the transcript, encoded mentions and
    /// all, and the draft clears.
    pub fn send(&mut self, mentions: &[(String, EntityKind, String)]) {
        let text = self.draft.text.trim().to_owned();
        if text.is_empty() || self.busy {
            return;
        }
        self.transcript
            .push((true, encode_mentions(&text, mentions)));
        self.draft = TextEdit::default();
    }

    /// `cancelActiveTurn`.
    pub fn cancel(&mut self) {
        self.busy = false;
    }

    /// The sidebar's buckets, from the session list.
    #[must_use]
    pub fn groups(&self) -> Vec<(GroupKey, Vec<Session>)> {
        group_sessions(&self.sessions, self.today_start)
    }

    /// The health the header dot shows.
    #[must_use]
    pub fn header_health(&self) -> Health {
        self.health.resolve(self.has_endpoint)
    }
}

pub(super) fn dot(p: &Palette, health: Health) -> El {
    let colour = match health {
        Health::Ok => p.accent,
        Health::Checking | Health::Error => p.theme.text_secondary,
        Health::Unconfigured => p.theme.control_off,
    };
    el()
        .key(format!("assistant-health-{}", health.key()))
        .role("img")
        .label(health.key().to_owned())
        .size(8.0, 8.0)
        .radius(4.0)
        .fill(colour)
}

/// The session sidebar: one heading per non-empty bucket.
pub(super) fn sidebar(s: &crate::State, p: &Palette) -> El {
    let chat = &s.assistant;
    let mut list = col()
        .key("assistant-sessions")
        .w(200.0)
        .gap(1.0)
        .padding(space::S1)
        .fill(p.theme.bg)
        .border(1.0, p.theme.separator);
    let mut listed = 0usize;
    for (key, sessions) in chat.groups() {
        list = list.child(crate::components::section_header(
            p,
            &format!("assistant-group-{}", key.key()),
            key.key(),
        ));
        for session in sessions {
            listed += 1;
            let active = session.id == chat.active;
            let id = session.id.clone();
            list = list.child(
                text(session.title.clone())
                    .key(format!("assistant-session-{}", session.id))
                    .role("button")
                    .label(session.title.clone())
                    .checked(active)
                    .focusable(true)
                    .padding(space::S1)
                    .radius(radius::SM)
                    .font(type_::LABEL)
                    .fill(if active { p.theme.hover } else { p.theme.card })
                    .color(if active { p.accent } else { p.theme.text })
                    .on_press(move |s: &mut crate::State| s.assistant.open_session(&id)),
            );
        }
    }
    if listed == 0 {
        list = list.child(
            text(crate::i18n::display("assistant.no_sessions"))
                .key("assistant-sessions-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    list
}

/// The transcript: the turns, with mentions shown by name.
pub(super) fn transcript(s: &crate::State, p: &Palette) -> El {
    let chat = &s.assistant;
    let mut list = col().key("assistant-transcript").w_full().grow(1.0).gap(space::S1);
    let turns = chat.transcript.len();
    for (index, (from_user, body)) in chat.transcript.iter().enumerate() {
        let shown: String = split_mentions(body)
            .into_iter()
            .map(|segment| match segment {
                Segment::Text(text) => text,
                Segment::Mention { name, .. } => format!("@{name}"),
            })
            .collect();
        list = list.child(
            text(shown)
                .key(format!("assistant-turn-{index}"))
                .font(type_::LABEL)
                .color(if *from_user { p.theme.text } else { p.theme.text_secondary })
                .padding(space::S1)
                .radius(radius::SM)
                .fill(if *from_user { p.theme.card } else { p.theme.bg }),
        );
    }
    if turns == 0 {
        list = list.child(
            text(crate::i18n::display("assistant.empty"))
                .key("assistant-transcript-empty")
                .font(type_::LABEL)
                .color(p.theme.text_secondary),
        );
    }
    list
}

/// The dialog: the header, the sidebar, the transcript and the composer.
#[must_use]
pub fn dialog(s: &crate::State, p: &Palette) -> El {
    let chat = &s.assistant;
    let health = chat.header_health();
    let mut body = row()
        .key("assistant-dialog")
        .w(720.0)
        .h(520.0)
        .min_h(0.0)
        .gap(0.0)
        .radius(radius::MD)
        .fill(p.theme.card)
        .border(1.0, p.theme.card_border)
        .child(sidebar(s, p))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .gap(space::S1)
                .padding(space::S2)
                .child(
                    row()
                        .key("assistant-header")
                        .w_full()
                        .items_center()
                        .gap(space::S1)
                        .child(
                            text(crate::i18n::display("assistant.title"))
                                .font(type_::TITLE)
                                .color(p.theme.text),
                        )
                        .child(dot(p, health))
                        .child(
                            text(crate::i18n::display("assistant.entity_panel"))
                                .key("assistant-entity-toggle")
                                .role("button")
                                .label(crate::i18n::display("assistant.entity_panel"))
                                .checked(chat.entity_panel_open)
                                .focusable(true)
                                .font(type_::MONO_CAPTION)
                                .color(p.theme.text_secondary)
                                .on_press(|s: &mut crate::State| {
                                    s.assistant.entity_panel_open = !s.assistant.entity_panel_open;
                                }),
                        ),
                )
                .child(transcript(s, p))
                .child(
                    row()
                        .key("assistant-composer")
                        .w_full()
                        .gap(space::S1)
                        .items_center()
                        .child(
                            text_input(&chat.draft, TextStyle::new(13.0, 400.0))
                                .key("assistant-draft")
                                .label(crate::i18n::display("assistant.composer"))
                                .single_line()
                                .grow(1.0)
                                .padding(space::S1)
                                .radius(radius::SM)
                                .fill(p.theme.bg)
                                .color(p.theme.text)
                                .placeholder(crate::i18n::display("assistant.composer"), p.theme.text_secondary)
                                .on_edit(|s: &mut crate::State| &mut s.assistant.draft),
                        )
                        .child(
                            text(crate::i18n::display("assistant.send"))
                                .key("assistant-send")
                                .role("button")
                                .label(crate::i18n::display("assistant.send"))
                                .focusable(!chat.busy)
                                .padding(space::S1)
                                .radius(radius::SM)
                                .font(type_::LABEL)
                                .color(p.theme.text)
                                .on_press(|s: &mut crate::State| s.assistant.send(&[])),
                        )
                        .child(
                            text(crate::i18n::display("assistant.stop"))
                                .key("assistant-cancel")
                                .role("button")
                                .label(crate::i18n::display("assistant.cancel"))
                                .focusable(chat.busy)
                                .padding(space::S1)
                                .radius(radius::SM)
                                .font(type_::LABEL)
                                .color(p.theme.text_secondary)
                                .on_press(|s: &mut crate::State| s.assistant.cancel()),
                        ),
                ),
        );
    if chat.entity_panel_open {
        // The panel is the fourth column, as `ResizablePanel` puts it.
        body = body.child(
            col()
                .key("assistant-entity-panel")
                .w(200.0)
                .padding(space::S2)
                .gap(space::S1)
                .fill(p.theme.bg)
                .border(1.0, p.theme.separator)
                .child(
                    text(crate::i18n::display("assistant.entities"))
                        .font(type_::SECTION)
                        .color(p.theme.text_secondary),
                ),
        );
    }
    body
}

#[cfg(test)]
#[path = "assistant_tests.rs"]
mod tests;
