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
   for as labelled buttons (Join, Request invite, Invite). The rest go in a
   "More" menu. A right click opens the same menu.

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
- Spacing steps: 2 4 6 8 12 16 20. Page side padding is 20 (12 in the dock).
- Icons come from `ui::icons` (Lucide). Every icon-only button has `.label` and
  `.help`.
- Sentence case. A button says what it does ("Save changes", then the toast says
  "Changes saved"). Errors say what went wrong and what to do. An empty page
  says how to fill it.
- The default accent is ink, not a hue: pictures and status colours are the only
  colour until the user picks an accent.
- It must work at 880×560, with the dock open, in light and dark.
- It must fill 3440×1440 too. Never cap a list with `max_w`: flow it into columns
  with `ui::flow` (rows) or `ui::flow::columns` (blocks). Headings span them all.
  From 1800 points an open detail stands beside the friends list; under 700 it
  takes the page.
- No page stacks thin header rows: from 900 points the title, tabs and buttons share
  one line, and a page's switches, chips and search another. Now also gets a column of
  latest activity from 1080, lists the open instances of your groups, and draws places and people larger when they all fit.
- A fact in a detail is one line, label beside value.
- An action that belongs to a text (Copy ID, Translate) is `ui::text_button`, a small
  framed button; several share a line in `ui::text_actions`. A name that opens someone
  or something is `ui::text_link`: plain words with a small arrow.
- Everything is shown. There is no "Show all" or "Show more": a long list goes on by
  itself as its end comes on screen (`ui::more`), with a retry only after a failure.
- `ui::lines` keeps outlines, faint text and hover fills strong enough to see, whatever
  the theme says. Fix a weak line there, not in a page.
- Motion comes from `ui::motion` (all of it obeys "reduced motion"): pages and tabs
  `rise`, a detail `slide_in`s, the mark of the open tab glides (`underline`,
  `chosen`), arrows turn (`chevron`), buttons give under a press. Only what the user
  does is animated; live updates are not, so that idle stays free.
- Text people wrote goes through `ui::tidy`, names through `ui::one_line`: both are
  often padded with spaces for VRChat's own font.
- A row does not repeat its heading, and a number is said once.
- Idle costs nothing: every landing redraws the window, so a job that repeats uses
  `call_if`/`blocking_if` and answers `false` when nothing on screen changed. Never
  copy the runtime's whole snapshot (it carries every friend and favourite) on a timer
  or in a view. Pictures are decoded at the size they are
  drawn and dropped 45 seconds after they leave the screen.
- What is opened comes from `store::Shelf` when it was open before, and is read ahead
  while the pointer rests on it (`shell::hovered`). Keep both when adding a detail.
- Sizes are points after zoom (`Ctrl` with `+`, `-`, `0`), so 150% on a small window
  is a smaller window. Ask `shell::page_width` how much room a page has.

## Building blocks

`crate::ui`: `page`, `filter_bar`, `chip`, `section`, `rows` (virtual; use it for
any list that can pass 100 rows; a `virtual_rows` of your own takes
`.virtual_overscan(ui::AHEAD, ui::REFILL)`, or Rune builds five screens of it), `stat`, `empty`, `loading`, `avatar`,
`person_row`, `person_chip`, `Confirm`, `Toasts`, `Images`.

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
(still loading, failed, offline): draw a placeholder then.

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
  users keep their settings.

## Words

Every visible string goes through `i18n`: `i18n::display("dialog.user.info.x")`
for a key that exists in the shared catalogue (search there first),
`display_with(key, &[("name", &name)])` for placeholders, `plural(base, n)`, and
`i18n::t("ui.<feature>.<thing>", "English text")` for a string this interface
adds. All eleven languages then work.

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
