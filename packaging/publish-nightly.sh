#!/usr/bin/env bash
# Publishes the nightly workflow's builds as a pre-release, and the .ipa in the AltStore source.
#
#   GH_REPO=… GH_TOKEN=… packaging/publish-nightly.sh <folder with the builds>
#
# FAILED may name the systems that did not build. Run by .github/workflows/nightly.yml.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:?which folder holds the builds?}"

KEEP=14
short=${GITHUB_SHA:0:7}
tag=nightly-$(date -u +%Y%m%d)-$short
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# For the AltStore source, not for people.
if [ -f ios-info.json ]; then mv ios-info.json "$work/"; fi
sha256sum -- * > "$work/SHA256SUMS.txt"
mv "$work/SHA256SUMS.txt" .

{
  cat <<EOF
Built from \`nightly\` at $GITHUB_SHA. Nobody has tested it, so expect bugs, and back up your data first.

| System | File |
| --- | --- |
| Windows 10 and 11 | \`-windows-x86_64-setup.exe\`, or \`-portable.zip\` without an installer |
| Linux with glibc 2.39 or newer | \`-linux-x86_64.AppImage\` or \`-linux-aarch64.AppImage\` |
| macOS 13 and newer | \`-macos-universal.zip\` |
| Android 8 and newer | \`-android-arm64-v8a.apk\`; \`x86_64\` is for emulators |
| iOS 15 and newer | \`-ios-unsigned.ipa\` |

- **Windows** warns about an unknown publisher: choose *More info*, then *Run anyway*.
- **macOS** says the app is damaged, because it is not notarised. Move it to Applications and run \`xattr -dr com.apple.quarantine /Applications/Mirrordweller.app\` once.
- **iOS** takes it only through AltStore, SideStore or Sideloadly, which sign it with your own Apple ID. The AltStore source is \`https://raw.githubusercontent.com/$GH_REPO/altstore/altstore.json\`.
EOF
  # Only the names, one space apart.
  failed=$(xargs <<< "${FAILED:-}")
  if [ -n "$failed" ]; then
    echo
    echo "**Missing, because the build failed:** ${failed// /, }. See [the run]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID)."
  fi
} > "$work/notes.md"

# Built again from the same commit on the same day: the new files take over.
if gh release view "$tag" >/dev/null 2>&1; then gh release delete "$tag" --cleanup-tag --yes; fi
gh release create "$tag" --target "$GITHUB_SHA" --title "Nightly $(date -u +%Y-%m-%d) ($short)" \
  --notes-file "$work/notes.md" --prerelease --latest=false -- *

gh release list --limit 200 --json tagName,isPrerelease,createdAt --jq "
  [.[] | select(.isPrerelease and (.tagName | startswith(\"nightly-\")))]
  | sort_by(.createdAt) | reverse | .[$KEEP:] | .[].tagName" |
  while read -r old; do gh release delete "$old" --cleanup-tag --yes; done

# A failed iOS build keeps the last good one in the source.
ipa=$(find . -maxdepth 1 -name '*-ios-unsigned.ipa' -printf %f)
if [ -n "$ipa" ] && [ -f "$work/ios-info.json" ]; then
  "$here/ios/altstore.sh" "$ipa" "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/releases/download/$tag/$ipa" \
    "$work/ios-info.json" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$work/altstore.json"
  # The branch holds nothing but this file, and is made the first time.
  if ! gh api "repos/$GH_REPO/git/ref/heads/altstore" >/dev/null 2>&1; then
    tree=$(jq -n --rawfile content "$work/altstore.json" \
      '{tree: [{path: "altstore.json", mode: "100644", type: "blob", content: $content}]}' |
      gh api "repos/$GH_REPO/git/trees" --input - --jq .sha)
    commit=$(gh api "repos/$GH_REPO/git/commits" -f message="$tag" -f tree="$tree" --jq .sha)
    gh api "repos/$GH_REPO/git/refs" -f ref=refs/heads/altstore -f sha="$commit" --jq .ref
  else
    sha=$(gh api "repos/$GH_REPO/contents/altstore.json?ref=altstore" --jq .sha)
    gh api -X PUT "repos/$GH_REPO/contents/altstore.json" -f branch=altstore -f message="$tag" \
      -f sha="$sha" -f content="$(base64 -w0 "$work/altstore.json")" --jq .commit.sha
  fi
fi
