#!/usr/bin/env bash
# Compile the packaged gallery as a separate downstream application.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
CARGO_TARGET_DIR=$(realpath -m "$CARGO_TARGET_DIR")
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cargo package --locked --list "$@" | tee "$tmp/files"
if grep -Ev '^(LICENSE-(MIT|APACHE)$|src/|examples/|Cargo\.(lock|toml(\.orig)?)$|(README|CHANGELOG)\.md$|\.cargo_vcs_info\.json$)' "$tmp/files"; then
    echo "Unexpected file in package" >&2
    exit 1
fi
cargo package --locked --no-verify "$@"
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
mkdir -p "$tmp/library" "$tmp/src"
# Use extraction time so the shared target cannot reuse an older local crate.
tar -xmzf "$CARGO_TARGET_DIR/package/charlotte-gpui-$version.crate" -C "$tmp/library" --strip-components=1
for license in LICENSE-MIT LICENSE-APACHE; do
    cmp "$license" "$tmp/library/$license"
done
cp "$tmp/library/examples/gallery.rs" "$tmp/src/main.rs"
cp -R "$tmp/library/examples/gallery" "$tmp/src/"
cp Cargo.lock "$tmp/"
cat >"$tmp/Cargo.toml" <<'TOML'
[package]
name = "charlotte-consumer"
version = "0.0.0"
edition = "2024"
publish = false
[features]
labs = ["charlotte-gpui/labs"]
[dependencies]
charlotte-gpui = { path = "library" }
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["wayland", "x11"] }
TOML
cd "$tmp"
cargo build
cargo tree --locked -p charlotte-gpui --depth 0 --format '{f}' > default-features
if grep -qw labs default-features; then
    echo "Labs unexpectedly enabled by default" >&2
    exit 1
fi
cargo build --locked --features labs
