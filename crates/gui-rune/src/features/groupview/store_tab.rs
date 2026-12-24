//! What the group sells, read only, with what the user already owns marked.

use std::collections::BTreeSet;

use rune::{El, col, row, text};
use rune_kit::{Badge, ButtonVariant, Kit, Spinner};
use serde_json::Value;

use super::model::{first, list, str_of, strings};
use super::widgets::{button, note, problem, scroller};
use super::head;
use crate::i18n;
use crate::state::State;
use crate::store::Load;

#[derive(Debug, Clone, Default)]
pub struct Store {
    pub load: Load,
    pub listings: Vec<Value>,
    pub owned_listings: BTreeSet<String>,
    pub owned_products: BTreeSet<String>,
}

const PAGE: i32 = 50;

pub fn ensure(s: &mut State) {
    if s.features.groupview.store.load == Load::Idle {
        reload(s);
    }
}

fn reload(s: &mut State) {
    s.features.groupview.store.load = Load::Loading;
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let store = str_of(&s.features.groupview.profile, "storeId").to_owned();
    s.backend.call(
        "app__vrchat_economy_store_get",
        move |host| async move { super::api::unwrap(host.vrchat_remote().economy_store(store).await) },
        move |s, result: Result<Value, String>, _| {
            if !s.features.groupview.is(&id, generation) {
                return;
            }
            match result {
                Ok(body) => {
                    let listings = list(body, "listings");
                    let any = !listings.is_empty();
                    s.features.groupview.store.listings = listings;
                    s.features.groupview.store.load = Load::Ready;
                    if any {
                        purchases(s, 0);
                    }
                }
                Err(error) => s.features.groupview.store.load = Load::Failed(error),
            }
        },
    );
}

fn purchases(s: &mut State, offset: i32) {
    let me = s.store.me().to_owned();
    if me.is_empty() {
        return;
    }
    let (id, generation) = (s.features.groupview.id.clone(), s.features.groupview.generation);
    let buyer = me.clone();
    s.backend.call(
        "app__vrchat_economy_purchases_get",
        move |host| async move {
            super::api::unwrap(host.vrchat_remote().economy_purchases(buyer, PAGE, offset).await)
        },
        move |s, result: Result<Value, String>, _| {
            if !s.features.groupview.is(&id, generation) {
                return;
            }
            // Without the purchases nothing is marked; the listings still show.
            let Ok(body) = result else {
                return;
            };
            let rows = list(body, "purchases");
            let (listings, products) = owned(&rows, &me);
            s.features.groupview.store.owned_listings.extend(listings);
            s.features.groupview.store.owned_products.extend(products);
            if rows.len() >= PAGE as usize && offset < 2000 {
                purchases(s, offset + PAGE);
            }
        },
    );
}

/// The listing and product ids of `me`'s purchases still in force.
pub fn owned(purchases: &[Value], me: &str) -> (Vec<String>, Vec<String>) {
    let mine = purchases
        .iter()
        .filter(|it| it["purchaseActive"].as_bool() == Some(true) && str_of(it, "buyerId") == me);
    let (mut listings, mut products) = (Vec::new(), Vec::new());
    for purchase in mine {
        let listing = str_of(purchase, "listingId");
        if !listing.is_empty() {
            listings.push(listing.to_owned());
        }
        for product in purchase["products"].as_array().into_iter().flatten() {
            if !str_of(product, "id").is_empty() {
                products.push(str_of(product, "id").to_owned());
            }
        }
    }
    (listings, products)
}

fn credits(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    format!("{out}V")
}

pub fn price(listing: &Value) -> String {
    let price = listing["priceTokens"].as_u64().unwrap_or(0);
    if price == 0 {
        return i18n::display("economy.free");
    }
    let mut label = credits(price);
    if let Some(plus) = listing["vrcPlusDiscountPrice"].as_u64().filter(|plus| *plus != price) {
        label = format!("{label} · {}", i18n::display_with("economy.vrc_plus_price", &[("price", &credits(plus))]));
    }
    label
}

pub fn term(listing: &Value) -> String {
    let duration = listing["duration"].as_u64().unwrap_or(0);
    let kind = str_of(listing, "durationType");
    if duration > 0 && !kind.is_empty() {
        let unit = kind.to_lowercase().trim_end_matches('s').to_owned();
        let length = if ["day", "week", "month", "year"].contains(&unit.as_str()) {
            let form = if duration == 1 { "one" } else { "other" };
            i18n::display_with(&format!("economy.duration.{unit}_{form}"), &[("count", &duration.to_string())])
        } else {
            format!("{duration} {kind}")
        };
        return i18n::display_with("economy.subscription_term", &[("duration", &length)]);
    }
    match str_of(listing, "listingType") {
        "" | "permanent" => i18n::display("economy.permanent"),
        other => other.to_owned(),
    }
}

fn image_url(listing: &Value) -> String {
    let url = str_of(listing, "imageUrl");
    if !url.is_empty() {
        return url.to_owned();
    }
    match str_of(listing, "imageId") {
        "" => String::new(),
        id => format!("https://api.vrchat.cloud/api/1/file/{id}/1"),
    }
}

fn card(s: &State, k: &Kit, at: usize, listing: &Value) -> El {
    let store = &s.features.groupview.store;
    let id = first(listing, &["listingId", "id"]);
    let owned = store.owned_listings.contains(id)
        || strings(&listing["productIds"]).iter().any(|it| store.owned_products.contains(it));
    let name = match str_of(listing, "displayName") {
        "" => id,
        name => name,
    };
    let mut words = col()
        .grow(1.0)
        .w(0.0)
        .gap(2.0)
        .child(text(name.to_owned()).font(k.ty.ui_medium).color(k.c.text_base).wrap())
        .child(note(k, &term(listing)));
    let description = str_of(listing, "description");
    if !description.is_empty() {
        words = words.child(note(k, description));
    }
    words = words.child(note(k, &price(listing)));
    if owned {
        words = words.child(row().child(Badge::new(i18n::display("economy.owned")).build(k)));
    }
    row()
        .key(format!("listing-{at}"))
        .w_full()
        .py(8.0)
        .gap(10.0)
        .items_start()
        .child(head::picture(s, k, &image_url(listing), 64.0, 64.0))
        .child(words)
}

pub fn view(s: &State, k: &Kit, pad: f32) -> El {
    let store = &s.features.groupview.store;
    let bar = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(note(k, &i18n::display("economy.store_read_only_hint")).grow(1.0).w(0.0))
        .child(button(k, "store-refresh", &i18n::display("common.actions.refresh"), ButtonVariant::Neutral, |s, _| {
            reload(s);
        }));
    let mut body = col().gap(4.0).child(bar);
    body = match &store.load {
        Load::Idle | Load::Loading => body.child(Spinner::new().build(k)),
        Load::Failed(error) => body
            .child(note(k, &i18n::display("economy.store_failed_to_load")))
            .child(problem(k, error)),
        Load::Ready if store.listings.is_empty() => body.child(note(k, &i18n::display("economy.store_empty"))),
        Load::Ready => body.children(store.listings.iter().enumerate().map(|(at, it)| card(s, k, at, it))),
    };
    scroller("group-store", pad, body)
}
