{
  description = "VRCX-0 desktop client";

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

        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rust-src" "rust-analyzer" "clippy" "rustfmt" ];
        };

        nativeDeps = with pkgs; [
          # Tauri / WebKitGTK stack
          pkg-config
          gobject-introspection
          gtk3
          webkitgtk_4_1
          librsvg
          libsoup_3
          glib
          cairo
          pango
          gdk-pixbuf
          atkmm
          harfbuzz
          dbus
          openssl
          libayatana-appindicator
          # audio / media helpers
          alsa-lib
          ffmpeg
          # misc runtime helpers used by the host crates
          xdotool
          libGL
          vulkan-loader
          wayland
          libxkbcommon
        ];

        runtimeLibs = with pkgs; [
          libGL
          vulkan-loader
          wayland
          libxkbcommon
          webkitgtk_4_1
          gtk3
          libsoup_3
        ];
      in {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustToolchain
            cargo-nextest
            nodejs_24
            bun
            typescript
            pnpm
            cargo-tauri
            cargo-deny
            cargo-audit
            pre-commit
          ] ++ nativeDeps;

          env = {
            RUST_BACKTRACE = "1";
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
            WEBKIT_DISABLE_COMPOSITING_MODE = "1";
          };

          shellHook = ''
            echo "VRCX-0 dev shell (nixos-unstable)"
            echo "  bun install && bun run tauri:dev"
          '';
        };

        packages.default = import ./nix/package.nix {
          inherit pkgs;
          craneLib = (crane.mkLib pkgs).overrideToolchain pkgs.rust-bin.stable.latest.minimal;
        };

        # The Tauri app. Its build downloads npm packages, which the Nix sandbox
        # refuses, so it is kept out of what the cache builds.
        legacyPackages.tauri = pkgs.stdenv.mkDerivation {
          pname = "vrcx-0";
          version = "2.35.0";
          src = ./.;

          nativeBuildInputs = with pkgs; [
            rustToolchain
            cargo-tauri
            nodejs_24
            bun
            pkg-config
            wrapGAppsHook3
            gobject-introspection
          ];

          buildInputs = nativeDeps;

          postPatch = ''
            substituteInPlace src-tauri/tauri.conf.json \
              --replace-fail '"beforeDevCommand": "npm run dev"' '"beforeDevCommand": ""' \
              --replace-fail '"beforeBuildCommand": "npm run build"' '"beforeBuildCommand": "bun run build"'
          '';

          buildPhase = ''
            runHook preBuild
            bun install --frozen-lockfile || bun install
            bun run build
            cargo tauri build --no-bundle
            runHook postBuild
          '';

          installPhase = ''
            runHook preInstall
            install -Dm755 target/release/vrcx-0 $out/bin/vrcx-0
            runHook postInstall
          '';

          meta = with pkgs.lib; {
            description = "VRCX-0 desktop client";
            platforms = platforms.linux;
          };
        };

        formatter = pkgs.nixfmt-rfc-style;
      });
}
