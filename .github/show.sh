# Runs a command. What goes wrong is also shown on the page of the run:
#   bash .github/show.sh python3 tests/cross.py run
log=${RUNNER_TEMP:-/tmp}/log.txt
"$@" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
if [ "$code" != 0 ]; then
    lines=$(tr -d '\r' < "$log" | grep -v '^test .*ok$\|^$\|Compiling\|Running' | tail -60 | cut -c1-300 | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')
    echo "::error::code $code%0A$lines"
fi
exit "$code"
