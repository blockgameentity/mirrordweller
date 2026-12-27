# Mirrordweller desktop interface

The interface is written in Rust and drawn with Rune. This file says how it
looks and where things live. It replaced a React app; where comments say what
"React" did, they explain a stored format or a behaviour users already know.

## What was wrong, and the rule that fixes it

1. _Fourteen pages named after database tables_ (Feed, Game Log, Friend Log,
   Instance History and Browse History are all "history"). → Eight sections
   named after things: Now, Timeline, People, Worlds, Groups, Avatars, Media,
   Tools. A page is a tab of its section (`src/section.rs`).
2. _Looking someone up covered what you were doing_ with a modal. → A person,
   world, group or avatar opens in the dock on the right: call
   `shell::inspect(s, Kind::User, id, name, tx)`. Never build a modal for them.
3. _The main action hid behind "…"_. → Show the one or two actions people come
   for as labelled buttons (Join, Request invite, Invite). What is left that is worth
   one press is an icon (star, refresh, dismiss), the rest a "More" menu. A right click
   opens the same menu. A row never has three labelled buttons.

The layout is settled (chosen from nine mockups): sections on the left, the page in
the middle, friends or the open detail on the right. Refine it; do not replace it.

## Look

- Quiet neutral surfaces. Colour means something: the four status colours, a
  trust rank, danger, and the accent on the one thing to do next.
- One `Contrast`/`Submit` button per view at most. Others are `Neutral`,
  never `Ghost`: words without a frame do not look like a button. Destructive ones are `Danger` and ask through `s.ui.confirm`.
- Only `k.c.*` colours, `k.ty.*` type and `ui::status_color`. No literals.
- Rows, not cards, for anything people scan. Cards only for pictures (worlds,
  avatars, prints).
- Spacing steps: 2 4 6 8 12 16 20. Page side padding is
  `ui::edge()`: 20, and 12 on a phone (12 in the dock).
- Icons come from `ui::icons` (Lucide). Every icon-only button has `.label` and
  `.help`, and no frame: `ui::icon_button`, `ui::refresh_button`, `ui::more_button`.
- A detail's head has at most two labelled buttons (`ui::head_actions` moves the rest to
  "…"). "…" needs no tooltip, only a `.label`.
- Every entry of a menu has an icon, the same one for the same action everywhere. Menus,
  hover cards and the command palette lie on `ui::floating`.
- One action has one name and one icon in every menu: "View profile", "View world", "View group",
  "Join", "Invite yourself", "Request invite", "Send boop". What leads out of the app stands
  last, in this order: "Copy link", "View on website", "Copy ID".
- A group's own picture is drawn by `ui::sign`, which lays a light or dark ground under one that
  is partly clear and would vanish on the page.
- A group's sign is `BOXES`, a person's `USER`, several people `USERS`.
- What a page asks for again is asked with the refresh button beside its title, never in the
  filter bar.
- A setting that does nothing until another is on is left out until then (`depends_on`, or
  `settings/behind.rs`); the search still finds it and leads to the one that brings it.
- A menu lists at most eight things of a kind, the most useful first, and ends with "Show all".
- A menu opened at a point of the window from inside a dialog is added after the dialog, or the
  dialog covers it.
- A region or a language is always a flag, never a code: `ui::region_flag`, `location_flag`,
  `language_flags`. A sign language has a small hand beside its flag. The hover text names the
  country (`Germany · Deutsch`). In a list to pick from, the name stands beside its flag
  (`ui::language_picker`). VRChat's status page names its regions in words; the status bar takes
  them out for their flags.
- People are never drawn as buttons. Someone in a room is a `ui::detail::guest`: picture,
  name and how long they are there, without a frame. They still open their profile.
- A favourite is a gold filled star and a friend a heart, on every list: `ui::Affinity`,
  `ui::favorite_mark`. A star to press is an outline until it is on. An icon button with a colour
  of its own is `ui::tinted`: `.color` on a built button does not reach its icon.
- A table that would hide what matters past its edge becomes two-line rows, on a portrait screen
  as on a phone.
