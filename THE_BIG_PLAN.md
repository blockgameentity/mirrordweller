# The Rune rewrite: https://github.com/anomalyco/rune

Rewrite the entire GUI in Rune. The GUI must match 1:1 with how the current GUI looks, as well as behavior, function, keybindings etc. etc. The AI agent can continously run and fix stuff headlessly so take advantage of that.
Also there should be an option to disable and/or enable CPU renderer/Software Rendering.

# Blessed.rs crates

Consider to add some of these crates for optimizations, concurrency/parallelizaition/multi-threading, extremely low idle memory usage etc.,

Fork me on GitHub
Blessed.rs
An unofficial guide to the Rust ecosystem
Crate Directory | Learning Resources
Recommended Crate Directory

The standard library in Rust is not "batteries included", excluding functionality like HTTP(S), JSON, timezones, random numbers, and async IO. The recommended crate directory is a hand-curated guide to the crates.io ecosystem, helping you choose which crates to use.

See also: crates.io (the official crates directory) and lib.rs (a semi-curated directory).
Sections

    Common
        General
        Error Handling
        Logging
        Language Extensions
        Serialization
        System
        Tooling
    Math / Scientific
    FFI / Interop
    Cryptography
    Networking
        Async Foundations
        HTTP
        Websockets
        gRPC
        D-Bus
    Databases
        SQL Databases
        Other Databases
        Utilities
    CLIs
        Argument Parsing
        Utility
        Terminal Rendering
    Concurrency
        Data Structures
    Graphics
        GUI
        Game Development

Common

Very commonly used crates that everyone should know about
General

General purpose
Use Case	Recommended Crates
Random numbers	

rand[docs]
De facto standard random number generation library split out from the standard library

fastrand[docs]
A simple and fast random number generator (but not cryptographically secure).
Time & Date	

The time, chrono, and jiff crates are all high-quality libraries that are widely used and maintained by trusted members of the community.
If you're unsure which to use then we weakly recommend jiff as we think it has the nicest API. However, if you need integration with other crates in the ecosystem then you may find that chrono and/or time are more widely supported.

jiff[docs]
A datetime library with an API based on JavaScript's Temporal, automatic tzdb integration and convenient daylight saving time calendar arithmetic, but that currently lacks some of the ecosystem integration that time and chrono have.

time[docs]
A widely used datetime library with a focused API, a flexible parsing/formatting DSL and compile time datetime literals.

chrono[docs]
A widely used datetime library with built-in time zone support, a traditional parsing/formatting DSL and some support for calendar arithmetic. It also has a conservative a MSRV policy. However, it is soft-deprecated.
See also(click to open)



Regular Expressions	

regex[docs]
De facto standard regex library. Very fast, but does not support fancier features such as backtracking.

fancy-regex[docs]
Use if need features such as backtracking which regex doesn't support
UUIDs	

uuid[docs]
Implements generating and parsing UUIDs and a number of utility functions
Temporary files	

tempfile[docs]
Supports both temporary files and temporary directories
Gzip (de)compression	

flate2[docs]
Uses a pure-Rust implementation by default. Use feature flags to opt in to system zlib.
Insertion-ordered map	

indexmap[docs]
A HashMap that separately keeps track of insertion order and allows you to efficiently iterate over its elements in that order
Stack-allocated arrays	

arrayvec[docs]
Arrays that are ONLY stack-allocated with fixed capacity

smallvec[docs]
Arrays that are stack-allocated with fallback to the heap if the fixed stack capacity is exceeded

tinyvec[docs]
Stack allocated arrays in 100% safe Rust code but requires items to implement the Default trait.
HTTP Requests	

See the HTTP section below for server-side libraries

reqwest[docs]
Full-fat HTTP client. Can be used in both synchronous and asynchronous code. Requires tokio runtime.

ureq[docs]
Minimal synchronous HTTP client focused on simplicity and minimising dependencies.
Error Handling

Crates for more easily handling errors
Use Case	Recommended Crates
For applications	

anyhow[docs]
Provides a boxed error type that can hold any error, and helpers for generating an application-level stack trace.

color-eyre[docs]
A fork of anyhow that gives you more control over the format of the generated error messages. Recommended if you intend to present error messages to end users. Otherwise anyhow is simpler.
For libraries	

See also: Designing error types in Rust

thiserror[docs]
Helps with generating boilerplate for enum-style error types.
Logging

