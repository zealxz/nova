#!/usr/bin/env sh
set -eu

REPO="zealxz/nova"
INSTALL_DIR="${NOVA_INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS:$ARCH" in
  Linux:x86_64|Linux:amd64)
    ASSET="nova-linux-x86_64.tar.gz"
    ;;
  Darwin:arm64|Darwin:aarch64)
    ASSET="nova-macos-arm64.tar.gz"
    ;;
  *)
    echo "Unsupported platform: $OS/$ARCH (pre-built binaries cover Linux x86_64 and macOS arm64; build from source with cargo build --release -p nova-cli)" >&2
    exit 1
    ;;
esac

if [ -n "${NOVA_VERSION:-}" ]; then
  TAG="$NOVA_VERSION"
else
  TAG="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" | sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
fi

if [ -z "$TAG" ]; then
  echo "Failed to resolve latest release tag for $REPO" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

BASE_URL="https://github.com/$REPO/releases/download/$TAG"
echo "Installing Nova $TAG ($ASSET)..."
curl -fsSL "$BASE_URL/$ASSET" -o "$TMP_DIR/$ASSET"
curl -fsSL "$BASE_URL/$ASSET.sha256" -o "$TMP_DIR/$ASSET.sha256"

(
  cd "$TMP_DIR"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -c "$ASSET.sha256"
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 -c "$ASSET.sha256"
  else
    echo "Warning: neither sha256sum nor shasum found; skipping checksum verification" >&2
  fi
  tar -xzf "$ASSET"
)

mkdir -p "$INSTALL_DIR"
install -m 0755 "$TMP_DIR/nova" "$INSTALL_DIR/nova"

echo ""
echo "Nova $TAG installed to $INSTALL_DIR/nova"
echo "Quickstart:"
echo "  nova init --seed-demo"
echo "  nova serve --bind 127.0.0.1:18780 --seed-demo"
echo "  # Open http://127.0.0.1:18780/hub/"
