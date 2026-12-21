# Weather

The inputs of the experiments of `docs/spec/command-weather.md`. The script of
`../translation-776` runs them.

## CMD-W-E1

    MINECRAFT_EULA=true BOT_PORT=25871 OBSERVER=72 BOT_SECONDS=58 \
        ../translation-776/run.sh 26.4 commands.txt OUT

The observer `Obs` waits in the Nether. The bot `Bot` joins in the Overworld. `commands.txt`
has five parts:

1. The rain starts with no thunder.
2. The thunder starts in full rain.
3. The weather clears.
4. The game is frozen, and the rain starts. Then a step of 30 ticks runs.
5. The thunder starts in rain that is not full, and the server stops one second later.

The packets of `Bot` are in `OUT/session.cap`, and those of `Obs` are in `OUT/observer.cap`. List
them with
`python3 -I ../translation-776/decode.py 778 ../../../../assets/mcrs/protocol_translation/778/packets.json <cap> list`
from this directory.

## CMD-W-E2

    MINECRAFT_EULA=true ./restart.sh OUT

Run it after CMD-W-E1, with the same `OUT`. The script starts the server again on the world
that part 5 of CMD-W-E1 saved. `Bot` joins, and its packets are in `OUT/restart.cap`.