Crates for logging. Note that in general you will need a separate crate for actually printing/storing the logs
Use Case	Recommended Crates
Text-based logging	

tracing[docs]
Tracing is now the go-to crate for logging.

log[docs]
An older and simpler crate if your needs are simple and you are not using any async code.
Structured logging	

tracing[docs]
Tracing is now the go-to crate for logging.

slog[docs]
Structured logging
Language Extensions

General purpose utility crates that extend language and/or stdlib functionality.
Use Case	Recommended Crates
Lazy static variable initialization	

This functionality is now included in the standard library
See also(click to open)



Iterator helpers	

itertools[docs]
A bunch of useful methods on iterators that aren't in the stdlib
Macro helpers	

syn[docs]
Parse rust source code

quote[docs]
Quasi quoting rust (useful for interpolating generated code with literal code)

pastey[docs]
Concatenating and manipulating identifiers

darling[docs]
Derive macro to easily parse derive macro inputs
Safe type casts	

bytemuck[docs]

zerocopy[docs]
Bitflags	

bitflags[docs]
Strongly typed bitflag types
Serialization

Encode/decode between in-memory representations and general-purpose wire formats
Use Case	Recommended Crates
General-purpose / format agnostic	

serde[docs]
De facto standard serialization library. Use in conjunction with sub-crates like `serde_json` for the specific format that you are using (JSON, YAML, etc). Supports a variety of both text and binary protocols, including self-describing ones.
Non-self-describing, external schema file	

serde_json[docs]
A fast and heavily optimized JSON encoder and decoder.

toml[docs]
Serde compatible encoder for Tom's obvious, minimal language. Very commonly used for human-friendly configuration data.

prost[docs]
Protocol buffer library with strong ergonomics and wide industry adoption. Commonly used with gRPC / `tonic`. Use in conjunction with `protox` to avoid dependency on `protoc`.

capnp[docs]
Cap'n Proto library. Offers zero-copy usage mode that is optimal for large messages, along with other improvements over Protocol Buffers. Tradeoffs are less wide usage and less developer-friendly.

flatbuffers[docs]
Flatbuffers library. Also offers zero-copy usage and is more widely used than cap'n proto, with further cost to ergonomics.
Non-self-describing, no external schema file	

postcard[docs]
no_std focused Serde serializer/deserializer, aimed at constrained environments.

rkyv[docs]
Fast zero-copy deserialization framework that allows arbitrary field types and safe zero-copy mutation.
System

For low-level interaction with the underling platform / operating system
Use Case	Recommended Crates
Memory mapping files	

memmap2[docs]
The older memmap crate is unmaintained.
Libc	

libc[docs]
Bindings for directly calling libc functions.
Windows (OS)	

windows[docs]
The official Microsoft-provided crate for interacting with windows APIs
macOS/iOS	

objc2[docs]
A whole family of crates that cover binding to Objective-C and most of the Apple system APIs
*nix (OSs)	

rustix[docs]
Efficient and safe POSIX / *nix / Winsock syscall-like APIs. It uses idiomatic Rust types: refs, slices, Results instead of raw pointers, safe wrappers around raw file descriptors, bitflags instead of bare integer flags, and several other conveniences.

nix[docs]
Bindings to the various *nix system functions. (Unix, Linux, MacOS, etc.)
Signal handling	

signal-hook[docs]
Provides high-level, sync APIs for handling signals safely. The low-level machinery is also exposed as a separate crate, signal-hook-registry, which lets other libraries like tokio::signal interoperate with it.
Tooling

Developer tools for working with Rust projects.
Use Case	Recommended Crates
Toolchain Management	

rustup[docs]
Install, manage, and upgrade versions of rustc, cargo, clippy, rustfmt and more.
Linting	

clippy[docs]
The official Rust linter.

cargo-semver-checks
Lint your crate releases for semantic versioning violations.
Code Formatting	

rustfmt[docs]
The official Rust code formatter.
Cross Compilation	

cross[docs]
Seamless cross-compiling using Docker containers.

cargo-zigbuild
Easily cross-compile using Zig as the linker.
Managing Dependencies	

cargo-edit
Adds 'cargo upgrade' and 'cargo set-version' commands to cargo

cargo-outdated
Finds dependencies that have available updates

cargo-audit
Check dependencies for reported security vulnerabilities

cargo-license
Lists licenses of all dependencies

cargo-deny[docs]
Enforce policies on your code and dependencies.
Testing	

