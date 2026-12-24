<div align="center">

# <img src="images/brand/VRCX-0.png" alt="Mirrordweller Logo" width="25"> Mirrordweller

### Watches your friends so you can watch yourself.

English | [Français](README.fr-FR.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-Hant.md) | [日本語](README.ja-JP.md) | [한국어](README.ko-KR.md)

[![License](https://img.shields.io/badge/license-GPL--3.0-4c566a?style=flat&labelColor=1f2328)](LICENSE)

Windows · macOS · Linux

![Mirrordweller](images/screenshots/now.webp)

</div>

A desktop companion for VRChat: see where your friends are, keep a history of the people you've met and the worlds you've visited, manage your favorites, and more.

Mirrordweller is a fork of [VRCX-0](https://github.com/Map1en/VRCX-0), a
ground-up rewrite of [VRCX](https://github.com/vrcx-team/VRCX) in Rust by one of
VRCX's former maintainers. Mirrordweller draws its interface in Rust too, with
[Rune](https://github.com/anomalyco/rune), instead of a web view.

## Highlights

- **Years of history stay smooth** — data that makes VRCX sluggish runs
  smoothly in Mirrordweller, even on low-end PCs and home servers
- **About 50%–70% less memory than VRCX**
- **Background mode needs just tens of MB of memory**, with all core features
  still running
- **Seamless migration** — imports your VRCX database and settings
  automatically; VRCX's own database is never modified, so you can switch back
  at any time

### What VRCX doesn't have

- **Activity** — look back on each visit on a timeline, with the world, who was
  there, and your screenshots; see the non-friends you keep running into
- **Sidebar Mode** — keep an eye on friends from a narrow sidebar; docks to the
  screen edge and auto-hides on Windows and macOS
- **Desktop Overlay** — a small desktop window of recent notifications for
  desktop-mode players, in place of system notifications; Windows only
- **Pinned worlds** — pin a world to the sidebar to see its public instances
  and which friends are there, and join from right there
- **Keyboard shortcuts** — common actions without the mouse; global hotkey on
  Windows
- **Lock** — lock the interface with a code to protect your privacy
- **Sharing** — share links for world collections, worlds, avatars, and
  instances
- **Game Log import** — fill in the Game Log from VRChat's own logs for times
  Mirrordweller wasn't running
- **Chatbox** — built-in chatbox features like those in [VRCOSC](https://github.com/VolcanicArts/VRCOSC), with no extra
  app to run: rotate your status and the song that's playing, and translate the
  messages you send automatically

### For advanced users

- **MCP server** — let external AI tools use your local social data directly
- **Integration API** — real-time in-game data for third-party apps; see
  [guides/integration-api.md](guides/integration-api.md)
- **Headless mode** — run without a UI; see
  [guides/headless.md](guides/headless.md)

### Compared with VRCX

| Feature               | VRCX                                                                   | Mirrordweller (+ = added)                                                                 |
| --------------------- | ---------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| **Social automation** | Switch status when alone or with others; auto-reply to invite requests | + Schedules, multiple context rules with priorities, previous status restored             |
| **Notifications**     | Desktop, TTS, XSOverlay, OVR Toolkit, wrist overlay                    | + Desktop Overlay, Discord webhooks, Do Not Disturb; per-event filtering on every channel |
| **VR overlay**        | Browser-rendered (100 MB+); OpenVR                                     | + Native rendering (tens of MB); OpenXR (**tested with WiVRn**)                           |
| Screenshots           | View and search metadata                                               | + Grid view, favorites, batch management, ZIP export, frames, send to Discord             |
| Avatar details        | Performance rank and file size                                         | + Full performance stats against each platform's limits                                   |
| Backup                | VRChat registry settings                                               | + Scheduled database backups, one-click restore                                           |
| Friend locations      | Group friends by instance                                              | + Worlds view                                                                             |
| Group management      | Set visibility one group at a time                                     | + Batch leave and batch visibility; group roles in the player list                        |
| Themes                | Built-in themes, custom CSS file                                       | + Community themes, background image, in-app CSS editor, accent color                     |
| Multiple accounts     | Game logs from all accounts mixed together                             | Game log kept per account; play VRChat on another account without affecting this one      |

Nearly everything else VRCX does, Mirrordweller does too.

## Install

There are no installers yet. Run it with Nix, or
[build it from source](#building-from-source):

```bash
nix run github:blockgameentity/mirrordweller
```

## Privacy

To help improve the app, Mirrordweller collects anonymous usage information: a
random install ID and only the information it needs. Sensitive data is removed
before anything is sent. It goes to the VRCX-0 project's server
(`stats.vrcx-0.dev`), not to Mirrordweller. It's on by default; turn it off under
**Settings → Advanced → Collect Anonymous Usage Information**. Even when it's
off, Mirrordweller still sends one basic record after each update, so active
installs can be counted. If you're not comfortable with that, this software may
not be the right fit for you.

## Feedback

- VRCX-0 community (upstream): [Discord](https://discord.gg/fehKP3SVPN)
- Bug reports and feature requests: [GitHub Issues](https://github.com/blockgameentity/mirrordweller/issues)
- VRCX-0 dev blog (upstream): [blog.vrcx-0.dev](https://blog.vrcx-0.dev/en/)

## How it's built

- A Rust workspace of about 30 crates owns all business logic, the VRChat protocol, storage and background work; the interface, drawn with Rune, only renders
- One runtime powers the desktop app, headless mode and the MCP server
- No web view: the interface is Rust too and calls the runtime directly
- Layer boundaries are enforced by architecture tests in CI
- The VR overlay renders natively and supports both OpenVR and OpenXR

See [ARCHITECTURE.md](ARCHITECTURE.md) for the full picture.

## Building from source

Use these steps to contribute or build Mirrordweller locally. Before contributing, see [CONTRIBUTING.md](CONTRIBUTING.md).

Requirements: a stable Rust toolchain via rustup. Node.js ≥ 24.10 is only needed for the checks on the scripts.
On Windows, also install **Visual Studio Build Tools** with the **Desktop development with C++** workload.
On Linux, also install (Debian and Ubuntu names): `clang cmake pkg-config libasound2-dev libdbus-1-dev libfontconfig1-dev libssl-dev libxkbcommon-dev`.

```bash
git clone https://github.com/blockgameentity/mirrordweller
cd mirrordweller

cargo run --release -p mirrordweller
```

## License

Mirrordweller is licensed under the GNU General Public License v3.0 (GPLv3).

Mirrordweller is not endorsed by VRChat Inc. VRChat and all associated properties are
trademarks or registered trademarks of VRChat Inc.
