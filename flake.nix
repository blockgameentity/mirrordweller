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
            nodejs_24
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

        packages.default = import ./nix/package.nix {
          inherit pkgs;
          craneLib = (crane.mkLib pkgs).overrideToolchain pkgs.rust-bin.stable.latest.minimal;
        };

        formatter = pkgs.nixfmt-rfc-style;
      });
}