- Parts of a detail are told apart by `ui::divider`, rows of a list by a hairline.
- Sentence case. A button says what it does ("Save changes", then the toast says
  "Changes saved"). Errors say what went wrong and what to do. An empty page
  says how to fill it. A title, and a toast of one sentence, has no full stop: `Toasts` and
  `ui::empty` see to it.
- Each language speaks to people in one way: German and Spanish with "du" and "tú", Czech,
  French, Russian and Portuguese politely. A word VRChat also has in English is shown in the
  language of the app only, with VRChat's own word in the hover text where it is picked.
- The default accent is ink, not a hue: pictures and status colours are the only
  colour until the user picks an accent.
- A dialog is `Dialog::new(..).fit()` around `ui::dialog_body`, which gives the margins and the
  scrolling. Its fields have their name above them (`ui::text_area` for sentences), a path has its
  Browse button beside it, a list and its editor stand over each other on a phone, and the chosen
  row is filled with `k.c.hover`: `surface_raised` is the dialog itself.
- What scrolls cuts off the outline of the field at its edge: leave it 2 points of room, or use
  `ui::sliding`. The one answer of a settings dialog is `settings::rows::primary`.
- Nothing there yet is not a failure. A warning sign and "could not be read" are for what broke;
  a folder VRChat has not made yet is an `ui::empty` with a plain picture.
- The buttons of a detail are `ui::action_bar`, the way back `ui::back_button`, and
  what stands over a block of facts `ui::heading`.
- An entry of a context menu closes it (`dock::self_menu::close`).
- A drop-down is `SelectAppearance::Field`; a search box has the glass in front.
- Dates are `2026-03-19 02:04`, unless a page follows the date setting.
- One thing is one thing: `i18n::display_with` and `t_count` turn "1 worlds" and "3 item(s)" into
  "1 world" and "3 items". A new counted word goes in `i18n/count.rs`.
- A phone gets no keyboard hints.
- A refusal by VRChat goes through `crate::answer`, which says what a bare status means.
- A button that has nothing to do yet is left out, not greyed out.
- It must work at 880×560, with the dock open, in light and dark.
- It must fill 3440×1440 too. Never cap a list with `max_w`: flow it into columns
  with `ui::flow_versioned` (rows; tell it the list's own width, not the page's) or `ui::flow::columns` (blocks). Headings span them all.
  The columns of a table share the room of a very wide page through `ui::spread`.
  From 1800 points an open detail stands beside the friends list; under 700 it
  takes the page.
- No page stacks thin header rows: from 900 points the title, tabs and buttons share
  one line, and a page's switches, chips and search another. Now also gets a column of
  latest activity from 1080, lists the open instances of your groups, and draws places and people larger when they all fit.
- A fact in a detail is one line, label beside value.
- An action that belongs to a text (Translate, Copy) is an icon at the end of its line. A name that opens someone
  or something is `ui::text_link`: plain words with a small arrow.
- Everything is shown. There is no "Show all" or "Show more": a long list goes on by
  itself as its end comes on screen (`ui::more`), with a retry only after a failure.
- `ui::lines` keeps outlines, faint text and hover fills strong enough to see, whatever
  the theme says. Fix a weak line there, not in a page.
- Motion comes from `ui::motion` (all of it obeys "reduced motion"): pages and tabs
  `rise`, a detail `slide_in`s, the mark of the open tab glides (`underline`,
  `chosen`), arrows turn (`chevron`), buttons give under a press. Only what the user
  does is animated; live updates are not, so that idle stays free.
- Text people wrote goes through `ui::tidy`, a status through `ui::plain_line`, names through
  `ui::one_line`: they are often padded with spaces for VRChat's own font. VRChat also stores
  look-alikes for signs it does not allow; the first two turn them back, so that a link is a link.
- A row does not repeat its heading, and a number is said once.
- Idle costs nothing: every landing redraws the window, so a job that repeats uses
  `call_if`/`blocking_if` and answers `false` when nothing on screen changed. Never
  copy the runtime's whole snapshot (it carries every friend and favourite) on a timer
  or in a view. Pictures are decoded at the size they are
  drawn and dropped 45 seconds after they leave the screen.
- What is opened comes from `store::Shelf` when it was open before, and is read ahead
  while the pointer rests on it (`shell::hovered`). Keep both when adding a detail.
