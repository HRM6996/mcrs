# The `weather` command: behavioural specification

| Field | Value |
|-------|-------|
| Parser ids | `minecraft:time` 58 |

Version: see `assets/minecraft/version.json`. Source of the parser ids: `assets/mcrs/reports/registries.json`, registry
`minecraft:command_argument_type`.

This document states `weather clear`, the weather state that it writes, how the rain strength and
the thunder strength then change, and the `game_event` packets that tell the players of a
dimension about each change. The forms `rain` and `thunder` are out of scope, except in the tree
and in the experiments. It does not prescribe an architecture.

## 0. Conventions

- **Node**, **source**, **error**: as `command-parser.md` defines them.
- **Weather state**: five values of the world: the clear time, the rain time, the thunder time,
  the rain flag and the thunder flag. The server has one weather state for all dimensions.
- **Rain strength**, **thunder strength**: two binary32 values from 0 to 1. Each dimension has its
  own rain strength and its own thunder strength. The save file does not hold them (CMD-W-004).
  The sky darkness reads them (`environment-attributes.md`).
- **It rains** in a dimension when the dimension is a weather dimension and its rain strength is
  more than 0.2. The comparison uses the exact value of the binary32 strength. Thus the binary32
  value nearest to 0.2, which is 0.20000000298…, is more than 0.2.
- **It thunders** in a dimension when the dimension is a weather dimension and the product of its
  thunder strength and its rain strength is more than 0.9. The product is rounded to binary32, and
  the comparison uses the exact value of that product.
- **Runs normally**: as `command-tick.md`, section 0, defines it.
- **Weather dimension**: a dimension whose type has `has_skylight` true and `has_ceiling` false,
  and whose id is not `minecraft:the_end`, for example the overworld. Only a weather dimension
  has rain. The type of `minecraft:the_end` has sky light and no ceiling, so the id check is
  necessary. The client uses the same definition (`client-weather-time.md`, CWT-INT-003).
- Provenance labels: `registry.md`, section 0.3. ID prefix: `CMD-W`.

---

### CMD-W-001: Tree

```
weather                                        require command_level gamemasters
├── clear                                      executable
│   └── <duration: minecraft:time>             executable; min 1
├── rain                                       executable
│   └── <duration: minecraft:time>             executable; min 1
└── thunder                                    executable
    └── <duration: minecraft:time>             executable; min 1
```

The permission is PERM-LEVEL-001, level `gamemasters`. `command-time.md`, CMD-TIME-003, states
`minecraft:time`.

Provenance: `source_suggested`. Kind: wire. Confidence: high. Experiment: run `dumpReports`
(`tools/vanilla-oracle`), and compare the node `weather` in `commands.json` with the tree above.

### CMD-W-002: `weather clear`

- **Behavior:**
  1. Let `d` be the value of `<duration>`, in ticks. Without the argument, draw `d` uniform from
     12000 to 180000, both ends included (fidelity `distribution`).
  2. Set the clear time to `d`, the rain time to 0 and the thunder time to 0.
  3. Set the rain flag and the thunder flag to false.
  4. Send `commands.weather.set.clear`, with no argument, as a success message with the broadcast
     flag set.
- **Postconditions:** the result is the value of `<duration>`. Without the argument, the result is
  −1, not `d`.

Provenance: `source_suggested`. Kind: semantic. Confidence: high. Experiment: run
`execute store result score @s r run weather clear`. The score is −1. Run the same with
`weather clear 10s`. The score is 200.

### CMD-W-003: The weather in each tick

- **Behavior:** in each tick that runs normally, the server does these steps:
  1. If the game rule `advance_weather` is true and at least one weather dimension exists, advance
     the weather state one time. While the clear time is more than 0, decrease it by 1, and keep
     the rain flag and the thunder flag false. After it reaches 0, the cycle of rain and thunder
     runs again. That cycle is out of scope.
  2. If `advance_weather` is false, or no weather dimension exists, the weather state does not
     change.
  3. In each weather dimension, move the rain strength by one step toward 1 when the rain flag is
     true, and toward 0 when it is false. Do the same for the thunder strength with the thunder
     flag.
  4. Each weather dimension sends the weather packets of the tick (CMD-W-005).
