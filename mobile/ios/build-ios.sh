#!/usr/bin/env bash
# Builds Rust Booster for iPhone/iPad: an unsigned .ipa (needs signing or a
# sideload tool to install) and a Simulator app. Run on a Mac with Xcode.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
BUILD=${BUILD_NUMBER:-1}
export IPHONEOS_DEPLOYMENT_TARGET=15.0
OUT=build/ios
rm -rf "$OUT" && mkdir -p "$OUT"
cargo build --release --target aarch64-apple-ios
cargo build --release --target aarch64-apple-ios-sim

bundle() { # target platform dest
  local app="$3/Rust Booster.app"
  mkdir -p "$app"
  cp "target/$1/release/rust-booster-mobile" "$app/"
  cp ios/AppIcon*.png "$app/"
  sed -e "s/VERSION/$VERSION/" -e "s/BUILD/$BUILD/" -e "s/PLATFORM/$2/" ios/Info.plist > "$app/Info.plist"
  plutil -convert binary1 "$app/Info.plist"
  printf 'APPL????' > "$app/PkgInfo"
}
bundle aarch64-apple-ios iPhoneOS "$OUT/device/Payload"
bundle aarch64-apple-ios-sim iPhoneSimulator "$OUT/sim"
codesign --force -s - "$OUT/sim/Rust Booster.app"   # Simulator accepts an ad-hoc signature
(cd "$OUT/device" && zip -q -r -y "../RustBooster-$VERSION-ios-unsigned.ipa" Payload)
(cd "$OUT/sim" && zip -q -r -y "../RustBooster-$VERSION-ios-simulator.zip" "Rust Booster.app")
ls -la "$OUT"/*.ipa "$OUT"/*.zip
