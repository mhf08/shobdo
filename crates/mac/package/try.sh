#!/bin/bash
# Installs Shobdo on this Mac, types with it in TextEdit, and shows what came out.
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
sudo installer -verbose -pkg "$TMPDIR/Shobdo.pkg" -target / || exit 1
grep -a postinstall /var/log/install.log | tail -5
ls -l@ "/Library/Input Methods"
spctl --assess --verbose=4 "$app" 2>&1

echo "== Is it a keyboard now?"
"$shobdo" --status || "$shobdo" --register || exit 1
"$shobdo" --status

echo "== Type"
osascript -e 'tell application "TextEdit" to activate' -e 'tell application "TextEdit" to make new document' || exit 1
sleep 4
"$shobdo" --select
sleep 2
"$shobdo" --status
osascript -e 'tell application "System Events" to keystroke "ami"' ; sleep 2
screencapture -x "$shots/typing.png"
pgrep -fl "Shobdo.app" || echo "macOS has not started Shobdo."
osascript -e 'tell application "System Events" to keystroke " banglay likhi "'; sleep 2
screencapture -x "$shots/done.png"
text=$(osascript -e 'tell application "TextEdit" to get text of document 1')
echo "TextEdit has: [$text]"
log show --last 3m --style compact --predicate 'process == "Shobdo" OR (eventMessage CONTAINS "Shobdo" AND (process == "syspolicyd" OR process == "amfid" OR process == "launchd" OR process == "tccd"))' 2>/dev/null | tail -40
[ "$text" = "আমি বাংলায় লিখি " ] || { echo "Expected: [আমি বাংলায় লিখি ]"; exit 1; }
