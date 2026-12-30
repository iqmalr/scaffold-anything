#!/usr/bin/env bash
set -euo pipefail

default_version=0.1.2
repo=iqmalr/scaffold-anything

version=${SANY_VERSION:-$default_version}
version=${version#v}
install_dir=${SANY_INSTALL_DIR:-$HOME/.local/bin}
base_url=${SANY_BASE_URL:-https://github.com/$repo/releases/download/v$version}

fail() {
  echo "install.sh: $*" >&2
  exit 1
}

command -v curl >/dev/null || fail "curl is required"
command -v tar >/dev/null || fail "tar is required"

case "$(uname -s)" in
  Linux) os=unknown-linux-gnu ;;
  Darwin) os=apple-darwin ;;
  *) fail "unsupported system $(uname -s). On Windows, download the zip from https://github.com/$repo/releases/tag/v$version" ;;
esac

case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) fail "unsupported architecture $(uname -m)" ;;
esac

if [ "$os" = apple-darwin ] && [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
  arch=aarch64
fi

if command -v sha256sum >/dev/null; then
  sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null; then
  sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
  fail "sha256sum or shasum is required to verify the download"
fi

name=sany-$version-$arch-$os
archive=$name.tar.gz

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

echo "Downloading $archive"
curl -fsSL -o "$work/$archive" "$base_url/$archive" || fail "could not download $base_url/$archive"
curl -fsSL -o "$work/sha256sums.txt" "$base_url/sha256sums.txt" || fail "could not download $base_url/sha256sums.txt"

expected=$(awk -v f="$archive" '$2 == f { print $1 }' "$work/sha256sums.txt")
[ -n "$expected" ] || fail "no checksum for $archive in sha256sums.txt"
[ "$(sha256 "$work/$archive")" = "$expected" ] || fail "checksum mismatch for $archive, nothing was installed"

tar -xzf "$work/$archive" -C "$work"
mkdir -p "$install_dir"
for binary in sany sany-mcp; do
  install -m 755 "$work/$name/$binary" "$install_dir/$binary"
done

echo "Installed sany and sany-mcp $version to $install_dir"
case ":$PATH:" in
  *":$install_dir:"*) ;;
  *) echo "Add $install_dir to your PATH to run them." ;;
esac