cargo-nextest
Faster, better test runner

insta[docs]
Snapshot testing with inline snapshot support
Benchmarking	

criterion[docs]
Statistically accurate benchmarking tool for benchmarking libraries

divan[docs]
Simple yet powerful benchmarking library with allocation profiling

gungraun[docs]
High-precision, one-shot and consistent benchmarking framework/harness for Rust. All Valgrind tools at your fingertips.

hyperfine
Tool for benchmarking compiled binaries (similar to unix time command but better)

hotpath-rs
Profiler for CPU, memory, SQL, HTTP, and async performance, with Prometheus and Grafana support.
Performance	

cargo-flamegraph
Execution flamegraph generation

dhat[docs]
Heap memory profiling

cargo-show-asm[docs]
Print the generated assembly for a Rust function
Debugging Macros	

Rust Analyzer also allows you to expand macros directly in your editor

cargo-expand
Allows you to inspect the code that macros expand to
Release Automation	

cargo-release[docs]
Helper for publishing new crate versions.

Release-plz[docs]
Release Rust crates from CI with a Release PR.
Continuous Integration	

rust-toolchain (github action)
Github action to install Rust components via rustup

rust-cache (github action)
Github action to cache compilation artifacts and speed up subsequent runs.

install-action (github action)
GitHub Action for installing development tools (mainly from GitHub Releases).
Math / Scientific

The num crate is trusted and has a variety of numerical functionality that is missing from the standard library.
Use Case	Recommended Crates
Abstracting over different number types	

num-traits[docs]
Traits like Number, Add, etc that allow you write functions that are generic over the specific numeric type
Big Integers	

num-bigint[docs]
It's not the fastest, but it's part of the trusted num library.

malachite[docs]
LGPL licensed. Much faster than num-bigint while still being pure-Rust.

rug[docs]
LGPL licensed. Wrapper for the GMP C library. Much faster than num-bigint.
Big Decimals	

rust_decimal[docs]
The binary representation consists of a 96 bit integer number, a scaling factor used to specify the decimal fraction and a 1 bit sign.
Sortable Floats	

ordered-float[docs]
Float types that don't allow NaN and are therefore orderable. You can also use the total_cmp method from the standard library like .sort_by(|a, b| a.total_cmp(&b)).
Linear Algebra	

nalgebra[docs]
General-purpose linear algebra library with transformations and statically-sized or dynamically-sized matrices. However it supports only vectors (1d) and matrices (2d) and not higher-dimensional tensors.

ndarray[docs]
Less featureful than nalgebra but supports arbitrarily dimensioned arrays
DataFrames	

polars[docs]
Similar to the Pandas library in Python but in pure Rust. Uses the Apache Arrow Columnar Format as the memory model.

datafusion[docs]
Apache DataFusion is an in-memory query engine that uses Apache Arrow as the memory model
FFI / Interop

Crates that allow Rust to interact with code written in other languages.
Use Case	Recommended Crates
C	

bindgen[docs]
Generate Rust bindings to C libraries

cbindgen[docs]
Generate C bindings to Rust libraries

cc[docs]
Compile and link C code as part of your Cargo build
C++	

cxx[docs]
Safe C++ <-> Rust interop by generating code for both sides.
Python	

pyo3[docs]
Supports both calling python code from Rust and exposing Rust code to Python
Node.js	

napi[docs]
is a framework for building pre-compiled Node.js addons in Rust.

neon[docs]
Slower than napi, but also widely used and well-maintained
Ruby	

magnus[docs]
Ruby bindings for Rust. Write Ruby extension gems in Rust, or call Ruby from Rust. Supported by Ruby's rubygems and bundler

rutie[docs]
Supports both embedding Rust into Ruby applications and embedding Ruby into Rust applications
Objective-C	

objc2[docs]
Sound and Idiomatic Rust to Objective-C interface and runtime bindings. Main crate in the objc2 project.
Java/JVM	

jni[docs]
Implement Java methods for JVM and Android in Rust. Call Java code from Rust. Embed JVM in Rust applications.

duchess[docs]
Autogenerates safe wrappers so safe Rust code can invoke methods on Java objects. No unsafe code required. Limited support for calling Rust from Java.
Lua	

mlua[docs]
Bindings to Lua 5.4, 5.3, 5.2, 5.1 (including LuaJIT)
Dart/Flutter	

