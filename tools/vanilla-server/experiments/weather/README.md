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

## CMD-W-E3

    MINECRAFT_EULA=true BOT_PORT=25877 BOT_SECONDS=80 DATAPACK=$PWD/pack-sky \
        ../translation-776/run.sh 26.4 commands-sky.txt OUT
    MINECRAFT_EULA=true BOT_PORT=25878 BOT_SECONDS=80 \
        ../translation-776/run.sh 26.4 commands-sky.txt OUT2

The data pack `pack-sky` adds the dimension `test:sky` of the type `minecraft:overworld`. The
second run has no data pack, so its move to `test:sky` fails. `commands-sky.txt` has two parts:

1. The rain starts while `test:sky` has no player. Two seconds later, the bot `Bot` moves to
   `test:sky`.
2. `Bot` moves back to the Overworld, and `weather clear 600` runs.

The packets of `Bot` are in `OUT/session.cap` and `OUT2/session.cap`. List them as for CMD-W-E1.

## CMD-W-E4

    MINECRAFT_EULA=true BOT_PORT=25881 BOT_SECONDS=20 DATAPACK=$PWD/pack-no-weather \
        ../translation-776/run.sh 26.4 commands-none.txt OUT
    MINECRAFT_EULA=true BOT_PORT=25882 BOT_SECONDS=20 \
        ../translation-776/run.sh 26.4 commands-none.txt OUT2

The data pack `pack-no-weather` gives the Overworld the type `minecraft:overworld_caves`, so the
world has no weather dimension. The second run has no data pack. Read the weather state of each
run with `python3 -I read_weather.py OUT/server/world/data/minecraft/weather.dat`, and list the
packets of `Bot` as for CMD-W-E1.
