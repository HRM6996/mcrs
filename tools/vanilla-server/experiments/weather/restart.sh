#!/usr/bin/env bash
# Starts the vanilla server again on the world that commands.txt left in OUT/server, and joins
# the bot "Bot" for SECONDS_TO_STAY seconds. The packets are in OUT/restart.cap.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
out=$(cd "$1" && pwd)
seconds=${SECONDS_TO_STAY:-8}
[ "${MINECRAFT_EULA:-}" = true ] || { echo "set MINECRAFT_EULA=true" >&2; exit 3; }
port=$(sed -n 's/^server-port=//p' "$out/server/server.properties")
cd "$out/server"
java -Xmx2G -jar server.jar nogui </dev/null >restart.log 2>&1 & server=$!
trap 'kill $server 2>/dev/null || true' EXIT
until grep -q "Done (" restart.log; do sleep 1; done
python3 -I "$here/../translation-776/bot.py" "$port" 778 "$root/assets/mcrs/protocol_translation/778/packets.json" \
    "$out/restart.cap" Bot "$seconds" >"$out/restart.out" 2>&1
