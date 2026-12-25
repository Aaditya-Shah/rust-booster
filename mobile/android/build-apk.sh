#!/usr/bin/env bash
# Builds a signed Rust Booster APK (arm64 phones + x86_64 emulators).
# Needs: Android SDK (ANDROID_HOME) with build-tools and a platform, the NDK, cargo-ndk.
# Signing: set KEYSTORE, KEYSTORE_PASS and KEY_ALIAS, or a throwaway key is made.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
CODE=${VERSION_CODE:-$(echo "$VERSION" | awk -F. '{print $1*10000+$2*100+$3}')}
BT=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
PLATFORM=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)/android.jar
OUT=build/android
rm -rf "$OUT" && mkdir -p "$OUT"

# 16 KB page alignment, required for new Android 15+ devices.
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-z,max-page-size=16384"
cargo ndk -t arm64-v8a -t x86_64 -P 26 -o "$OUT/lib" build --release

"$BT/aapt2" compile --dir android/res -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/unsigned.apk" -I "$PLATFORM" \
  --manifest android/AndroidManifest.xml "$OUT/res.zip" \
  --min-sdk-version 26 --target-sdk-version 34 \
  --version-code "$CODE" --version-name "$VERSION"
(cd "$OUT" && zip -q -r -0 unsigned.apk lib)
"$BT/zipalign" -f -p 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"

if [ -z "${KEYSTORE:-}" ]; then
  KEYSTORE="$OUT/throwaway.jks"; KEYSTORE_PASS=android; KEY_ALIAS=rustbooster
  keytool -genkeypair -keystore "$KEYSTORE" -storepass "$KEYSTORE_PASS" -keypass "$KEYSTORE_PASS" \
    -alias "$KEY_ALIAS" -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Rust Booster" >/dev/null 2>&1
fi
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass "pass:$KEYSTORE_PASS" --ks-key-alias "$KEY_ALIAS" \
  --out "$OUT/RustBooster-$VERSION-android.apk" "$OUT/aligned.apk"
"$BT/apksigner" verify "$OUT/RustBooster-$VERSION-android.apk"
rm -f "$OUT/throwaway.jks" "$OUT/unsigned.apk" "$OUT/aligned.apk"
ls -la "$OUT"/*.apk
