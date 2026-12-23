# Architecture

This document is a map of how VRCX-0 is built. It explains where things live and which boundaries the code keeps, so you can find your way around before reading the source.

The one rule behind most of the structure: **The runtime owns the facts, the interface renders them.** Business logic, the VRChat protocol, persistence and background work all live in the shared runtime. The interface receives results and events from it, and keeps only what it needs to render.

## Overview

```mermaid
flowchart TB
    subgraph Hosts
        GUI["Desktop app<br/>(Rune)"]
        Headless["Headless CLI"]
        Recorder["Self-hosted Recorder"]
    end

    subgraph Runtime["Shared runtime (Rust)"]
        Composition["composition<br/>assembly and lifecycle"]
        Application["application-*<br/>business logic"]
        Adapters["outbound-adapters<br/>port implementations"]
        Infra["persistence · vrchat-client<br/>integrations · media"]
        Core["core · contracts · vrchat-protocol<br/>pure, no IO"]
    end

    subgraph Local["Local servers"]
        MCP["MCP server"]
        Assistant["AI assistant"]
        IntegrationAPI["Integration API"]
    end

    GUI --> Composition
    Headless --> Composition
    Composition --> Application
    Application --> Core
    Adapters -. implements ports .-> Application
    Adapters --> Infra
    Composition --> Adapters
    MCP --> Application
    Assistant --> Application
    IntegrationAPI --> Application
```

## Hosts

The same runtime runs in several hosts. Each host only decides how the runtime is started and presented.

| Host            | What it is                                                                                                                               | Entry point                                 |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------- |
| Desktop app     | A native interface rendered with Rune, without a web view                                                                                | `crates/gui-rune/src/main.rs`               |
| Headless        | The data runtime without a UI                                                                                                            | `crates/headless/`                          |
| Recorder        | A small server binary that keeps recording the Feed while the desktop app is closed; the gap is filled in the next time the app connects | `crates/logger/`, `crates/logger-protocol/` |
| MCP server      | Exposes local social data to external AI tools                                                                                           | `crates/mcp/`                               |
| AI assistant    | An in-app agent that answers questions about your social data                                                                            | `crates/assistant/`                         |
| Integration API | A local WebSocket stream of the current instance for overlays and scripts                                                                | `crates/integration-api/`                   |

The Recorder is built as a static Linux binary and does not depend on the desktop stack. This is checked by a test (see [Boundaries are tested](#boundaries-are-tested)).

## Rust workspace

The backend is a Cargo workspace of about 30 crates. They form layers, and dependencies only point downward.

| Layer           | Crates                                                                                                | Responsibility                                                                                                                                                       |
| --------------- | ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Pure core       | `core`, `contracts`, `runtime-event`, `vrchat-protocol`                                               | Domain values, parsing and deterministic algorithms; DTOs shared between layers; VRChat request building and response interpretation, with no IO                     |
| Application     | `application-core`, `application`, `application-realtime`, `application-activity`, `application-game` | Business logic: sign-in, favorites, social, profiles, the realtime friend state, notifications, the Game Log. Talks to the outside world only through ports (traits) |
| Infrastructure  | `persistence`, `vrchat-client`, `integrations`, `media`, `platform`                                   | SQLite, VRChat HTTP and WebSocket transport, other remote services, media processing, OS paths and machine keys                                                      |
| Adapters        | `outbound-adapters`                                                                                   | Implementations of the application ports on top of the infrastructure crates                                                                                         |
| Composition     | `composition`                                                                                         | Builds the runtime from its parts and owns its lifecycle                                                                                                             |
| Desktop hosting | `runtime-host-desktop`, `host-desktop`, `gui-rune`                                                    | The desktop host facade, desktop OS and device features, and the Rune interface                                                                                      |
| VR              | `overlay-runtime`, `vr-overlay-backend`, `vr-overlay`                                                 | VR overlay lifecycle, compositor backends and rendering                                                                                                              |
| Local servers   | `local-server`, `mcp`, `assistant`, `integration-api`                                                 | Shared loopback server primitives and the AI and integration surfaces                                                                                                |

Two conventions keep the layers honest:

- **Ports are narrow.** Each consumer gets a small trait with only what it uses, instead of one large store. Request building calls pure functions in `vrchat-protocol`; only sending goes through a port.
- **One configuration port.** All key-value settings go through a single `ConfigStore`, constructed once in `composition` and passed down.

## Boundaries are tested

The layering is not only a convention. [`crates/core/tests/architecture/`](crates/core/tests/architecture/main.rs) reads the Cargo metadata and the source tree and fails CI when a boundary is crossed. Its tests include, for example:

- application crates do not depend on outbound implementations
- shared contracts stay synchronous data and protocol only
- the Rune interface does not depend on concrete infrastructure crates
- the MCP server and the assistant depend only on application capabilities, not on the full host state
- the Recorder stays free of the desktop stack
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

- **SQLite** through `rusqlite`, owned by `crates/persistence/`.
- **Per-account data.** Most tables are keyed by account. A test, [`crates/persistence/tests/owner_scoped_queries.rs`](crates/persistence/tests/owner_scoped_queries.rs), checks that queries on those tables filter by account; the few intentionally global queries are listed with a reason.
- **Schema.** Cheap, idempotent schema changes run on every start, so existing databases pick them up without an upgrade step. Versioned migrations are kept for expensive one-off changes.
- **Migration from VRCX.** VRCX-0 imports an existing VRCX database and settings without modifying the original.
- **Backups.** Scheduled database backups with one-click restore.

## Realtime

VRChat pushes friend updates over a WebSocket, and the data it sends is often incomplete or arrives out of order. `crates/application-realtime/` keeps the authoritative friend state, merges updates by when they were observed, and projects them into the Feed and notifications. Event ordering is protected by a fixed lock order, and the realtime host is tested to take the friend lock before its state lock.

Types for data received from VRChat are deliberately lenient: unknown or missing fields are kept as optional or raw JSON instead of being rejected.

## VR overlay

The VR overlay is rendered natively with [Slint](https://slint.dev/) instead of a browser, which keeps it to tens of MB of memory. It has two compositor backends: OpenVR, and OpenXR through the `EXTX_overlay` extension on Vulkan, tested with WiVRn on Linux.

## AI features

- **Assistant.** `crates/assistant/` runs an agent loop against any OpenAI-compatible endpoint, local or cloud, chosen by the user. It streams responses, calls tools over several rounds, persists sessions, and can cancel a turn safely.
- **MCP server.** `crates/mcp/` exposes more than 30 tools over the user's local data. The tools do the aggregation in SQL and return facts; the model only interprets them. There is no arbitrary SQL tool.
- **Local only.** The MCP server and the Integration API listen on the loopback interface by default and require a token.

## Testing and CI

CI runs on every push:

- Rust format, Clippy and `cargo deny`
- the architecture tests above
- a static Linux build of the Recorder
- workspace test coverage with `cargo llvm-cov`

## Where to start reading

- `crates/gui-rune/src/main.rs`: how the desktop app starts
- `crates/composition/`: how the runtime is assembled
- `crates/gui-rune/src/shell/`: the window layout and navigation
- `crates/core/tests/architecture/`: the rules above, in code
