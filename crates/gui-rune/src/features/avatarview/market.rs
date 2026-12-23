//! The marketplace listings that sell the avatar, with what I own marked.

use std::collections::BTreeSet;

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Badge, Kit};
use serde_json::Value;

use super::actions;
use super::model::{Avatar, Listing, field};
use super::widgets::{heading, note, small};
use crate::features::avatars::answer;
use crate::i18n;
use crate::state::State;

const PAGE: i32 = 100;

/// Reads my purchases, page by page, so owned listings can be marked.
pub fn load(s: &mut State, offset: i32) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let generation = s.features.avatarview.generation;
    let buyer = me.clone();
    s.backend.call(
        "app__vrchat_economy_purchases_get",
        move |host| async move {
            let response = host
                .vrchat_remote()
                .economy_purchases(buyer, PAGE, offset)
                .await
                .map_err(|error| error.to_string())?;
            answer(response.status, &response.data)
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.avatarview.is(generation) {
                return;
            }
            // Without the purchases nothing is marked; the listings still show.
            let Ok(body) = result else {
                return;
            };
            let rows = body
                .get("purchases")
                .unwrap_or(&body)
                .as_array()
                .cloned()
                .unwrap_or_default();
            s.features.avatarview.local.owned.extend(owned(&rows, &me));
            if rows.len() >= PAGE as usize && offset < 2000 {
                load(s, offset + PAGE);
            }
        },
    );
}

/// The listing and product IDs of `me`'s purchases still in force.
pub fn owned(purchases: &[Value], me: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mine = purchases.iter().filter(|it| {
        it.get("purchaseActive").and_then(Value::as_bool) == Some(true) && field(it, "buyerId") == me
    });
    for purchase in mine {
        ids.insert(field(purchase, "listingId").to_owned());
        let products = purchase.get("products").and_then(Value::as_array);
        for product in products.into_iter().flatten() {
            ids.insert(field(product, "id").to_owned());
        }
    }
    ids.remove("");
    ids
}

/// `1200` as `1,200V`.
pub fn credits(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::from(if amount < 0 { "-" } else { "" });
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out.push('V');
    out
}

pub fn term(listing: &Listing) -> String {
    if let Some((count, unit)) = &listing.duration {
        let known = unit.to_lowercase();
        let known = known.strip_suffix('s').unwrap_or(&known);
        let length = if ["day", "week", "month", "year"].contains(&known) {
            let count = usize::try_from(*count).unwrap_or(0);
            i18n::plural(&format!("economy.duration.{known}"), count)
        } else {
            format!("{count} {unit}")
        };
        return i18n::display_with("economy.subscription_term", &[("duration", &length)]);
    }
    match listing.kind.as_str() {
        "" | "permanent" => i18n::display("economy.permanent"),
        other => other.to_owned(),
    }
}

fn line(s: &State, k: &Kit, avatar: &Avatar, listing: &Listing) -> El {
    let frame = el().size(48.0, 48.0).radius(6.0).fill(k.c.surface_raised);
    let picture = match s.ui.images.get(&s.backend, &listing.image, 48.0) {
        Some(pixels) => frame.clip_rounded(6.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => frame,
    };
    let price = if listing.price <= 0 {
        i18n::display("economy.free")
    } else {
        credits(listing.price)
    };
    let mut words = col()
        .grow(1.0)
        .min_w(0.0)
        .items_start()
        .gap(2.0)
        .child(text(listing.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).wrap().w_full())
        .child(note(k, &term(listing)));
    if !listing.description.is_empty() {
        words = words.child(note(k, &listing.description).max_lines(2));
    }
    words = words.child(text(price).font(k.ty.small_medium).color(k.c.text_base));
    let plus = listing.plus_price.filter(|plus| listing.price > 0 && *plus != listing.price);
    if let Some(plus) = plus {
        let plus = credits(plus);
        words = words.child(note(
            k,
            &i18n::display_with("economy.vrc_plus_price", &[("price", &plus)]),
        ));
    }
    let mine = &s.features.avatarview.local.owned;
    if mine.contains(&listing.id) || mine.contains(field(&avatar.raw, "productId")) {
        words = words.child(Badge::new(i18n::display("economy.owned")).build(k));
    }
    row().w_full().gap(8.0).items_start().child(picture).child(words)
}

pub fn view(s: &State, k: &Kit, avatar: &Avatar, listings: &[Listing]) -> El {
    let mut block = col()
        .key("avatar-store")
        .w_full()
        .gap(8.0)
        .child(heading(k, &i18n::display("economy.store_header")));
    for listing in listings {
        block = block.child(line(s, k, avatar, listing));
    }
    let url = crate::vrchatweburls::avatar_url(&avatar.row.id);
    if !url.is_empty() {
        block = block.child(row().child(small(
            k,
            "avatar-store-website",
            i18n::display("common.actions.view_on_website"),
            move |s, tx| actions::open_url(s, tx, &url),
        )));
    }
    block
}
