#!/usr/bin/env bash
# Build lightmime's .deb from the release binary in target/release, with cargo-deb (settings in crates/lightmime/Cargo.toml).
#
# Usage: packaging/linux/deb.sh OUTPUT
#   Run it after `cargo build --release -p lightmime`, on Debian or Ubuntu: dpkg-shlibdeps works out the library
#   dependencies from that system, so build on the oldest release the package supports.
set -euo pipefail

output=${1:?usage: deb.sh OUTPUT}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
release=${CARGO_TARGET_DIR:-$root/target}/release

# The unit in contrib/ runs ~/.local/bin/lightmime, where the docs install the tarball by hand.
sed 's|^ExecStart=.*|ExecStart=/usr/bin/lightmime run|' "$root/contrib/lightmime.service" >"$release/lightmime.service"
cargo deb --manifest-path "$root/crates/lightmime/Cargo.toml" --no-build --output "$output"
