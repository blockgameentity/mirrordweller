# Architecture

This document is a map of how Mirrordweller is built. It explains where things live and which boundaries the code keeps, so you can find your way around before reading the source.

The one rule behind most of the structure: **The runtime owns the facts, the interface renders them.** Business logic, the VRChat protocol, persistence and background work all live in the shared runtime. The interface receives results and events from it, and keeps only what it needs to render.

## Overview

```mermaid
flowchart TB
    subgraph Hosts
        GUI["Desktop app<br/>(Rune)"]
        Headless["Headless CLI"]
    end

    subgraph Runtime["Shared runtime (Rust)"]
        Composition["composition<br/>assembly and lifecycle"]
        Application["application-*<br/>business logic"]
        Adapters["outbound-adapters<br/>port implementations"]
        Infra["persistence · vrchat-client<br/>integrations · media"]
        Core["core · contracts · vrchat-protocol<br/>pure, no IO"]
    end

    subgraph Local["Local servers"]
        IntegrationAPI["Integration API"]
    end

    GUI --> Composition
    Headless --> Composition
    Composition --> Application
    Application --> Core
    Adapters -. implements ports .-> Application
    Adapters --> Infra
    Composition --> Adapters
    IntegrationAPI --> Application
```

## Hosts

The same runtime runs in several hosts. Each host only decides how the runtime is started and presented.

| Host            | What it is                                                                | Entry point                   |
| --------------- | ------------------------------------------------------------------------- | ----------------------------- |
| Desktop app     | A native interface rendered with Rune, without a web view                 | `crates/gui-rune/src/main.rs` |
| Headless        | The data runtime without a UI                                             | `crates/headless/`            |
| Android         | The same app as a library, with the Kotlin that starts it                 | `crates/android/`             |
| Integration API | A local WebSocket stream of the current instance for overlays and scripts | `crates/integration-api/`     |

## Rust workspace

The backend is a Cargo workspace of about 30 crates. They form layers, and dependencies only point downward.

| Layer           | Crates                                                                                                | Responsibility                                                                                                                                                       |
| --------------- | ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Pure core       | `core`, `contracts`, `runtime-event`, `vrchat-protocol`                                               | Domain values, parsing and deterministic algorithms; DTOs shared between layers; VRChat request building and response interpretation, with no IO                     |
| Application     | `application-core`, `application`, `application-realtime`, `application-activity`, `application-game` | Business logic: sign-in, favorites, social, profiles, the realtime friend state, notifications, the Game Log. Talks to the outside world only through ports (traits) |
| Infrastructure  | `store-fjall`, `persistence`, `vrchat-client`, `integrations`, `media`, `platform`                    | Fjall LSM-tree storage (with legacy SQLite migrator), VRChat HTTP and WebSocket transport, other remote services, media processing, OS paths and machine keys        |
| Adapters        | `outbound-adapters`                                                                                   | Implementations of the application ports on top of the infrastructure crates                                                                                         |
| Composition     | `composition`                                                                                         | Builds the runtime from its parts and owns its lifecycle                                                                                                             |
| Desktop hosting | `runtime-host-desktop`, `host-desktop`, `gui-rune`, `android`                                                    | The desktop host facade, desktop OS and device features, and the Rune interface with its Android app                                                                                      |
| VR              | `overlay-runtime`, `vr-overlay-backend`, `vr-overlay`                                                 | VR overlay lifecycle, compositor backends and rendering                                                                                                              |
| Local servers   | `local-server`, `integration-api`                                                                     | Shared loopback server primitives and the integration surface                                                                                                        |
| Tools           | `licenses`                                                                                            | Writes the third-party notices shipped with the app (`cargo run -p mirrordweller-licenses -- --app <folder>/licenses`)                                              |

Two conventions keep the layers honest:

- **Ports are narrow.** Each consumer gets a small trait with only what it uses, instead of one large store. Request building calls pure functions in `vrchat-protocol`; only sending goes through a port.
- **One configuration port.** All key-value settings go through a single `ConfigStore`, constructed once in `composition` and passed down.

