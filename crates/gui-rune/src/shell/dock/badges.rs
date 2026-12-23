//! How somebody stands to the signed-in user, as the hover card's badges.

use rune::{El, Icon, icon, row, text};
use rune_kit::Kit;
use serde_json::Value;

use crate::i18n;
use crate::ui::icons;

#[derive(Debug, Clone, Copy, Default)]
pub struct Standing {
    pub myself: bool,
    pub friend: bool,
    pub blocked: bool,
    pub muted: bool,
    pub avatar_hidden: bool,
}

/// `(glyph, label key, whether it warns)`, in React's order.
fn of(standing: Standing, profile: &Value) -> Vec<(&'static Icon, &'static str, bool)> {
    if standing.myself {
        return Vec::new();
    }
    let status = profile["friendRequestStatus"].as_str().unwrap_or_default().to_lowercase();
    let incoming = profile["incomingRequest"] == true || status.contains("incoming");
    let outgoing = profile["outgoingRequest"] == true || status.contains("outgoing");
    let mut out = Vec::new();
    if standing.friend {
        out.push((&icons::USER_CHECK, "dialog.user.relationship.friend", false));
    } else if incoming {
        out.push((&icons::USER_PLUS, "dialog.user.relationship.request_received", false));
    } else if outgoing {
        out.push((&icons::SEND, "dialog.user.relationship.request_sent", false));
    }
    let flags = [
        (standing.blocked, &icons::BAN, "dialog.user.error.blocked", true),
        (standing.muted, &icons::VOLUME_X, "dialog.user.label.muted", true),
        (standing.avatar_hidden, &icons::EYE_OFF, "dialog.user.relationship.avatar_hidden", false),
    ];
    out.extend(flags.into_iter().filter(|it| it.0).map(|(_, glyph, key, warns)| (glyph, key, warns)));
    out
}

pub fn row_of(k: &Kit, standing: Standing, profile: &Value) -> Option<El> {
    let badges = of(standing, profile);
    (!badges.is_empty()).then(|| {
        row().key("hover-badges").w_full().gap(6.0).flex_wrap().children(badges.into_iter().map(
            |(glyph, key, warns)| {
                let color = if warns { k.c.danger.icon } else { k.c.text_muted };
                row()
                    .key(key)
                    .px(6.0)
                    .h(20.0)
                    .gap(4.0)
                    .items_center()
                    .radius(4.0)
                    .border(1.0, k.c.border_muted)
                    .child(icon(glyph, 12.0).color(color))
                    .child(text(i18n::display(key)).font(k.ty.small).color(color))
            },
        ))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_friend_outranks_a_request_and_oneself_has_none() {
        let keys = |standing, profile| of(standing, &profile).iter().map(|it| it.1).collect::<Vec<_>>();
        let request = json!({ "friendRequestStatus": "incoming" });
        let friend = Standing { friend: true, muted: true, ..Standing::default() };
        assert_eq!(
            keys(friend, request.clone()),
            ["dialog.user.relationship.friend", "dialog.user.label.muted"],
        );
        assert_eq!(keys(Standing::default(), request.clone()), ["dialog.user.relationship.request_received"]);
        assert!(keys(Standing { myself: true, ..friend }, request).is_empty());
    }
}
