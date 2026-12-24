#!/usr/bin/env bash
# Writes the AltStore source that offers one .ipa, to standard output.
#
#   packaging/ios/altstore.sh <the .ipa> <its download address> <ios-info.json> <date>
#
# AltStore refuses an .ipa that disagrees with its source, so the version, build and oldest iOS
# come from the app's own Info.plist, which packaging/ios/package.sh leaves in ios-info.json.
# Only this one build is listed: older nightlies are deleted after a while.
set -euo pipefail
[ $# -eq 4 ] || { sed -n '2,8p' "$0" >&2; exit 2; }

jq --arg url "$2" --arg date "$4" --argjson size "$(stat -c %s "$1")" '
  "https://github.com/blockgameentity/mirrordweller" as $website |
  "https://raw.githubusercontent.com/blockgameentity/mirrordweller/master/packaging/ios/icon.png" as $icon |
  "#4b48b0" as $tint |
  "Companion app for VRChat: friends, instances, history, favourites and groups. Not made or endorsed by VRChat. Nightly builds are untested, so expect bugs." as $about |
  {
    name: .CFBundleDisplayName,
    subtitle: "Nightly builds",
    description: $about,
    iconURL: $icon,
    website: $website,
    tintColor: $tint,
    apps: [{
      name: .CFBundleDisplayName,
      bundleIdentifier: .CFBundleIdentifier,
      developerName: "blockgameentity",
      subtitle: "Companion app for VRChat",
      localizedDescription: $about,
      iconURL: $icon,
      tintColor: $tint,
      category: "social",
      versions: [{
        version: .CFBundleShortVersionString,
        buildVersion: .CFBundleVersion,
        date: $date,
        downloadURL: $url,
        size: $size,
        minOSVersion: .MinimumOSVersion,
        localizedDescription: "Nightly build."
      }],
      appPermissions: {
        entitlements: [],
        privacy: with_entries(select(.key | test("^NS.+UsageDescription$")))
      }
    }],
    news: []
  }' "$3"
