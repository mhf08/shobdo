#!/bin/bash
# Installs Shobdo on this Mac, types with it in a small window, and shows what came out.
# It changes the Mac's keyboards, so it runs only on GitHub's Macs, which are thrown away afterwards.
set -uo pipefail
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "Only for GitHub's Macs." >&2; exit 2; }
pkg=$1 app=$2 shobdo="$2/Contents/MacOS/Shobdo" shots=target/mac/shots
mkdir -p "$shots"
sw_vers

echo "== As a download: what does macOS say about it?"
cp "$pkg" "$TMPDIR/Shobdo.pkg"
xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" "$TMPDIR/Shobdo.pkg"
spctl --assess --verbose=4 --type install "$TMPDIR/Shobdo.pkg" 2>&1

echo "== Install"
sudo installer -pkg "$TMPDIR/Shobdo.pkg" -target / || exit 1
grep -a postinstall /var/log/install.log | grep -v Layouts | cut -d: -f5- | tail -3
ls -l@ "/Library/Input Methods"
spctl --assess --verbose=4 "$app" 2>&1

echo "== What a person sees after installing"
sleep 5
pgrep -fl ShobdoWindow || { echo "The Shobdo window did not open."; exit 1; }
screencapture -x "$shots/installed.png"
"$shobdo" --enable # the same as "Add it" in the window
sleep 25 # System Settings is slow on these Macs
screencapture -x "$shots/asked.png"
perl -e 'alarm 45; exec @ARGV' osascript -l JavaScript -e 'Application("System Events").processes.byName("System Settings").windows().map(w => `${w.name()}: ` + w.entireContents().map(e => { try { return e.role() + " " + (e.name() || e.value() || e.description() || ""); } catch (_) { return ""; } }).filter(t => /Button|StaticText|Sheet/.test(t)).join(" | ")).join("\n")' 2>&1 | cut -c1-900
echo "== Is it a keyboard now?"
"$shobdo" --register
if ! "$shobdo" --status; then
    # What System Settings writes when a person adds a keyboard. Newer versions of macOS keep the
    # ones that are not Apple's in a place of their own.
    entry="<dict><key>Bundle ID</key><string>$(defaults read "$app/Contents/Info" CFBundleIdentifier)</string><key>InputSourceKind</key><string>Keyboard Input Method</string></dict>"
    defaults write com.apple.HIToolbox AppleEnabledInputSources -array-add "$entry"
    defaults write com.apple.inputsources AppleEnabledThirdPartyInputSources -array-add "$entry"
    defaults read com.apple.inputsources
    killall cfprefsd TextInputMenuAgent TextInputSwitcher imklaunchagent 2>/dev/null
    sleep 3
    "$shobdo" --status
fi

echo "== Pictures of the list"
target/debug/examples/look "$shots" || exit 1

killall "System Settings" ShobdoWindow 2>/dev/null # they would cover the window of the test

echo "== Type"
# A proper app, because macOS treats a bare program differently.
box=target/mac/Box.app said="$PWD/target/mac/box.txt"
mkdir -p "$box/Contents/MacOS"
cp target/debug/examples/box "$box/Contents/MacOS/"
printf '%s' '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>box</string><key>CFBundleIdentifier</key><string>io.github.mhf08.shobdo-box</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>' > "$box/Contents/Info.plist"
codesign --force --sign - "$box"
rm -f /tmp/shobdo-box-keys
target/debug/examples/box --press &
helper=$!
echo "in front before: $(lsappinfo info -only name "$(lsappinfo front)")"
open -W -n --stdout "$said" --stderr "$said" "$box" --args "$PWD/$shots" &
window=$!
sleep 3
open "$box" # it runs already, so this only brings it to the front
sleep 1
echo "in front now: $(lsappinfo info -only name "$(lsappinfo front)"), visible: $(lsappinfo visibleProcessList)"
echo "windows, the front one first:"
osascript -l JavaScript -e 'ObjC.import("CoreGraphics"); ObjC.bindFunction("CFMakeCollectable", ["id", ["void *"]]);
ObjC.deepUnwrap($.CFMakeCollectable($.CGWindowListCopyWindowInfo(1, 0))).slice(0, 12).map(w => { const b = w.kCGWindowBounds; return `  ${w.kCGWindowOwnerName}, layer ${w.kCGWindowLayer}, ${b.X} ${b.Y} ${b.Width}x${b.Height}`; }).join("\n")' 2>&1
screencapture -x "$shots/start.png"
wait $window
kill $helper
cat "$said"
grep -q ^GOOD "$said"; code=$?
[ -f /tmp/shobdo-tell.txt ] && { wc -l /tmp/shobdo-tell.txt; grep "mouse\|picked" /tmp/shobdo-tell.txt || echo "no click came to the list"; tail -2 /tmp/shobdo-tell.txt; }
pgrep -fl "Shobdo.app" || echo "macOS has not started Shobdo."
log show --last 2m --style compact --predicate 'process == "Shobdo" OR (eventMessage CONTAINS "Shobdo" AND (process == "syspolicyd" OR process == "amfid" OR process == "imklaunchagent" OR process == "box"))' 2>/dev/null | grep -v 'Get bundle\|xpc:conn\|SkyLight\|CFPrefs' | cut -c1-240 | tail -2
exit $code