- **Step:** the step adds or subtracts the binary32 value nearest to 0.01. The sum is rounded to
  binary32. Then the step clamps the result to the range from 0 to 1.
- **Postconditions:**
  - Step 3 runs also when `advance_weather` is false. Thus after `weather clear` in rain, the rain
    strength falls to 0 within 101 ticks.
  - A rise from 0 to 1 takes 101 ticks, and a fall from 1 to 0 takes 101 ticks. The value after
    100 steps from 0 is 0.9999993…, not 1.
  - In a tick that does not run normally, the dimension does none of these steps. The strengths
    keep their values, and the server sends no weather packet. Each tick of a step
    (`command-tick.md`, CMD-TICK-010) and of a sprint runs normally, so it does all steps.
  - A dimension that is not a weather dimension never does these steps. Its strengths stay 0
    (CMD-W-004).
  - Step 3 reads the flags that step 1 of the same tick wrote.
  - The weather state advances one time in a tick, also when two or more weather dimensions exist
    (CMD-W-DEV-002). Thus the clear time of `weather clear 600` reaches 0 after 600 ticks that run
    normally, for each count of weather dimensions.
  - A weather dimension does steps 3 and 4 also when it holds no player (CMD-W-006).
  - When no weather dimension exists, no step runs. The weather state keeps its values in each
    tick, and the save file holds these values. The `weather` command still writes the weather
    state. Each strength of each dimension stays 0, and the server sends no weather packet. A
    player that joins receives no event 1, 2, 7 or 8 in the level packets.

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic; wire for the values of the
step, because the packets of CMD-W-005 carry them; deviation for the count of advances in step 1
(CMD-W-DEV-002). Confidence: high. Experiment CMD-W-E1: the
rain strength in the events 7 of step 2 is 0.0099999998 after the first step and 1.0 after 101
steps. Step 5 gives no event 7 while the game is frozen. The step of 30 ticks gives 30 events 7,
from 0.0099999998 to 0.29999998. The next event 7 comes after `tick unfreeze`.
Experiment CMD-W-E3 shows the count of advances in the reference. Experiment CMD-W-E4 shows the
weather state and the packets with no weather dimension.

### CMD-W-004: The strengths of a new dimension

- **Inputs:** a dimension that the server creates or loads when it loads the world, and the
  weather state at that time. CMD-W-DEV-003 states a dimension that the server adds while it
  runs.
- **Behavior:**
  1. If the dimension is a weather dimension and the rain flag is true, set its rain strength to 1.
     Otherwise set it to 0.
  2. If the dimension is a weather dimension and the rain flag and the thunder flag are both true,
     set its thunder strength to 1. Otherwise set it to 0.
- **Postconditions:**
  - The save file does not hold the strengths. A server that stops while a strength moves starts
    again with each strength at 0 or 1.
  - The server sends no `game_event` packet for these values. The level packets of a join carry
    them (`dimension-change.md`, DIM-CHG-010).
  - With the thunder flag true and the rain flag false, the thunder strength starts at 0. Each
    tick that runs normally then moves it toward 1 while the thunder flag is true (CMD-W-003).

Provenance: `source_suggested_black_box_confirmed` for a load with the rain flag and the thunder
flag both true (CMD-W-E2); `source_suggested` for the other values of the flags. Kind: semantic.
Confidence: high.

### CMD-W-005: The weather packets of a tick

- **Inputs:** a weather dimension, and its strengths before and after step 3 of CMD-W-003 in
  the same tick.
- **Rain crossing:** a tick has a rain crossing when "it rains" before step 3 differs from "it
  rains" after step 3. The crossing is a **start** when it rains after step 3. Otherwise it is a
  **stop**.
- **Behavior:** the server sends these `game_event` packets to each player of the dimension, in
  this order, in the tick:

| Step | Packet | Condition |
|------|--------|-----------|
| 1 | event 7 (rain level change) with the rain strength | the rain strength changed |
| 2 | event 8 (thunder level change) with the thunder strength | the thunder strength changed |
| 3 | event 1 (start rain) with 0 for a start; event 2 (stop rain) with 0 for a stop | a rain crossing |
| 4 | event 7 (rain level change) with the rain strength | a rain crossing |
| 5 | event 8 (thunder level change) with the thunder strength | a rain crossing |

- **Values:** each value is the binary32 strength after step 3. A strength changed when its value
  after step 3 differs from its value before step 3.
- **Postconditions:**
  - A rain crossing always changes the rain strength. Thus a player of the dimension receives
    event 7 two times in that tick, with the same value.
  - Step 5 is sent also when the thunder strength did not change. In a rain crossing with the
    thunder strength 0, it carries 0.
  - Step 4 must come after step 3. The vanilla client sets a wrong rain strength for event 1 and
    event 2, and step 4 corrects it (`client-weather-time.md`, CWT-DEV-001).
  - A strength at 0 with its flag false, or at 1 with its flag true, does not change. Thus a
    dimension in steady weather sends no weather packet.
  - In a rise from 0, the start occurs at the 20th step, with the rain strength 0.20000002. In a
    fall from 1, the stop occurs at the 81st step, with the rain strength 0.19000068.
  - A player in another dimension receives none of these packets (CMD-W-DEV-001).

Provenance: `source_suggested_black_box_confirmed`. Kind: wire for the order, the conditions and
the values; deviation for the players in other dimensions (CMD-W-DEV-001). Confidence: high.
Experiment CMD-W-E1: in step 2, the bot in the Overworld receives event 7 with 0.20000002, then
event 1, event 7 with 0.20000002 and event 8 with 0, in one tick. Each other tick of the rise
gives only event 7. In step 3, each tick gives only event 8. In step 4, each tick gives event 7,
then event 8. The tick with 0.19000068 adds event 2, event 7 and event 8 with that value. Step 5
repeats step 2 inside the step of 30 ticks.

### CMD-W-006: A weather dimension with no player

- **Inputs:** a weather dimension that holds no player.
- **Behavior:** the dimension does steps 3 and 4 of CMD-W-003 in each tick that runs normally, as
  a dimension with players does. No count of ticks without a player, no game rule and no ticket
  stops these steps.
- **Postconditions:**
  - The empty-dimension counter (`block-simulation.md`, SIM-TICK-002) stops only the entities and
    the block entities of the dimension. It does not stop the steps of CMD-W-003.
  - A player that arrives in the dimension receives the current strengths of the dimension in
    the level packets (`dimension-change.md`, DIM-CHG-010). Then it receives the packets of
    CMD-W-005 from the next tick.
  - In a tick with no player in the dimension, step 4 sends no packet.
  - While the server pauses because it has no player (`block-simulation.md`, SIM-TICK-001), no
    dimension does a dimension tick. The weather state and the strengths of each dimension keep
    their values. The first tick after the pause continues from these values.

Provenance: `source_suggested_black_box_confirmed` for the steps in a dimension with no player
(CMD-W-E3); `source_suggested` for the pause, as SIM-TICK-001 states it. Kind: semantic.
Confidence: high for the steps; medium for the pause.

### CMD-W-007: The dimensions that hold strengths

- **Behavior:**
  1. When the server loads the world, it creates one dimension for each entry of the registry
     `minecraft:dimension`. It creates them before its first tick.
  2. A reload of the data packs does not add or remove a dimension, because the registry
     `minecraft:dimension` is not reloadable (`registry.md`, REG-SET-002). The vanilla server
     adds no dimension and removes no dimension while it runs. A server that adds a dimension
     while it runs follows CMD-W-DEV-003.
