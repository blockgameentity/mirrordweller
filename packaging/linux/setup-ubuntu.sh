#!/usr/bin/env bash
# Installs what packaging/linux/package.sh needs in an ubuntu:24.04 container on x86_64.
#
#   packaging/linux/setup-ubuntu.sh [x86_64|aarch64]
set -euo pipefail
arch=${1:-x86_64}
export DEBIAN_FRONTEND=noninteractive

packages=(appstream build-essential ca-certificates curl desktop-file-utils file git jq pkg-config)
if [ "$arch" = aarch64 ]; then
  # Ubuntu keeps its Arm packages on another server.
  dpkg --add-architecture arm64
  sed -i '/^Types:/a Architectures: amd64' /etc/apt/sources.list.d/ubuntu.sources
  cat > /etc/apt/sources.list.d/arm64.sources <<'EOF'
Types: deb
Architectures: arm64
URIs: http://ports.ubuntu.com/ubuntu-ports/
Suites: noble noble-updates noble-security
Components: main universe
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
EOF
  packages+=(g++-aarch64-linux-gnu libdbus-1-dev:arm64)
else
  packages+=(libdbus-1-dev)
fi
# Ubuntu may replace a package after its index was read, which then gives a 404: read it again.
for attempt in 1 2 3; do
  apt-get update && apt-get install -y --no-install-recommends "${packages[@]}" && break
  [ "$attempt" -lt 3 ] || exit 1
  sleep 30
done

curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
  sh -s -- -y --profile minimal --target "$arch-unknown-linux-gnu"
