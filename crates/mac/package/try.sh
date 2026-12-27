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

echo "== Type"
target/debug/examples/box "$shots/typing.png"
code=$?
pgrep -fl "Shobdo.app" || echo "macOS has not started Shobdo."
log show --last 2m --style compact --predicate 'process == "Shobdo" OR (eventMessage CONTAINS "Shobdo" AND (process == "syspolicyd" OR process == "amfid" OR process == "imklaunchagent" OR process == "box"))' 2>/dev/null | grep -v 'xpc:conn\|SkyLight\|CFPrefs' | cut -c1-240 | tail -12
exit $code
