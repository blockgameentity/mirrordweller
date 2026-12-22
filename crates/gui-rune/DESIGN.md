# VRCX-0 desktop interface

The Rune interface replaces the React one in `/src`. React is the reference for
**what the app can do**; this file says **how it looks and where things live**.
When the port is complete the React tree is deleted, so anything not ported is
lost.

## What was wrong, and the rule that fixes it

1. *Fourteen pages named after database tables* (Feed, Game Log, Friend Log,
   Instance History and Browse History are all "history"). → Eight sections
   named after things: Now, Timeline, People, Worlds, Groups, Avatars, Media,
   Tools. A page is a tab of its section (`src/section.rs`).
2. *Looking someone up covered what you were doing* with a modal. → A person,
   world, group or avatar opens in the dock on the right: call
   `shell::inspect(s, Kind::User, id, name, tx)`. Never build a modal for them.
3. *The main action hid behind "…"*. → Show the one or two actions people come
   for as labelled buttons (Join, Request invite, Invite). The rest go in a
   "More" menu. A right click opens the same menu.

The layout is settled (chosen from nine mockups): sections on the left, the page in
the middle, friends or the open detail on the right. Refine it; do not replace it.

## Look

- Quiet neutral surfaces. Colour means something: the four status colours, a
  trust rank, danger, and the accent on the one thing to do next.
- One `Contrast`/`Submit` button per view at most. Others are `Neutral` or
  `Ghost`; destructive ones are `Danger` and ask through `s.ui.confirm`.
- Only `k.c.*` colours, `k.ty.*` type and `ui::status_color`. No literals.
- Rows, not cards, for anything people scan. Cards only for pictures (worlds,
  avatars, prints).
- Spacing steps: 2 4 6 8 12 16 20. Page side padding is 20 (12 in the dock).
- Icons come from `ui::icons` (Lucide). Every icon-only button has `.label` and
  `.help`.
- Sentence case. A button says what it does ("Save changes", then the toast says
  "Changes saved"). Errors say what went wrong and what to do. An empty page
  says how to fill it.
- It must work at 880×560, with the dock open, in light and dark.

## Building blocks

`crate::ui`: `page`, `filter_bar`, `chip`, `section`, `rows` (virtual; use it for
any list that can pass 100 rows), `stat`, `empty`, `loading`, `avatar`,
`person_row`, `person_chip`, `Confirm`, `Toasts`, `Images`.

`rune_kit`: Button, IconButton, Switch, Checkbox, Select, Combobox, TextInput,
TextArea, SegmentedControl, Slider, NumberField, ColorPicker, Menu/context_menu,
Dialog, Popover, Tooltip, HoverCard, Table, Tree, Badge, Accordion, Progress,
Spinner, Markdown… Builders end in `.build(&k)`; overlays in
`.build(&k, layer)`. Source and docs:
`~/.cargo/git/checkouts/rune-c9b805e9ed8a3730/79a187d/crates/{rune,rune-kit}`
(`crates/rune/README.md` is the guide). Do not guess an API: grep for it.

Open menus and selects by key, one at a time: `s.ui.is_open("x")`,
`s.ui.toggle("x")`. Dialogs belong in your feature's `overlays` hook and their
state in your `Slice`.

Pictures: `s.ui.images.get(&s.backend, url, points)` returns pixels or `None`
(still loading, failed, offline): draw a placeholder then.

## A feature

`src/features/<name>/` holds one `Slice` (state), one `FEATURE` (hooks) and as
many files as it needs. `s.features.<name>` is the slice. Hooks:

| hook | when |
| --- | --- |
| `page` | draws a route you own |
| `actions` | buttons beside the page title |
| `detail` | draws the entity in `s.dialog.active` of a kind you own (`wide` = full page) |
| `overlays` | your dialogs and menus |
| `opened` | a route became visible: load its data |
| `inspected` | `s.dialog` shows another entity: load it |
| `on_event` | a runtime event (store already updated) |

`page` and `detail` are pure functions of `&State`. They never load anything.
Navigate with `shell::go(s, route, tx)`, never by setting `s.route`.

## Talking to the host

Everything real happens in `DesktopRuntimeHostState`. The Tauri commands in
`src-tauri/src/commands` are nearly all one call to it, so find the command the
React code uses and make the same call:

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
- Events: `event.name` is the camelCase name from `BackendRuntimeEventPayloadMap`
  (`src-tauri/src/bindings_export.rs`); read `event.payload` as a `Value` or with
  `event.decode::<T>()` into a local `#[serde(default, rename_all = "camelCase")]`
  struct.
- Preferences are config rows. Read and write the same keys and formats as React
  so existing users keep their settings.
- If a Tauri command holds real logic in `src-tauri`, move the part you need into
  your feature (or `runtime-host-desktop` when it is not UI) without a
  `tauri` dependency. Leave `src-tauri` itself alone.

## Words

Every visible string goes through `i18n`: `i18n::display("dialog.user.info.x")`
for a key that exists in `/src/localization/en.json` (search there first),
`display_with(key, &[("name", &name)])` for placeholders, `plural(base, n)`, and
`i18n::t("ui.<feature>.<thing>", "English text")` for a string this interface
adds. All eleven languages then work.

## Existing pure models

The crate root already has tested ports of React's pure logic (`location`,
`presence`, `trust`, `feed*`, `gamelog`, `favorites`, `notifications`,
`settingsmanifest`, `toolscatalog`, `mutual`, `moderation`, `vrchatlog`,
`chatbox`, `quicksearch`, `entitydialog`, …). Use them. The old *views* there
(`pages*`, `sidepanel`, `*view`, `settingspage`, `titlebar`, `components`,
`widgets`) are the previous look: take logic from them, not layout, and do not
delete them (one cleanup pass does that at the end).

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
