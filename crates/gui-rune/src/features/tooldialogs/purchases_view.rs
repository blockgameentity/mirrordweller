//! The purchase history dialog.

use std::borrow::Cow;

use rune::{El, SurfaceFit, col, el, row, text};
use rune_kit::{Kit, SegmentedControl};

use super::frame::{Frame, note, select, waiting, with, words};
use super::purchases;
use super::purchases_model::{credits, date};
use crate::entitydialog::Kind;
use crate::state::State;
use crate::store::Load;

const PURCHASE_ROW: f32 = 66.0;
const TRANSACTION_ROW: f32 = 66.0;
const HEIGHT: f32 = 360.0;

pub(super) fn dialog(s: &State, k: &Kit, layer: &mut Vec<El>) {
    let data = &s.features.tooldialogs.purchases;
    let transactions = data.show_transactions;
    let tabs = [
        words("dialog.purchase_history.purchases"),
        words("dialog.purchase_history.transactions"),
    ];
    let tabs: Vec<&str> = tabs.iter().map(String::as_str).collect();
    let mut bar = row().w_full().gap(8.0).items_center().child(
        SegmentedControl::new(&tabs, Some(usize::from(transactions)))
            .fit()
            .on_pick(|s: &mut State, index, _tx| purchases::show(s, index == 1))
            .build(k)
            .key("purchase-tabs"),
    );
    // On a phone the types go under the tabs.
    let phone = crate::ui::phone();
    let mut under = None;
    let kinds = data.kinds();
    if !transactions && kinds.len() > 1 {
        let mut items = vec![(String::new(), words("dialog.purchase_history.all_types"))];
        items.extend(kinds.iter().map(|kind| (kind.clone(), kind_name(kind))));
        let types = select(
            s,
            k,
            layer,
            "purchase-type",
            &words("dialog.purchase_history.all_types"),
            160.0,
            items,
            &data.kind,
            |s, kind, _tx| s.features.tooldialogs.purchases.kind = kind,
        );
        if phone {
            under = Some(types);
        } else {
            bar = bar.child(types);
        }
    }
    bar = bar.child(rune::spacer()).child(crate::ui::refresh_button(
        k,
        "purchase-refresh",
        matches!(data.load, Load::Loading) || matches!(data.transactions_load, Load::Loading),
        |s, _tx| purchases::refresh(s),
    ));

    let (load, count) = if transactions {
        (&data.transactions_load, data.transactions.len())
    } else {
        (&data.load, data.shown().count())
    };
    let content = match load {
        Load::Idle | Load::Loading => waiting(k, HEIGHT),
        Load::Failed(error) => message(k, &words("dialog.purchase_history.failed_to_load"), error),
        Load::Ready if count == 0 => {
            let key = if transactions {
                "dialog.purchase_history.empty_transactions"
            } else {
                "dialog.purchase_history.empty_purchases"
            };
            message(k, &words(key), "")
        }
        Load::Ready if transactions => list(k, "purchase-transactions", count, true),
        Load::Ready => list(k, "purchase-list", count, false),
    };

    Frame {
        key: "purchase-history",
        title: words("dialog.purchase_history.header"),
        detail: Some(words("dialog.purchase_history.description")),
        width: 640.0,
        body: [Some(bar), under, Some(content)].into_iter().flatten().collect(),
        footer: Vec::new(),
    }
    .build(k, layer);
}

fn message(k: &Kit, title: &str, detail: &str) -> El {
    let mut body = col()
        .items_center()
        .gap(6.0)
        .max_w(360.0)
        .child(text(title.to_owned()).font(k.ty.ui_medium).color(k.c.text_base));
    if !detail.is_empty() {
        body = body.child(note(k, detail));
    }
    el().w_full().h(HEIGHT).shrink().center().child(body)
}

fn list(k: &Kit, key: &'static str, count: usize, transactions: bool) -> El {
    let height = if transactions { TRANSACTION_ROW } else { PURCHASE_ROW };
    let kit = k.clone();
    let rows = crate::ui::rows(
        key,
        count,
        height,
        |_, index| Cow::from(index.to_string()),
        move |s, index| {
            let data = &s.features.tooldialogs.purchases;
            if transactions {
                transaction_row(s, &kit, index)
            } else {
                purchase_row(s, &kit, index)
            }
            .key(format!("row-{}-{index}", data.generation))
        },
    );
    el().w_full().h(HEIGHT.min(height * count as f32)).shrink().child(rows)
}

fn badge(k: &Kit, words: String) -> El {
    el().px(6.0)
        .py(1.0)
        .radius(4.0)
        .fill(k.c.surface_raised)
        .child(text(words).font(k.ty.small).color(k.c.text_muted))
}

