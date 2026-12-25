{
  description = "Mirrordweller, a VRChat companion app";

  # The public cache at nix.desu.re. Nix asks before it uses a flake's nixConfig.
  nixConfig = {
    extra-substituters = [ "https://nix.desu.re/desu" ];
    extra-trusted-public-keys = [ "desu:hGuTEgUS2RSA7zMvzOjAqHYNV3LUs6gZGym8Lkdkcck=" ];
  };

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    crane.url = "github:ipetkov/crane";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay, crane }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };

        # The desktop toolchain with other targets added.
        rustFor = pkgs: targets: pkgs.rust-bin.stable.latest.minimal.override {
          inherit targets;
          extensions = [ "clippy" ];
        };

        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rust-src" "rust-analyzer" "clippy" "rustfmt" ];
        };

        nativeDeps = with pkgs; [
          pkg-config
          alsa-lib
          dbus
          fontconfig
          libxkbcommon
          openssl
        ];

        # Loaded at run time (dlopen), so nothing links them.
        runtimeLibs = with pkgs; [
          fontconfig
          libGL
          libxkbcommon
          vulkan-loader
          wayland
          libx11
          libxcb
          libxcursor
          libxi
          libxrandr
        ];
      in {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustToolchain
            cargo-nextest
            mold
            cargo-deny
            cargo-audit
          ] ++ nativeDeps;

          env = {
            RUST_BACKTRACE = "1";
            CARGO_INCREMENTAL = "1";
            SCCACHE_ALLOW_INCREMENTAL = "1";
            CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C target-cpu=x86-64-v2 -C link-arg=-fuse-ld=mold";
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
          };

          shellHook = ''
            echo "Mirrordweller dev shell (nixos-unstable)"
            echo "  cargo run -p mirrordweller"
          '';
        };

        # `nix develop .#windows`: builds and packages the Windows app from Linux
        # (packaging/windows/package.sh).
        devShells.windows =
          let
            mingw = pkgs.pkgsCross.mingw-msvcrt-x86_64;
            cc = mingw.stdenv.cc;
          in
          pkgs.mkShell {
            packages = [
              (rustFor pkgs [ "x86_64-pc-windows-gnu" ])
              cc
              # dlltool, which windows-sys makes its import libraries with.
              cc.bintools.bintools
              pkgs.nsis
              pkgs.zip
            ];
            env = {
              CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "${cc}/bin/${cc.targetPrefix}cc";
              CC_x86_64_pc_windows_gnu = "${cc}/bin/${cc.targetPrefix}cc";
              CXX_x86_64_pc_windows_gnu = "${cc}/bin/${cc.targetPrefix}c++";
              AR_x86_64_pc_windows_gnu = "${cc}/bin/${cc.targetPrefix}ar";
              WINDRES = "${cc.bintools.bintools}/bin/${cc.targetPrefix}windres";
              # The cross compiler sets CC for everything, so build scripts need their own.
              CC_x86_64_unknown_linux_gnu = "${pkgs.stdenv.cc}/bin/cc";
              CXX_x86_64_unknown_linux_gnu = "${pkgs.stdenv.cc}/bin/c++";
              AR_x86_64_unknown_linux_gnu = "${pkgs.stdenv.cc.bintools.bintools}/bin/ar";
              # aws-lc wants <sched.h> and Rust's std libpthread, both from winpthreads.
              CFLAGS_x86_64_pc_windows_gnu = "-I${mingw.windows.pthreads}/include";
              CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = "-L native=${mingw.windows.pthreads}/lib";
            };
          };

        # `nix develop .#android`: the Android SDK and NDK, a JDK and Kotlin
        # (packaging/android/package.sh).
        devShells.android =
          let
            # The SDK is unfree and has a licence to accept; nothing else here is.
            androidPkgs = import nixpkgs {
              inherit system overlays;
              config = {
                allowUnfree = true;
                android_sdk.accept_license = true;
              };
            };
            sdk = (androidPkgs.androidenv.composeAndroidPackages {
              platformVersions = [ "35" ];
              buildToolsVersions = [ "35.0.0" ];
              includeNDK = true;
            }).androidsdk;
            home = "${sdk}/libexec/android-sdk";
          in
          androidPkgs.mkShell {
            packages = [
              (rustFor androidPkgs [ "aarch64-linux-android" "x86_64-linux-android" ])
              sdk
              androidPkgs.jdk17
              androidPkgs.jq
              androidPkgs.kotlin
              androidPkgs.zip
            ];
            env = {
              ANDROID_HOME = home;
              ANDROID_NDK_LATEST_HOME = "${home}/ndk-bundle";
              JAVA_HOME = "${androidPkgs.jdk17}";
            };
          };

        packages.default = import ./nix/package.nix {
          inherit pkgs;
          craneLib = (crane.mkLib pkgs).overrideToolchain pkgs.rust-bin.stable.latest.minimal;
        };

        formatter = pkgs.nixfmt-rfc-style;
      });
}
