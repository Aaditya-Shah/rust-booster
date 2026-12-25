#!/usr/bin/env bash
# Runs on an emulator: installs the APK, opens every tab with made-up demo data,
# takes screenshots, then checks the app also runs with the emulator's own data.
set -uo pipefail
APK=$1; SHOTS=$2
PKG=com.aadityashah.rustbooster
ACT=$PKG/android.app.NativeActivity
mkdir -p "$SHOTS"
adb install -r "$APK"
# Clean status bar: fixed clock, full battery, no notifications.
adb shell settings put global sysui_demo_allowed 1
adb shell am broadcast -a com.android.systemui.demo -e command enter >/dev/null
adb shell am broadcast -a com.android.systemui.demo -e command clock -e hhmm 0941 >/dev/null
adb shell am broadcast -a com.android.systemui.demo -e command battery -e level 100 -e plugged false >/dev/null
adb shell am broadcast -a com.android.systemui.demo -e command notifications -e visible false >/dev/null
for p in home games boost network more; do
  adb shell am start -S -W -n "$ACT" --es demo 1 --es page "$p" >/dev/null
  sleep 7
  adb exec-out screencap -p > "$SHOTS/android-$p.png"
done
# Real run (emulator data only): must still be alive after 10 s.
adb shell am start -S -W -n "$ACT" >/dev/null
sleep 10
adb exec-out screencap -p > "$SHOTS/android-real-run.png"
adb logcat -d -v brief RustBooster:V AndroidRuntime:E System.err:W DEBUG:V libc:F "*:S" > "$SHOTS/logcat.txt" || true
if adb shell pidof "$PKG" >/dev/null; then echo "App is running"; else echo "App crashed"; cat "$SHOTS/logcat.txt"; exit 1; fi