flutter_rust_bridge[docs]
Works with Dart with or without Flutter
Erlang/Elixir	

rustler[docs]
Safe Rust bridge for creating Erlang NIF functions
Kotlin/Swift/Python/Ruby	

uniffi[docs]
Share Rust codebase to create cross-platform apps (also 3rd party support for Kotlin Multiplatform, Go, C#, Dart)
Cryptography

Crates that provide implementations of cryptographic algorithms. This section attempts to list the best crates for the listed algorithms, but does not intend to make recommendations for the algorithms themselves.
Use Case	Recommended Crates
Password Hashing	

For more algorithms, see Rust Crypto Password Hashes.

argon2[docs]

scrypt[docs]

bcrypt[docs]
General Purpose Hashing	

For more algorithms, see Rust Crypto Hashes.

blake3[docs]

sha2[docs]
AEAD Encryption	

For more algorithms, see Rust Crypto AEADs.

aes-gcm-siv[docs]

aes-gcm[docs]

chacha20poly1305[docs]
RSA	

rsa[docs]
Digital Signatures	

For more algorithms, see Rust Crypto Signatures.

ed25519[docs]
Use in conjunction with the ed25519-dalek crate.

ecdsa[docs]

dsa[docs]
Certificate Formats	

For more formats, see Rust Crypto Formats.

der[docs]

pem-rfc7468[docs]

pkcs8[docs]

x509-cert[docs]
TLS / SSL	

rustls[docs]
Rustls is a modern TLS library that aims to provide a good level of cryptographic security and no unsafe features or obsolete cryptography by default.

native-tls[docs]
Delegates to the system TLS implementations on windows and macOS, and uses OpenSSL on linux.
See also(click to open)



Utilities	

subtle[docs]
Utilities for writing constant-time algorithms

zeroize[docs]
Securely erase memory
Networking

TCP, HTTP, GRPc, etc. And the executors required to do asynchronous networking.
Async Foundations

To do async programming using the async-await in Rust you need a runtime to execute drive your Futures.
Use Case	Recommended Crates
General Purpose Async Executors	

tokio[docs]
The oldest async runtime in the Rust ecosystem and still the most widely supported. Recommended for new projects.

futures-executor[docs]
A minimal executor. In particular, the block_on function is useful if you want to run an async function synchronously in codebase that is mostly synchronous.

smol[docs]
A small and modular async runtime. Since the implementation is modularized in smaller crates, you can directly use only the required crates instead of depending on the entire runtime.
Async Utilities	

futures[docs]
Utility functions for working with Futures and Streams

async-trait[docs]
Provides a workaround for the lack of language support for async functions in traits
io_uring	

glommio[docs]
Use if you need io_uring support. Still somewhat experimental but rapidly maturing.
HTTP

HTTP client and server libraries, as well as lower-level building blocks.
Use Case	Recommended Crates
Types & Interfaces	

http[docs]
The `http` crate doesn't actually contain an HTTP implementation. Just types and interfaces to help interoperability.
Low-level HTTP Implementation	

hyper[docs]
A low-level HTTP implementation (both client and server). Implements HTTP/1, and HTTP/2. Works best with the tokio async runtime, but can support other runtimes.
HTTP Client	

reqwest[docs]
Full-fat HTTP client. Can be used in both synchronous and asynchronous code. Requires tokio runtime.

ureq[docs]
Minimal synchronous HTTP client focused on simplicity and minimising dependencies.
HTTP Server	

axum[docs]
A minimal and ergonomic framework. An official part of the tokio project. Recommend for most new projects.

actix-web[docs]
A performance focused framework. All Rust frameworks are fast, but choose actix-web if you need the absolutely maximum performance.
See also(click to open)




GraphQL Server	

async-graphql[docs]
A high-performance graphql server library that's fully specification compliant. Integrates with actix-web, axum, poem, rocket, tide, warp.
Websockets

This section includes libraries for you to use just websockets. However note that many of the HTTP server frameworks in the section above also support websockets
Use Case	Recommended Crates
Low-level	

tungstenite[docs]
Low-level crate that others build on
General Purpose	

tokio-tungstenite[docs]
If you are using the tokio executor

async-tungstenite[docs]
If you are using the async-std executor
gRPC

Use Case	Recommended Crates
General Purpose	

tonic[docs]
gRPC over HTTP/2 with full support for asynchronous code. Works with tokio
D-Bus

For cross-platform D-Bus clients and services.
Use Case	Recommended Crates
General Purpose	

zbus[docs]
A Rust-only (a)sync implementation of the protocol. Provides high-level proxies and zbus_xmlgen for scaffolding. Includes a book for D-Bus/zbus beginners.
Bindings	

dbus[docs]
Bindings for the battle-tested libdbus implementation. Has sister crates for asynchrony, codegen, etc.
Databases

SQL Databases

The multi-database options (SQLx and Diesel) are generally quite good, and worth considering even if you only need support for a single database.
Use Case	Recommended Crates
Multi Database	

sqlx[docs]
Works with Postgres, MySQL, SQLite, and MS SQL.
Supports compile time checking of queries. Async: supports both tokio and async-std.
ORMs	

diesel[docs]
Has excellent performance and takes an approach of strict compile time guarantees. The main crate is Sync only, but diesel-async provides an async connection implementation.

sea-orm[docs]
Built on top of sqlx (see above). There is also a related sea-query crate that provides a query builder without full ORM functionality.
Postgres	

tokio-postgres[docs]
Postgres-specific library. Performs better than SQLx
MySQL	

mysql_async[docs]
Has a poorly designed API. Prefer SQLx or Diesel for MySQL
SQLite	

rusqlite[docs]
Provides a sync API to SQLite + provides access to advanced sqlite features.
MS SQL	

tiberius[docs]
MS SQL specific library. Has better support for advanced column types than SQLx.
Oracle	

diesel-oci[docs]
Diesel backend and connection implementation for oracle databases

oracle[docs]
Rust bindings to ODPI-C

sibyl[docs]
An OCI-based interface supporting both blocking (threads) and nonblocking (async) AP
Other Databases

Use Case	Recommended Crates
Redis	

redis[docs]
MongoDB	

mongodb[docs]
ElasticSearch	

elasticsearch[docs]
LMDB	

The rkv crate depends on the lmdb-rkv dependency which is archived and is inactive.

heed[docs]
A fully typed LMDB wrapper with minimum overhead.
Rocks DB	

rocksdb[docs]
Cassandra	

cassandra-protocol[docs]
Low-level Cassandra protocol implementation.

cdrs-tokio[docs]
High-level async Cassandra driver.
Utilities

Use Case	Recommended Crates
Connection pool	

deadpool[docs]
A dead simple async pool for connections and objects of any type.
CLIs

Argument Parsing

See argparse-benchmarks-rs for a full comparison of the crates mentioned here and more.
Use Case	Recommended Crates
Fully-featured	

clap[docs]
Ergonomic, battle-tested, includes the kitchen sink, and is fast at runtime. However compile times can be slow
See also(click to open)


Minimal	

lexopt[docs]
Fast compile times, fast runtime, pedantic about correctness. API is less ergonomic

pico-args[docs]
Fast compile times, fast runtime, more lax about correctness. API is more ergonomic
Utility

Helpers that are often useful when implementing CLIs
Use Case	Recommended Crates
Globbing	

globset[docs]
High-performance globbing that allows multiple globs to be evaluated at once
Directory walking	

walkdir[docs]
Basic recursive filesystem walking.

ignore[docs]
Recursive filesystem walking that respects ignore files (like .gitignore)
File watching	

notify[docs]
Watch files or directories and execute a function when they change
User directories	

dirs[docs]
Provide platform-specific locations for configuration, cache, and other data

directories[docs]
A higher-level library that can also compute paths for applications
See also(click to open)


Terminal Rendering

For fancy terminal rendering and TUIs. The crates recommended here work cross-platform (including windows).
Use Case	Recommended Crates
Coloured Output	

termcolor[docs]
Cross-platform terminal colour output
Progress indicators	

indicatif[docs]
Progress bars and spinners
TUI	

ratatui[docs]
A high-level TUI library with widgets, layout, etc.

crossterm[docs]
Low-level cross-platform terminal rendering and event handling
Interactive prompts	

inquire[docs]
Ask for confirmation, selection, text input and more
Concurrency

Data Structures

Use Case	Recommended Crates
Mutex	

parking_lot[docs]
std::sync::Mutex also works fine. But Parking Lot is faster.
Atomic pointer swapping	

arc-swap[docs]
Useful for sharing data that has many readers but few writers
Concurrent HashMap	

See conc-map-bench for comparative benchmarks of concurrent HashMaps.

dashmap[docs]
The fastest for general purpose workloads

papaya[docs]
Particularly good for read-heavy workloads.
Channels	

See communicating-between-sync-and-async-code for notes on when to use async-specific channels vs general purpose channels.

crossbeam-channel[docs]
The same channel algorithm as in the standard library but with a more powerful API, offering a Go-like 'select' feature.

flume[docs]
Smaller and simpler than crossbeam-channel and almost as fast

tokio[docs]
Tokio's sync module provides channels for using in async code

postage[docs]
Channels that integrate nicely with async code, with different options than Tokio
Parallel computation	

rayon[docs]
Convert sequential computation into parallel computation with one call - `par_iter` instead of `iter`
Graphics

GUI

Use Case	Recommended Crates
GTK	

gtk4[docs]
Rust bindings to GTK4. These are quite well supported, although you'll often need to use the C documentation.

relm4[docs]
A higher-level library that sits on top of gtk4-rs
Frontend Web GUI	

leptos[docs]

dioxus-web[docs]
Webview-based GUI	

tauri[docs]
Electron-like web-based UI. Except it uses system webviews rather than shipping chromium, and non-UI code is written in Rust rather than node.js

dioxus-desktop[docs]
Uses the same webview as Tauri for rendering but the UI is defined in Rust/Dioxus rather than JavaScript. Dioxus runs outside the webview with the framework handling IPC to update the DOM
Native GUI	

iced[docs]
Retained mode UI with a nice API.

egui[docs]
Immediate-mode UI with lots of widgets. Very useable out of the box if your needs are simple and you don't need to customise the look and feel

slint[docs]
A stable and feature-rich UI toolkit with a declarative language. Licensed under GPL, royalty-free for desktop/mobile, or with paid options for proprietary embedded use.

gpui[docs]
High performance framework used in the Zed text editor. However, focus has recently moved away from community contributions.
See also(click to open)









Window creation	

winit[docs]
The defacto standard option. Uses an event loop based architecture. Widely used and should probably be the default choice.
See also(click to open)



2D Renderers	

skia-safe[docs]
Bindings to the Skia C++ library. The most complete option with excellent performance. However, it can be difficult to get it to compile.

vello[docs]
WGPU based and uses cutting edge techniques to render vector paths using the GPU.

vello_cpu[docs]
Pure-CPU (no GPU) rendering with excellent performance (multithreaded and SIMD-accelerated.
See also(click to open)




UI layout	

taffy[docs]
Supports Flexbox and CSS Grid algorithms.

morphorm[docs]
Implements an algorithm based on Figma's AutoLayout
Text layout	

Parley and Cosmic-Text are more similar than they are different. Both build on top of Fontations and HarfRust, and handle rich text and BiDi.

parley[docs]
Supports advanced layout features like laying out boxes inline with text.

cosmic-text[docs]
Has better support for large buffers of monospace text
Accessibility	

accesskit[docs]
Allows you to export a semantic tree representing your UI to make accessible to screen readers and other assistive technologies
Clipboard	

arboard[docs]
A fork of rust-clipboard that supports copy and pasting of both text and images on Linux (X11/Wayland), MacOS and Windows.
File Dialogs	

rfd[docs]
Platform-native open/save file dialogs. Can be used in conjunction with other UI libraries.
Game Development

Use Case	Recommended Crates
Game Engines	

bevy[docs]
An ECS based game engine, good for 3D but also capable of 2D.

fyrox[docs]
An OOP-focused game engine with 3D and 2D support and a full GUI scene editor.

ggez[docs]
A simpler option for 2d games only.

macroquad[docs]
A simple and easy to use 2d game library, great for beginners.
3D Math	

glam[docs]
Fast math library optimised for game development use cases


# Fjall DB

Convert the entire VRCX-0 DB over to Fjall instead. Fjall is an extremely fast embedded KV database made in Rust. You should make migrations so that anyone coming over from VRCX-0 can simply open this and they will have their database in Fjall instead.

# awesome-rust crates

Tooling, more optimizations?, etc. etc. lower memory usage?

https://github.com/rust-unofficial/awesome-rust

# Proper nix flake set to nixos-unstable

# Group Activity
In the right sidebar as well as to the left sidebar (in cards), show the active group instances, do not show empty (0 players) group instances (make filters for this, but keep that as a default). All of it should be customizable


Do this when you are done with everything above:
# Audit the entire codebase for memory issues, bugs, performance problems etc. memory allocation and heap problems.