- **Postconditions:**
  - CMD-W-004 sets the strengths of each dimension at the load of the world. Thus all weather
    dimensions start with the same strengths.
  - Each weather dimension then does the same steps from the same flags in each tick (CMD-W-003,
    CMD-W-006). Thus between two ticks, all weather dimensions have the same strengths.
  - The Nether and the End of the vanilla data pack are not weather dimensions. Their strengths
    stay 0 also while they exist with no player.
  - A server that adds a weather dimension while it runs gives it the strengths of the other
    weather dimensions (CMD-W-DEV-003). Thus all weather dimensions keep the same strengths.

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic. Confidence: high. CMD-W-E3
shows the equal strengths of a dimension of a data pack. `assets/mcrs/reports/datapack.json`
gives `stable` false for the registry `minecraft:dimension`.

---

## 1. Intentional deviations

### CMD-W-DEV-001: The players that receive a rain crossing

- **Rule:** CMD-W-005, the last postcondition.
- **Reference:** steps 3 to 5 of a rain crossing go to each player of the server, in each
  dimension. Steps 1 and 2 go only to the players of the dimension.
- **Reason:** a player in another dimension must not receive the strengths of a dimension where it
  is not. That player stores them, and they stay until its next dimension change
  (`client-weather-time.md`, CWT-INT-003 and CWT-RST-002).
- **Visible to the client:** yes. With the reference, a player in `minecraft:the_end` stores a rain
  strength near 0.2 after a rain crossing in the overworld. Its terrain is then a little darker
  (CWT-INT-003). A player in the Nether stores the same values with no visible result.
- **Bug reference:** `none`.
- **Test:** a differential test with a player in another dimension does not compare the events 1,
  2, 7 and 8 that a rain crossing in a different dimension sends.

### CMD-W-DEV-002: One advance of the weather state in each tick

- **Rule:** CMD-W-003, step 1.
- **Reference:** each weather dimension advances the weather state in its own dimension tick. With
  `n` weather dimensions, the clear time, the rain time and the thunder time decrease by `n` in
  each tick. The cycle of rain and thunder also draws its random durations up to `n` times. The
  vanilla data pack has one weather dimension, so the difference occurs only with a data pack
  that adds a weather dimension.
- **Reason:** the server has one weather state. A data pack that adds a dimension must not change
  the durations of `weather clear`, `weather rain` and `weather thunder`, or the length of the
  natural weather.
- **Visible to the client:** yes. With the reference and one added weather dimension, the rain
  starts about 300 ticks after `weather clear 600` (CMD-W-E3).
- **Bug reference:** `none`.
- **Test:** a differential test with two or more weather dimensions does not compare the ticks at
  which the weather state changes.

### CMD-W-DEV-003: The strengths of a dimension that the server adds while it runs

- **Rule:** a weather dimension that the server adds while it runs gets, before its first tick,
  the rain strength and the thunder strength that the weather dimensions have at that time. When
  no other weather dimension exists, CMD-W-004 sets its strengths from the flags. A dimension
  that is not a weather dimension gets the strengths 0. The steps of CMD-W-003 then continue
  from these values, and the level packets of a join carry them (`dimension-change.md`,
  DIM-CHG-010).
- **Reference:** the vanilla server never adds a dimension while it runs (CMD-W-007). When it
  creates a dimension, it applies CMD-W-004, so a dimension added in rain at half strength
  starts at the rain strength 1.
- **Reason:** the server has one weather state, and all weather dimensions step the same
  strengths from the same flags. A new dimension with other strengths shows a sky that jumps
  and then differs from the other weather dimensions for up to 101 ticks.
- **Visible to the client:** no with the vanilla data pack, because the reference adds no
  dimension while it runs. A player in an added weather dimension receives the strengths of the
  other weather dimensions.
- **Bug reference:** `none`.
- **Test:** none. No differential test can add a dimension to the reference while it runs.

---

## 2. Experiments

The inputs are in `tools/vanilla-server/experiments/weather`.

### CMD-W-E1: Strengths and packets of the weather

1. Run `commands.txt` with the script of `tools/vanilla-server/experiments/translation-776`.
   The observer `Obs` waits in the Nether, and the bot `Bot` stays in the Overworld.
