# The Rune desktop app (crates/gui-rune). Its dependencies build as their own
# derivation, so the cache still serves them when only the app's code changed.
{ pkgs, craneLib }:
let
  inherit (pkgs) lib;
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
  common = {
    pname = "vrcx-rune";
    inherit (craneLib.crateNameFromCargoToml { cargoToml = ../crates/gui-rune/Cargo.toml; }) version;
    src = lib.fileset.toSource {
      root = ../.;
      # What cargo reads: a change to the docs rebuilds nothing.
      fileset = lib.fileset.unions [
        ../Cargo.toml
        ../Cargo.lock
        ../.cargo
        ../crates
        # The notices shipped with the program, and what writes them.
        ../scripts
        ../LICENSE
        ../LICENSES
        ../NOTICE
        ../DISCLAIMER.txt
      ];
    };
    cargoVendorDir = craneLib.vendorCargoDeps {
      cargoLock = ../Cargo.lock;
      # Rune's repository carries leftovers of vendored crates, and an experiment
      # outside its workspace. Cargo refuses to package either.
      overrideVendorGitCheckout =
        packages: drv:
        if lib.any (p: p.name == "rune") packages then
          drv.overrideAttrs {
            postPatch = ''
              rm -rf spikes
              find . -name Cargo.toml.orig -delete
              cp ${./patches/rune-fontconfig-low-heap.rs} crates/rune-text/src/fonts/system_fonts/fontconfig.rs
            '';
            # Its crates read each other's files (fonts, shaders) by relative path,
            # so they keep their places in the repository and are linked from there.
            # Cargo skips entries that start with a dot.
            postInstall = ''
              mkdir $out/.repository
              cp -r LICENSE Cargo.toml crates themes tools vendor $out/.repository/
              for crate in $out/.repository/crates/*/; do
                name=$(basename "$crate")
                for packaged in "$out/$name"-[0-9]*; do
                  [ -d "$packaged" ] || continue
                  cp "$packaged"/{Cargo.toml,.cargo-checksum.json} "$crate"
                  rm -r "$packaged"
                  ln -s ".repository/crates/$name" "$packaged"
                done
              done
            '';
          }
        else
          drv;
    };
    strictDeps = true;
    cargoExtraArgs = "--locked -p vrcx-0-gui-rune";
    # Tests run from a checkout; some need a display and system fonts.
    doCheck = false;
    nativeBuildInputs = with pkgs; [
      pkg-config
      makeWrapper
    ];
    buildInputs = with pkgs; [
      alsa-lib
      dbus
      openssl
    ];
  };
in
craneLib.buildPackage (
  common
  // {
    cargoArtifacts = craneLib.buildDepsOnly common;
    # Only the program itself links it.
    buildInputs = common.buildInputs ++ [ pkgs.libxkbcommon ];
    nativeBuildInputs = common.nativeBuildInputs ++ [ pkgs.nodejs_24 ];
    postInstall = ''
      node scripts/generate-third-party-licenses.ts --app $out/share/vrcx-0/licenses \
        --target ${pkgs.stdenv.hostPlatform.rust.rustcTarget}
      cp -r LICENSE NOTICE DISCLAIMER.txt LICENSES $out/share/vrcx-0/licenses/
      wrapProgram $out/bin/vrcx-0-gui \
        --prefix PATH : ${lib.makeBinPath [ pkgs.fontconfig.bin ]} \
        --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs} \
        --suffix LD_LIBRARY_PATH : /run/opengl-driver/lib
    '';
    meta = {
      description = "VRChat companion app, drawn with Rune";
      license = lib.licenses.gpl3Only;
      mainProgram = "vrcx-0-gui";
      platforms = lib.platforms.linux;
    };
  }
)
