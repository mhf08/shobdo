#!/bin/bash
# Runs a job of mac.sh, or "pictures light" or "pictures dark", and shows the end of what it said on the page of the run, readable for everyone.
set -uo pipefail
log=$(mktemp)
pictures() {
    python3 -m venv target/py && target/py/bin/pip -q install pillow==12.3.0 && target/py/bin/python crates/mac/package/sheet.py make "$1"
}
if [ "$1" = pictures ]; then pictures "$2"; else ./mac.sh "$1"; fi 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
text=$(grep -vE '^ *(Downloaded|Downloading|Compiling|Updating) |\.\.\. ok$|^running |^$' "$log" | tail -c 3500 | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')
echo "::notice title=$1 on $(sw_vers -productVersion) $(uname -m), code $code::$text"
exit "$code"