## Boundaries are tested

The layering is not only a convention. [`crates/core/tests/architecture/`](crates/core/tests/architecture/main.rs) reads the Cargo metadata and the source tree and fails CI when a boundary is crossed. Its tests include, for example:

- application crates do not depend on outbound implementations
- shared contracts stay synchronous data and protocol only
- the Rune interface does not depend on concrete infrastructure crates
- blocking work in the interface leaves the UI thread and the async workers
- persistence and media code does not silently drop errors
- functions that take a file path check that path

Some lists in these tests, such as the modules allowed to reach infrastructure directly, are ratchets: they may only shrink.

## Frontend

The interface is written in Rust and drawn with Rune, in `crates/gui-rune/`. Its layout and visual rules are in [`crates/gui-rune/DESIGN.md`](crates/gui-rune/DESIGN.md).

- **No IPC.** Features call the runtime directly through `Backend` (`src/backend/`), which does the work off the UI thread and lands the answer back in the interface state. Handlers on the UI thread never wait.
- **State.** `src/store/` holds a synchronous mirror of what the runtime reports, kept current by its events. Each feature keeps its own data in its own slice under `src/features/`.
- **Shell.** `src/shell/` lays out the window: sections on the left, the page in the middle, friends or the open detail on the right.

## Data

- **Fjall** (`crates/store-fjall/`), an embedded pure-Rust LSM-tree key-value store with compact binary (`postcard`) encoding and reverse-chronological time-series keyspaces, wrapped by `crates/persistence/`.
- **Per-account data.** Most keyspaces are prefixed by normalized account ID. A test, [`crates/persistence/tests/owner_scoped_queries.rs`](crates/persistence/tests/owner_scoped_queries.rs), verifies account isolation.
- **Automatic SQLite migration.** Existing VRCX and VRCX-0 SQLite databases are automatically migrated read-only into Fjall on startup (`SqliteImporter`, isolated behind the `sqlite-migrator` feature in `crates/store-fjall/`).
- **Backups.** Scheduled `.tar.zst` archive backups with SHA-256 verification and one-click atomic restore.

## Realtime

VRChat pushes friend updates over a WebSocket, and the data it sends is often incomplete or arrives out of order. `crates/application-realtime/` keeps the authoritative friend state, merges updates by when they were observed, and projects them into the Feed and notifications. Event ordering is protected by a fixed lock order, and the realtime host is tested to take the friend lock before its state lock.

Types for data received from VRChat are deliberately lenient: unknown or missing fields are kept as optional or raw JSON instead of being rejected.

## VR overlay

The VR overlay renders zero-copy on the GPU via an instanced Vulkan (`ash` + `naga`) 2D pipeline directly into compositor surfaces (with `parley` + `swash` glyph atlases and a pure-Rust software fallback for headless tests and the Windows desktop widget). It supports three compositor backends: **WayVR** (native `VK_KHR_wayland_surface` on WayVR's embedded Wayland compositor + `wayvr-ipc` v6 positioning/input/haptics on Linux), **OpenXR** (`XR_EXTX_overlay` direct-to-swapchain `vk::Image`), and **OpenVR** (`SetOverlayTexture` with `VRVulkanTextureData_t`).

On Linux the compositor backend runs in a process of its own: the app starts itself with `--vr-overlay-helper` and drives it over a socket (`vr-overlay-backend/src/remote`). Its Vulkan instance and VR runtime libraries therefore cannot crash the window. A helper that dies or hangs is ended, and the overlay starts again later.

## Testing and CI

CI runs on every push:

- Rust format, Clippy and `cargo deny`
- the architecture tests above
- workspace test coverage with `cargo llvm-cov`

## Where to start reading

- `crates/gui-rune/src/launch.rs`: how the app starts, on a desktop and on a phone
- `crates/composition/`: how the runtime is assembled
- `crates/gui-rune/src/shell/`: the window layout and navigation
- `crates/core/tests/architecture/`: the rules above, in code