- A phone (under 640 points) has five labelled places at the bottom, the title in the top
  bar, tabs that slide sideways and no status bar unless something is wrong. Chips go in
  `ui::chip_bar` and searches in `ui::search_box`, which know what to do there. A page with
  only icons for buttons is listed in `shell/page.rs` to have them beside its tabs.
- A table on a phone is a list of two-line rows (`now/players/phone.rs`, `groups/moderate/phone.rs`):
  who or what first, the rest under it, the time at the end. Nobody has to slide a table sideways.
- A date in words comes from `i18n::dates`, which has every language's names and order; a rank from
  `trust::rank_name`, a status from `ui::status_name`. Rows on a phone sort through `grid_menu::sorting`.
- A clock, or a date with one, comes from `i18n::moment`, which follows the 12-hour and "Force ISO
  Date Format" settings: `recent` in lists, `full` for a fact, `heading` over a day. No page formats
  its own. A column of them is `table_layout::kit::date_width` wide, and a list that keeps its rows
  has `moment::style()` in its version.
- Numbers are written by `i18n::number`, `i18n::decimal` and `i18n::tenths`, sizes by
  `bytes::format_bytes`: a German reads 78,5 h and 61.200, not 78.5 and 61,200.
- A view that needs width (the timeline's table and columns) is not offered on a phone: `feed::prefs::shown`.
- Small text that may wrap uses `ui::small_print`, which has the room between its lines that
  `k.ty.small` lacks. Ticks beside each other are `ui::ticks`, a star to press
  `ui::favorite_button`.
- A switch or a tick draws its own `.label`. Where its words stand elsewhere in the row it takes
  `.hide_label()`, or they are said twice. A field in a dialog takes `.width(None)` to fill it.
- A list of languages is always a `ui::LanguageSelect` (flag and name). A slider is built with
  `ui::bright_knobs(k)`, or its knob is lost on a dark page.
- A row with a "…" menu opens the same menu on a right click (`ui::right_click`), and its answers
  name what they act on: "Delete the visit to X at 14:05?", not "Are you sure?".
- Notifications and the headset are written from `crates/i18n/locales`, which holds every language too:
  a text added there needs all eleven, or the build stops.
- A segmented control is as wide as its words, and as the page only on a phone.
- A drop-down is `ui::kit::select_width` wide and its open list `match_trigger_width` with at least
  `ui::kit::menu_width`, so that no choice is cut off.
- Tiles share the width of their line (`selfprofile/widgets.rs::grid`), so that none leaves a gap at
  the right.
- What a row can do to someone (kick, ban, remove) is a quiet icon with a tooltip; only its
  main answer (Accept, Join) is a word.
- Sizes are points after zoom (`Ctrl` with `+`, `-`, `0`), so 150% on a small window
  is a smaller window. Ask `shell::page_width` how much room a page has.
- A page can also stand in half a dashboard. There `shell::page_width` and `ui::phone()` answer
  for the panel, not the window. A `virtual_rows` of your own builds its rows later, so put its
  builder through `ui::roomed`, or the rows are laid out for the whole window.

## Building blocks

`crate::ui`: `page`, `filter_bar`, `chip`, `chip_bar`, `search_box`, `section`, `tab_line` (a detail's
tabs on one line, the rest in a menu), `detail` (dividers, tags, figures, guests), `rows` (virtual; use it for
any list that can pass 100 rows; a `virtual_rows` of your own takes
`.virtual_overscan(ui::AHEAD, ui::REFILL)`, or Rune builds five screens of it), `stat`, `empty`, `loading`, `avatar`,
`person_row`, `person_chip`, `flags`, `language_picker`, `floating`, `Confirm`, `Toasts`, `Images`.

`rune_kit`: Button, IconButton, Switch, Checkbox, Select, Combobox, TextInput,
TextArea, SegmentedControl, Slider, NumberField, ColorPicker, Menu/context_menu,
Dialog, Popover, Tooltip, HoverCard, Table, Tree, Badge, Accordion, Progress,
Spinner, Markdown… Builders end in `.build(&k)`; overlays in
`.build(&k, layer)`. Source and docs:
`~/.cargo/git/checkouts/rune-c9b805e9ed8a3730/e50348f/crates/{rune,rune-kit}`
(`crates/rune/README.md` is the guide). Do not guess an API: grep for it.

Open menus and selects by key, one at a time: `s.ui.is_open("x")`,
`s.ui.toggle("x")`. Dialogs belong in your feature's `overlays` hook and their
state in your `Slice`.

Pictures: `s.ui.images.get(&s.backend, url, points)` returns pixels or `None`
(still loading, failed, offline): draw a placeholder then. Only the hosts named in
`vrchat-client/src/image_fetcher.rs` are fetched from: a picture from anywhere else stays
blank until its host is added there. An animated emoji is a sheet of frames: draw it through
`gallery::sprite::Sheet`.

## A feature

`src/features/<name>/` holds one `Slice` (state), one `FEATURE` (hooks) and as
many files as it needs. `s.features.<name>` is the slice. Hooks:

| hook        | when                                                                         |
| ----------- | ---------------------------------------------------------------------------- |
| `page`      | draws a route you own                                                        |
| `actions`   | buttons beside the page title                                                |
| `detail`    | draws the entity in `s.dialog.active` of a kind you own (`wide` = full page) |
| `overlays`  | your dialogs and menus                                                       |
| `opened`    | a route became visible: load its data                                        |
| `inspected` | `s.dialog` shows another entity: load it                                     |
| `on_event`  | a runtime event (store already updated)                                      |

`page` and `detail` are pure functions of `&State`. They never load anything.
Navigate with `shell::go(s, route, tx)`, never by setting `s.route`.

## Talking to the host

Everything real happens in `DesktopRuntimeHostState`. Find the method on it and call it through the backend:

```rust
let id = world_id.clone();
s.features.worlds.load = Load::Loading;
s.backend.call(
    "world_get",                                   // name, asserted by tests
    move |host| async move { host.worlds().get(id).await },
    move |s, result, _tx| match result {           // back on the UI thread
        Ok(world) => { /* check it is still wanted, then store it */ }
        Err(error) => s.features.worlds.load = Load::Failed(error),
    },
);
```

- `call` for async work, `blocking` for database/disk reads, `send` for
  fire-and-forget (an error becomes a toast).
- An answer can arrive after the user moved on. Compare an id or a generation
  before overwriting.
- Never block or do I/O in a view or handler.
- Shared facts (session, friends and where they are, favourites, connection) are
  in `s.store`. Read them there. Do not load them again.
- Events: `event.name` is the camelCase name of the runtime event; read `event.payload` as a `Value` or with
  `event.decode::<T>()` into a local `#[serde(default, rename_all = "camelCase")]`
  struct.
- Preferences are config rows. Keep their keys and formats, so existing
  users keep their settings. Write them with `shell::set_config` or from Settings: both keep
  the other's copy right.
- A setting drawn by hand rather than from the manifest is listed in
  `features/settings/beyond.rs`, or search cannot find it.

## Words

Every visible string goes through `i18n`: `i18n::display("dialog.user.info.x")`
for a key that exists in the shared catalogue (search there first),
`display_with(key, &[("name", &name)])` for placeholders, `plural(base, n)`, and
`i18n::t("ui.<feature>.<thing>", "English text")` for a string this interface
adds. All eleven languages then work. `i18n::labelled(label, value)` writes `label: value`
with the colon each language uses; sizes come from `bytes`, lengths of time from
`i18n::duration`, so that their units are right too.

## Shared pure models

The crate root holds tested logic without a view (`location`, `presence`,
`trust`, `feed*`, `gamelog`, `favorites`, `notifications`, `settingsmanifest`,
`toolscatalog`, `mutual`, `moderation`, `vrchatlog`, `chatbox`, `quicksearch`,
`entitydialog`, …). Use it before writing your own.

## Code

- Split any `.rs` file before it passes 400 lines.
- Edition 2021: no `if let … && …` chains.
- No `unwrap`/`expect` outside tests, no `unsafe`, no `todo!`, no silent
  fallback: a failure is shown.
- Comments say why, briefly. Private items need none when the name is clear.
- Tests live beside the code and pin behaviour a user would notice. Drive views
  with `rune::Runtime::new(State, view, size, Env::new(true, 1.0))`, then
  `rt.find(key)`, `pointer_down/up`, `frame`. An offline backend records calls in
  `s.backend.calls()`.
