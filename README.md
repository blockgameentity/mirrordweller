<div align="center">

<img src="images/brand/mirrordweller.svg" alt="" width="96">

# Mirrordweller

**A VRChat companion written in Rust, from the database to the pixels.**

[Install](#install) · [Features](#features) · [Build](#build) · [Architecture](ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

[Français](README.fr-FR.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-Hant.md) · [日本語](README.ja-JP.md) · [한국어](README.ko-KR.md)

![Mirrordweller showing where friends are](images/screenshots/now.webp)

</div>

See where your friends are, keep a history of the people you met and the worlds
you visited, and manage your favorites, groups and avatars, without having
VRChat open.

Mirrordweller is a fork of [VRCX-0](https://github.com/Map1en/VRCX-0), itself a
rewrite of [VRCX](https://github.com/vrcx-team/VRCX). There is no web view: the
interface is drawn natively with [Rune](https://github.com/anomalyco/rune).

## Install

There is no stable release yet. The [nightly builds](https://github.com/blockgameentity/mirrordweller/releases)
are made from the `nightly` branch, untested and unsigned:

| System                       | Download                                                       |
| ---------------------------- | -------------------------------------------------------------- |
| Windows 10 and 11            | `-setup.exe`, or `-portable.zip` without an installer          |
| Linux, glibc 2.39 or newer   | `-linux-x86_64.AppImage` or `-linux-aarch64.AppImage`          |
| macOS 13 and newer           | `-macos-universal.zip`                                         |
| Android 8 and newer          | `-android-arm64-v8a.apk`                                       |
| iOS and iPadOS 15 and newer  | `-ios-unsigned.ipa`, through [AltStore or SideStore](packaging/README.md#ios) |

**Nix:**

```bash
nix run github:blockgameentity/mirrordweller
```

**From source:** see [Build](#build).

Coming from VRCX or VRCX-0? Your database and settings are imported on first
start. The original database is only read, never changed, so you can go back at
any time.

## Features

**Friends and history**

- Live friend locations, grouped by instance or by world
- An activity timeline of every visit: the world, who was there, your
  screenshots, and the strangers you keep running into
- A Game Log kept per account, which can also import VRChat's own logs for times
  the app wasn't running

**At a glance**

- Sidebar mode: a narrow window that docks to the screen edge and hides itself
  (Windows and macOS)
- Pinned worlds, with their public instances and the friends inside
- Notifications on the desktop, by speech, in XSOverlay or OVR Toolkit, or to a
  Discord webhook, filtered per event
- A desktop overlay for recent notifications (Windows)

**In VR**

- A wrist overlay rendered on the GPU, through WayVR on Linux. The OpenVR and
  OpenXR backends are build options: add
  `--features vrcx-0-runtime-host-desktop/steamvr-overlay` or `.../openxr-overlay`

**Automation and tools**

- Status changes by schedule or by who you are with, and automatic invite replies
- A chatbox that rotates your status and current song, and translates what you
  send
- Screenshot browser with metadata search, favorites and export
- Batch tools for groups, favorites and avatars
- Themes, custom CSS, background images and accent colors
- Scheduled backups with one-click restore

**On a phone**

- The same app, account and history on Android and iOS, laid out for a small screen.
  What needs VRChat or a desktop beside it stays on the computer: the Game Log,
  overlays, launching the game, the tray and Bluetooth heart rate. iOS shows no
  notifications yet

**For your own programs**

- [Integration API](guides/integration-api.md): live instance data over a local
  WebSocket
- [Headless mode](guides/headless.md): keep recording without a window

## Privacy

No analytics, install IDs or crash reports. Errors go to a log file on your
computer and nowhere else.

## Build

You need a stable [Rust](https://rustup.rs) toolchain, and:

| System          | Also install                                                                                                                              |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Debian / Ubuntu | `clang cmake pkg-config libasound2-dev libdbus-1-dev libfontconfig1-dev libssl-dev libxkbcommon-dev`                                      |
| Windows         | Visual Studio Build Tools with **Desktop development with C++**                                                                           |
| macOS           | Xcode Command Line Tools                                                                                                                  |
| Nix             | Nothing: `nix develop` has it all                                                                                                         |

```bash
git clone https://github.com/blockgameentity/mirrordweller
cd mirrordweller
cargo run --release -p mirrordweller
```

[packaging/](packaging/README.md) has the scripts for installers, AppImages, APKs and
the iOS app.

The code is a Cargo workspace: a shared runtime owns the logic, the VRChat
protocol and storage, and the interface only draws it. [ARCHITECTURE.md](ARCHITECTURE.md)
is the map.

## Feedback

Bugs and ideas go to [GitHub Issues](https://github.com/blockgameentity/mirrordweller/issues).

## License

[GPL-3.0](LICENSE). See [NOTICE](NOTICE) for what Mirrordweller is based on.

Mirrordweller is not endorsed by VRChat Inc. VRChat and all associated properties
are trademarks or registered trademarks of VRChat Inc.
