#!/bin/bash
# Runs a job of mac.sh and shows the end of what it said on the page of the run, readable for everyone.
# "picture <name>" shows a small picture of the last "try", in pieces: GitHub cuts long notes.
set -uo pipefail
if [ "$1" = picture ]; then
    base64 < "target/mac/shots/$2.png" | tr -d '\n' | fold -w 3900 | awk -v name="$2" '{printf "::notice title=%s.png %d::%s\n", name, NR, $0}'
    exit
fi
log=$(mktemp)
./mac.sh "$1" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
text=$(grep -vE '^ *(Downloaded|Downloading|Compiling|Updating) |\.\.\. ok$|^running |^$' "$log" | tail -c 3500 | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')
echo "::notice title=$1 on $(sw_vers -productVersion) $(uname -m), code $code::$text"
exit "$code"
