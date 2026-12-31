#!/bin/sh
# Builds his body for Macs, on a Mac with Rust (rustup) and Xcode's command line tools: body/bin/pixi-macos, one file for Apple
# silicon and Intel, signed ad hoc, and its SHA-256 beside it.
#
#   scripts/build-body.sh
set -eu
cd "$(dirname "$0")/../body"
name=pixi-macos
export MACOSX_DEPLOYMENT_TARGET=14.0
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for target in aarch64-apple-darwin x86_64-apple-darwin; do
	rustup target add "$target"
	# No path of the computer it was built on.
	RUSTFLAGS="--remap-path-prefix=$PWD=body --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" \
		cargo build --release --locked --target "$target"
done
xcrun lipo -create target/aarch64-apple-darwin/release/desktop-creature target/x86_64-apple-darwin/release/desktop-creature \
	-output "$work/$name"
# A page of it that is not as signed ends it: what macOS recognizes a process by holds for every byte it runs.
codesign --force --sign - --options hard,kill --identifier badlogic.pixi "$work/$name"
mkdir -p bin
mv -f "$work/$name" "bin/$name"
(cd bin && shasum -a 256 "$name" | tee "$name.sha256")