fn line(k: &Kit, words: String) -> El {
    text(words).font(k.ty.small).color(k.c.text_muted).truncate().w_full()
}

fn purchase_row(s: &State, k: &Kit, index: usize) -> El {
    let Some(item) = s.features.tooldialogs.purchases.shown().nth(index) else {
        return el();
    };
    let picture = match s.ui.images.get(&s.backend, &item.image, 40.0) {
        Some(pixels) => el().size(40.0, 40.0).radius(6.0).pixels_fit(&pixels, SurfaceFit::Fill),
        None => el().size(40.0, 40.0).radius(6.0).fill(k.c.surface_raised),
    };
    let color = if item.inactive { k.c.text_muted } else { k.c.text_base };
    let mut title = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(item.name.clone()).font(k.ty.ui_medium).color(color).truncate().shrink().min_w(0.0));
    let marks = [(item.gift, "gift"), (item.inactive, "inactive")];
    let mut marks: Vec<String> = marks
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, key)| words(&format!("dialog.purchase_history.{key}")))
        .collect();
    // On a phone the name needs the room, and the marks go with the other facts.
    if !crate::ui::phone() {
        title = title.children(marks.drain(..).map(|mark| badge(k, mark)));
    }
    let seller = if item.seller.is_empty() {
        String::new()
    } else {
        with("dialog.purchase_history.seller", &[("name", &item.seller)])
    };
    marks.extend([kind_name(&item.kind), seller]);
    marks.retain(|part| !part.is_empty());
    let mut when = date(&item.date);
    if !item.ends.is_empty() {
        when = format!(
            "{when} · {}",
            with("dialog.purchase_history.ends", &[("date", &date(&item.ends))])
        );
    }
    let price = if item.price > 0 { credits(item.price) } else { words("economy.free") };
    row()
        .w_full()
        .h(PURCHASE_ROW)
        .gap(12.0)
        .items_center()
        .child(picture)
        .child(
            col()
                .grow(1.0)
                .w(0.0)
                .gap(1.0)
                .child(title)
                .child(line(k, marks.join(" · ")))
                .child(line(k, when)),
        )
        .child(text(price).font(k.ty.ui_medium).color(k.c.text_base))
}

/// The service says "permanent" or "subscription", in small letters.
fn kind_name(kind: &str) -> String {
    match kind {
        "permanent" => words("economy.permanent"),
        "subscription" => crate::i18n::t("ui.purchases.subscription", "Subscription"),
        kind => crate::i18n::humanise(kind),
    }
}

fn party(k: &Kit, key: &str, label: &str, user: &(String, String)) -> Option<El> {
    let (id, name) = user;
    if name.is_empty() {
        return None;
    }
    let mut person = text(name.clone()).font(k.ty.small).color(k.c.text_base);
    if !id.is_empty() {
        let (id, name) = (id.clone(), name.clone());
        person = person.key(key.to_owned()).role("button").on_press_tx(move |s: &mut State, tx| {
            super::close(s);
            crate::shell::inspect(s, Kind::User, &id, &name, tx);
        });
    }
    Some(
        row()
            .gap(4.0)
            .child(text(words(label)).font(k.ty.small).color(k.c.text_muted))
            .child(person),
    )
}

fn transaction_row(s: &State, k: &Kit, index: usize) -> El {
    let Some(item) = s.features.tooldialogs.purchases.transactions.get(index) else {
        return el();
    };
    let mut title = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(text(item.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate().shrink().min_w(0.0));
    if !item.reason.is_empty() {
        title = title.child(badge(k, item.reason.clone()));
    }
    let parties = row()
        .w_full()
        .gap(10.0)
        .children(party(k, "from", "dialog.purchase_history.from", &item.from))
        .children(party(k, "to", "dialog.purchase_history.to", &item.to));
    let mut when = date(&item.date);
    if !item.platform.is_empty() {
        when = format!("{when} · {}", item.platform);
    }
    let gained = item.amount > 0;
    let amount = format!("{}{}", if gained { "+" } else { "" }, credits(item.amount));
    let color = if gained { k.c.success.fg } else { k.c.text_base };
    let mut money =
        col().items_end().gap(2.0).child(text(amount).font(k.ty.ui_medium).color(color));
    if let Some(balance) = item.balance {
        money = money.child(
            text(with("dialog.purchase_history.balance", &[("value", &credits(balance))]))
                .font(k.ty.small)
                .color(k.c.text_muted),
        );
    }
    row()
        .w_full()
        .h(TRANSACTION_ROW)
        .gap(12.0)
        .items_center()
        .child(
            col().grow(1.0).w(0.0).gap(1.0).child(title).child(parties).child(line(k, when)),
        )
        .child(money)
}
