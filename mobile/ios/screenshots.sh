#!/usr/bin/env bash
# Boots an iPhone Simulator, opens every tab with made-up demo data and saves screenshots.
set -uo pipefail
APP=$1; SHOTS=$2
ID=com.aadityashah.rustbooster
mkdir -p "$SHOTS"
DEV=$(xcrun simctl list devices available -j | python3 -c '
import json,sys
d=json.load(sys.stdin)["devices"]
c=[x for k,v in d.items() if "iOS" in k for x in v if x["name"].startswith("iPhone")]
pro=[x for x in c if "Pro" in x["name"] and "Max" not in x["name"]]
print((pro or c)[-1]["udid"])')
xcrun simctl boot "$DEV" || true
xcrun simctl bootstatus "$DEV" -b
xcrun simctl status_bar "$DEV" override --time 9:41 --batteryState charged --batteryLevel 100 --cellularBars 4 --wifiBars 3 || true
xcrun simctl install "$DEV" "$APP"
# First launch with the app's own output captured, to catch start-up errors.
export SIMCTL_CHILD_RUST_BACKTRACE=1 SIMCTL_CHILD_RUST_LOG=info
xcrun simctl launch --console-pty "$DEV" "$ID" --demo --page=home > "$SHOTS/ios-console.txt" 2>&1 &
CPID=$!
sleep 12
kill $CPID 2>/dev/null || true
echo "--- app output ---"; cat "$SHOTS/ios-console.txt"; echo "------------------"
for p in home games boost network more; do
  xcrun simctl terminate "$DEV" "$ID" 2>/dev/null || true
  xcrun simctl launch "$DEV" "$ID" --demo "--page=$p"
  sleep 8
  xcrun simctl io "$DEV" screenshot "$SHOTS/ios-$p.png"
done
# Real run (Simulator data only): must still be alive after 10 s.
xcrun simctl terminate "$DEV" "$ID" 2>/dev/null || true
xcrun simctl launch "$DEV" "$ID"
sleep 10
xcrun simctl io "$DEV" screenshot "$SHOTS/ios-real-run.png"
xcrun simctl spawn "$DEV" log show --last 3m --style compact --predicate 'process == "rust-booster-mobile"' > "$SHOTS/ios-log.txt" 2>&1 || true
cp ~/Library/Logs/DiagnosticReports/rust-booster-mobile* "$SHOTS/" 2>/dev/null || true
if xcrun simctl spawn "$DEV" launchctl list | grep -q "$ID"; then echo "App is running"; else echo "App is not running"; tail -50 "$SHOTS/ios-log.txt"; exit 1; fi
