# `coli blocks` on a Linux with several users: the address of its page is secret, but the others can see it in
# the list of programs. So the same address must answer to who started it, and to nobody else.
#   bash .github/other-user.sh target/release/coli      (it needs sudo)
set -e
folder=$(mktemp -d)
"$1" blocks --no-browser > "$folder/said.txt" &
server=$!
trap 'kill $server 2> /dev/null || true' EXIT
for _ in $(seq 100); do
    address=$(sed -n 's/^Blockibri: //p' "$folder/said.txt")
    [ -n "$address" ] && break
    sleep 0.1
done
[ -n "$address" ] || { echo "coli blocks gave no address"; exit 1; }

ask() { "$@" curl -s -o /dev/null --max-time 10 -w '%{http_code}' "$address" || true; }
me=$(ask env)
other=$(ask sudo -u nobody)
again=$(ask env) # the other one changed nothing for us
echo "the one who started it: $me, somebody else: $other, the first one again: $again"
[ "$me $other $again" = "200 403 200" ] || { echo "it must be 200, 403, 200"; exit 1; }
