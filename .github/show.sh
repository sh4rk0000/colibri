# Runs a command, for 20 minutes at most (LIMIT: another number of seconds). What goes wrong is also shown
# on the page of the run:
#   bash .github/show.sh python3 tests/cross.py run
# What it says goes in a file and not in a pipe: on Windows, a program that somebody forgot has the same pipe,
# even when its own output goes elsewhere, and we would wait for it for ever.
log=${RUNNER_TEMP:-/tmp}/log-$$.txt
limit=${LIMIT:-1200}
set -m # a group of its own, that can be stopped as a whole
"$@" > "$log" 2>&1 < /dev/null &
command=$!
tail -n +1 -f "$log" &
shown=$!
disown $shown # nobody has to hear about its end
set +m
while kill -0 $command 2> /dev/null && [ $SECONDS -lt "$limit" ]; do sleep 1; done
late=
if kill -0 $command 2> /dev/null; then
    # cargo says which tests run for more than a minute, and then how they ended
    names=$(tr -d '\r' < "$log" | sed -n 's/^.*test \([^ ]*\) has been running for over.*/\1/p' | sort -u)
    for n in $names; do grep -q "^test $n .*\(ok\|FAILED\)" "$log" || late="$late $n"; done
    late="Stopped after $limit seconds. Tests that never ended:${late:- none, so look at the last lines}"
    ps -W 2> /dev/null | grep -i 'coli' || ps -Ao pid,ppid,etime,args | grep -i '[c]oli' | cut -c1-200
    [ -r /proc/$command/winpid ] && taskkill //F //T //PID "$(cat /proc/$command/winpid)"
    kill -9 -- -$command
fi 2>&1
wait $command 2> /dev/null
code=$?
[ -n "$late" ] && code=124
sleep 1 # for the last lines
kill $shown 2> /dev/null
left=$(ps -W 2> /dev/null | grep -i 'coli') # only Windows knows -W
[ -n "$left" ] && echo "::warning::still running after the end: $(echo "$left" | tr '\n' ' ')"
if [ "$code" != 0 ]; then
    [ -n "$late" ] && echo "$late"
    lines=$(tr -d '\r' < "$log" | grep -v '^test .*ok$\|^$\|Compiling\|Running' | tail -60 | cut -c1-300 | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')
    echo "::error::code $code $late%0A$lines"
fi
exit "$code"
