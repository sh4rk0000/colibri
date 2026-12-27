# The server of the README on a real Linux: examples/api.coli, built, copied and started by systemd with the
# very lines of the README. It must answer, not be root, and still know its notes after a restart.
#   bash .github/service.sh target/release/coli      (it needs sudo and systemd)
set -e
folder=$(mktemp -d)
"$1" build --linux examples/api.coli -o "$folder/app"
file=$folder/app-linux; [ "$(uname -m)" = aarch64 ] && file=$folder/app-linux-arm
sudo install "$file" /usr/local/bin/app
sed -n '/^```ini$/,/^```$/p' README.md | sed '1d;$d' | sudo tee /etc/systemd/system/app.service
sudo systemd-analyze verify /etc/systemd/system/app.service
trap 'sudo systemctl disable --now app; sudo journalctl -u app --no-pager | tail -20' EXIT
sudo systemctl enable --now app
ask() { curl -sS --retry 20 --retry-connrefused --retry-delay 1 "$@"; }
[ "$(ask localhost:8000/notes -d '{"text": "Buy milk"}')" = '{"id": 1, "text": "Buy milk"}' ]
sudo systemctl restart app
said=$(ask localhost:8000/notes/1)
user=$(ps -o user= -p "$(systemctl show -p MainPID --value app)")
echo "after a restart: $said, and its user is $user"
[ "$said" = '{"id": 1, "text": "Buy milk"}' ] && [ "$user" != root ] && [ -n "$user" ]