2. Run `weather rain` in clear weather, and wait 7 seconds.
3. Run `weather thunder`, and wait 7 seconds.
4. Run `weather clear`, and wait 7 seconds.
5. Run `tick freeze` and `weather rain`. Wait 4 seconds. Run `tick step 30`, wait 4 seconds,
   and run `tick unfreeze`.
6. Wait 2 seconds. Do the steps 1 and 2 of CMD-W-E2.
7. List the `game_event` packets of both players.

Result: the bot receives the packets that CMD-W-003 and CMD-W-005 state. The observer in the
Nether receives only steps 3 to 5 of each rain crossing: event 1, event 7 with 0.20000002 and
event 8 with 0 in steps 2 and 5, and event 2, event 7 with 0.19000068 and event 8 with 0.19000068
in step 4.

### CMD-W-E2: Strengths after a restart

1. At the end of `commands.txt` of CMD-W-E1, run `weather thunder` in rain that is not full.
2. Wait 1 second, and run `stop`. The last events before the stop carry the rain strength
   0.93999940 and the thunder strength 0.22000003.
3. Start the server again on the same world with `restart.sh`. The bot `Bot` joins.
4. List the `game_event` packets of the bot.

Result: the level packets of the join carry event 1, event 7 with 1.0 and event 8 with 1.0. No
event 7 or event 8 follows in the next 8 seconds. Thus both strengths are 1 after the load, and
the strengths before the stop do not come back.

### CMD-W-E3: A weather dimension with no player

1. Run `commands-sky.txt` with the script of `tools/vanilla-server/experiments/translation-776`,
   and with the data pack `pack-sky`. The data pack adds the dimension `test:sky` of the type
   `minecraft:overworld`. The bot `Bot` joins in the Overworld and stays there for 20 seconds.
2. Run `weather rain`. Wait 2 seconds. Move `Bot` to `test:sky`, and wait 3 seconds.
3. Move `Bot` back to the Overworld. Run `weather clear 600`, and wait 40 seconds.
4. Do the steps 1 to 3 again without the data pack.
5. List the `game_event` packets of the bot in each run.

Result with the data pack:

- Before step 2, `test:sky` has no player for more than 400 ticks after the start of the server.
- In step 2, the bot receives event 1, event 7 with 0.20000002 and event 8 with 0 two times in
  one tick. One group comes from each weather dimension, because the reference sends them to each
  player (CMD-W-DEV-001). Thus `test:sky` moves its strength with no player in it.
- The level packets of `test:sky` carry event 1 and event 7 with 0.42999986. This value is the
  value of the last event 7 of the Overworld before the move. Then the rise continues from it.
- In step 3, the rain starts again about 15 seconds after `weather clear 600`: event 1 comes with
  the rain strength 0.20000002, and the thunder strength rises with the rain strength.

Result without the data pack: in step 3, the rain starts again about 30 seconds after
`weather clear 600`. Thus the added weather dimension halves the clear time (CMD-W-DEV-002).

### CMD-W-E4: No weather dimension

1. Run `commands-none.txt` with the script of `tools/vanilla-server/experiments/translation-776`,
   and with the data pack `pack-no-weather`. The data pack gives the dimension
   `minecraft:overworld` the type `minecraft:overworld_caves`, which has a ceiling. Thus the
   world has no weather dimension.
2. Run `weather rain 600` before the bot `Bot` joins. Wait 15 seconds after the join, and stop
   the server.
3. Read `world/data/minecraft/weather.dat` with `read_weather.py`.
4. Do the steps 1 to 3 again without the data pack.
5. List the `game_event` packets of the bot in each run.

Result with the data pack: the save holds the rain time 600, the thunder time 600, the clear time
0, the rain flag true and the thunder flag false. Thus the command wrote the weather state, and
the state did not advance. The bot receives no event 1, 2, 7 or 8.

Result without the data pack: the rain time in the save is less than 600. The bot receives event
1 and events 7 with a rain strength that rises.

---

## 3. Unresolved

None.
