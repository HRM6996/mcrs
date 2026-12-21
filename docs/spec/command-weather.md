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

- **Behavior:** in each tick that runs normally, each weather dimension does these steps:
  1. If the game rule `advance_weather` is true, advance the weather state. While the clear time is
     more than 0, decrease it by 1, and keep the rain flag and the thunder flag false. After it
     reaches 0, the cycle of rain and thunder runs again. That cycle is out of scope.
  2. If `advance_weather` is false, the weather state does not change.
  3. Move the rain strength by one step toward 1 when the rain flag is true, and toward 0 when it is
     false. Do the same for the thunder strength with the thunder flag.
  4. Send the weather packets of the tick (CMD-W-005).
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

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic; wire for the values of the
step, because the packets of CMD-W-005 carry them. Confidence: high. Experiment CMD-W-E1: the
rain strength in the events 7 of step 2 is 0.0099999998 after the first step and 1.0 after 101
steps. Step 5 gives no event 7 while the game is frozen. The step of 30 ticks gives 30 events 7,
from 0.0099999998 to 0.29999998. The next event 7 comes after `tick unfreeze`.

### CMD-W-004: The strengths of a new dimension

- **Inputs:** a dimension that the server creates or loads, and the weather state at that time.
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
  - A dimension that the server creates while other dimensions exist can have strengths that
    differ from the strengths of those dimensions. They are equal again after at most 101 ticks
    with no change of the flags.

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

---

## 3. Unresolved

None.
