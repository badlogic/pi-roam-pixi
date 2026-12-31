#!/bin/sh
# Builds his ears for Macs (`ears/`), on a Mac with Xcode's command line tools: body/ears/<arch>/, the three files of a Pixi.app, which
# his body carries and lays beside itself. Only when `ears/` changed: macOS asks anew for the microphone for every other build.
#
#   scripts/build-ears.sh
set -eu
cd "$(dirname "$0")/.."
for arch in arm64 x86_64; do
	app=$(mktemp -d)/Pixi.app
	mkdir -p "$app/Contents/MacOS" "body/ears/$arch"
	cp ears/Info.plist "$app/Contents/Info.plist"
	xcrun clang -arch "$arch" -mmacosx-version-min=14.0 -Os -fobjc-arc -Wall -Wextra -Wno-unused-parameter -Wl,-dead_strip -Wl,-x \
		-framework Foundation -framework AVFoundation -framework AudioToolbox -framework CoreAudio \
		-o "$app/Contents/MacOS/Pixi" ears/ears.m
	strip "$app/Contents/MacOS/Pixi"
	codesign --force --sign - --identifier badlogic.pixi.ears "$app"
	codesign --verify --strict "$app"
	cp "$app/Contents/MacOS/Pixi" "$app/Contents/_CodeSignature/CodeResources" "$app/Contents/Info.plist" "body/ears/$arch/"
	rm -rf "$(dirname "$app")"
done
ls -l body/ears/*/Pixi
