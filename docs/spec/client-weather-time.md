# Client weather and time: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how the client stores, updates, interpolates, and resets weather levels and world clocks from network packets. It does not prescribe an architecture.

## 0. Conventions

### 0.1 Terms

- **Tick**, **frame**, and **partial tick** (`pt`): as `client-camera.md`, section 0.1, defines them.
- **Game time**: the signed 64-bit world tick counter that the client receives from the server and increments on each normal tick.
- **Clock**, **clock state**, **total ticks**, **clock partial tick**, and **rate**: as `command-time.md`, section 0.1, defines them. On the client, a clock state has no paused flag (`environment-attributes.md`, ENVA-CLK-001).
- **Clock table**: the map from synchronized `minecraft:world_clock` entries to their client clock states for one play session.
- **Last tick game time**: the game time value used in the most recent clock advance step of the play session.
- **Weather dimension**: a dimension whose dimension type has `has_skylight` set to `true` and `has_ceiling` set to `false`, and whose dimension id is not `minecraft:the_end`.
- **Previous rain level** (`prev_rain`) and **rain level** (`curr_rain`): two binary32 values in `[0, 1]` stored on the client level.
- **Previous thunder level** (`prev_thunder`) and **thunder level** (`curr_thunder`): two binary32 values in `[0, 1]` stored on the client level.
- **Rain strength** (`R`): the interpolated rain value for a partial tick `pt` (CWT-INT-001).
- **Thunder strength** (`T`): the interpolated effective thunder value for a partial tick `pt`, multiplied by `R` (CWT-INT-001).
- **Tick rate state**: the tick rate, the frozen flag, and the steps that remain, which the client receives in `ticking_state` and `ticking_step` (`client-entities.md`, CENTS-TIME-003).
- **Runs normally**: the decision of one client tick that the world runs. The world runs normally when the frozen flag is false, or when a step remains (CWT-TIM-004).
- **Normal tick**: a client tick without singleplayer pause in which the world runs normally.
- **Singleplayer pause**: the pause state active when the client hosts an unpublished integrated server and a pausing GUI screen is open.
- **Play session**: the lifetime of a client connection in the play phase, from `finish_configuration` until `start_configuration` or disconnect.
- `lerp(t, a, b)`: `a + t · (b − a)` in IEEE 754 binary32 arithmetic.
- `floor(x)`: the largest integer that is not greater than `x`.

### 0.2 Provenance, confidence and observer

The provenance labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`, section "Semantics, not accidents".

The observer of each rule is a player who sees the sky, fog, lightning flash, or weather effects in the world, or a test harness that inspects the client state after packets and ticks.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CWT-WTH` | weather packets, level updates, clamping, and tick behavior |
| `CWT-TIM` | `set_time`, client clock advance, rate rules, and pause |
| `CWT-INT` | partial-tick interpolation and dimension gating |
| `CWT-RST` | initial values, dimension change, and session boundaries |
| `CWT-EXP` | experiments |
| `CWT-DEV` | intentional deviations |

### 0.4 Scope

In scope: client handling of weather `game_event` packets, client handling of `set_time`, client clock advance and pause rules, partial-tick interpolation, dimension gating, and reset rules across join, respawn, and configuration boundaries.

Out of scope, one line for each:

- Rain and snow particle rendering and weather column rendering.
- The rain fog formula (`docs/spec/client-fog.md`).
- Server-side weather and time cycles (`docs/spec/command-weather.md`, `docs/spec/command-time.md`).

### 0.5 Artefacts cited

- `assets/mcrs/reports/packets.json` (protocol packet ids for `game_event`, `set_time`, `respawn`, `login`, `start_configuration`, and `finish_configuration`).
- `docs/spec/command-time.md` (CMD-TIME-009 for the `set_time` packet layout).
- `docs/spec/command-weather.md` (CMD-W-003 for server-side weather stepping).
- `docs/spec/environment-attributes.md` (ENVA-CLK-001 to ENVA-CLK-003, ENVA-LAYER-005, ENVA-LAYER-007, ENVA-TL-005).
- `docs/spec/dimension-change.md` (DIM-CHG-003 for the order of packets on dimension change; DIM-CHG-010 for the level packets on join, dimension change, and respawn).
- `docs/spec/client-entities.md` (CENTS-TIME-003 for the tick rate packets and the entity ticks).

---

## 1. Weather state and `game_event`

### CWT-WTH-001: Wire layout of weather `game_event` packets

- **Observer:** the vanilla client and a packet recorder.
- **Layout:** packet `game_event` (play, clientbound, id `40`):

| Field | Type | Notes |
|-------|------|-------|
| `event` | unsigned byte | event id (`1`, `2`, `7`, or `8` for weather) |
| `param` | binary32 float | event parameter |

- **Weather event ids:**
  - `1`: start rain.
  - `2`: stop rain.
  - `7`: rain level change.
  - `8`: thunder level change.
- **Postconditions:** non-weather `game_event` ids are outside this document.

Provenance: `black_box_confirmed` (`assets/mcrs/reports/packets.json` for packet id `40`; `dimension-change.md` and live 26.4 wire capture for event ids `1`, `2`, `7`, and `8` and field layout, 2026-12-20). Kind: wire. Confidence: high. Experiment: CWT-EXP-01.

### CWT-WTH-002: Handling of weather `game_event` types 1, 2, 7 and 8

- **Observer:** a player: immediate changes in sky darkness, rain fog target, and weather effects.
- **Inputs:** a weather `game_event` packet with `event` and `param`.
- **Behavior:**
  1. The client keeps no separate boolean rain flag or thunder flag. It keeps only `prev_rain`, `curr_rain`, `prev_thunder`, and `curr_thunder`.
  2. For `event = 1` (start rain): set both `prev_rain` and `curr_rain` to `1.0` at once (CWT-DEV-001).
  3. For `event = 2` (stop rain): set both `prev_rain` and `curr_rain` to `0.0` at once (CWT-DEV-001).
  4. For `event = 7` (rain level change): let `v` be the sanitized value of `param` (CWT-WTH-003). If valid, set both `prev_rain` and `curr_rain` to `v` at once.
  5. For `event = 8` (thunder level change): let `v` be the sanitized value of `param` (CWT-WTH-003). If valid, set both `prev_thunder` and `curr_thunder` to `v` at once.
- **Postconditions:**
  - Events `7` and `8` do not ramp over ticks. Both previous and current values change in the same step.
  - Event `1` and event `2` do not change `prev_thunder` or `curr_thunder`.
  - Event `7` and event `8` apply in every dimension. The client does not clear or ignore the value (CWT-INT-003).

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run, 2026-12-20: server sends `event=1` at upward crossing `0.20` and on respawn into rain, `event=2` at downward crossing `0.19`, each followed by `event=7` and `event=8`; client given `event=1` alone shows clear sky `(136.4, 178.1, 255.0)` and given `event=2` alone shows full rain `(96.0, 108.1, 138.8)`, confirming CWT-DEV-001; `event=7`/`8` apply immediately). Kind: deviation for steps 2 and 3 (CWT-DEV-001); semantic for steps 1, 4, and 5. Confidence: high. Experiment: CWT-EXP-01.

### CWT-WTH-003: Range sanitization of weather levels

- **Observer:** a player or a state-inspection test.
- **Inputs:** a binary32 float `param` from `game_event` type `7` or `8`.
- **Behavior:**
  1. If `param` is `NaN`, reject the update and keep the stored previous and current levels unchanged (CWT-DEV-002).
  2. If `param` is `−∞` or less than `0.0`, return `0.0`.
  3. If `param` is `+∞` or greater than `1.0`, return `1.0`.
  4. Otherwise, return `param`.
- **Postconditions:** every stored rain level and thunder level is a finite binary32 value in `[0.0, 1.0]`.

Provenance: `source_suggested_black_box_confirmed` for clamping (`7=1.8` matches full rain, `7=-0.5` matches clear in live 26.4 proxy run, 2026-12-20); `design` for step 1 `NaN` rejection (CWT-DEV-002). Kind: deviation for step 1 (CWT-DEV-002); semantic for steps 2 to 4. Confidence: high. Experiment: CWT-EXP-01.

### CWT-WTH-004: Weather state during a client tick

- **Observer:** a player: rain strength and thunder strength between server packets.
- **Behavior:**
  1. The client must not step `curr_rain` or `curr_thunder` by `±0.01` during a client tick.
  2. The client must not overwrite `prev_rain` with `curr_rain` or `prev_thunder` with `curr_thunder` during a client tick.
  3. Stored weather levels change only when the client receives a weather `game_event` packet or resets the level (CWT-RST-002, CWT-RST-003).
- **Postconditions:**
  - Gradual `±0.01` transitions come solely from the server (`command-weather.md`, CMD-W-003), which sends `game_event` types `7` and `8` when levels change.
  - If the server sends no weather `game_event` for many client ticks, the client weather levels stay constant.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run, 2026-12-20: after `event=7 0.5` and `event=8 0.5`, sky stayed steady across 50 ticks: `sky_top (102.8, 128.7, 179.7) -> (102.9, 128.7, 179.7)`). Kind: semantic. Confidence: high. Experiment: CWT-EXP-02.

---

## 2. Client time and `set_time`

### CWT-TIM-001: Wire layout of `set_time`

- **Observer:** the vanilla client and a packet recorder.
- **Layout:** packet `set_time` (play, clientbound, id `116`), with the layout of `command-time.md`, CMD-TIME-009:

| Field | Type | Notes |
|-------|------|-------|
| `game time` | signed 64-bit integer | server game time |
| `clock count` | `VarInt` | number of clock entries that follow |
| `clock` (per entry) | `VarInt` | index in synchronized `minecraft:world_clock` |
| `total_ticks` (per entry) | `VarLong` | whole ticks of the clock |
| `partial_tick` (per entry) | binary32 float | fractional tick of the clock |
| `rate` (per entry) | binary32 float | clock ticks per server tick, or `0.0` when stopped |

Provenance: `black_box_confirmed` (`assets/mcrs/reports/packets.json` for packet id `116`; `command-time.md`, CMD-TIME-009). Kind: wire. Confidence: high. Experiment: CWT-EXP-05.

### CWT-TIM-002: Handling of `set_time` on the client

- **Observer:** a player: sky position and timeline-driven environment attributes after a time change.
- **Inputs:** a `set_time` packet with `packet_game_time` and a map of clock updates.
- **Behavior:** as `environment-attributes.md`, ENVA-CLK-003, defines:
  1. Set the level game time to `packet_game_time`.
  2. Advance every clock already in the clock table to `packet_game_time` (CWT-TIM-003, steps 2 and 3).
  3. For each entry in the packet, create the clock entry in the clock table if absent, then set its `total_ticks`, `partial_tick`, and `rate` to the values of the entry.
  4. Invalidate any cached per-tick environment attribute values on the client level so the next read uses the updated clock state at once (`environment-attributes.md`, ENVA-LAYER-008).
- **Postconditions:**
  - A `set_time` packet with zero entries updates game time, advances the clocks in the table by `packet_game_time − last_tick_game_time`, and invalidates the attribute cache.
  - A clock entry present in the packet has its previous accumulated state replaced by the entry values, not added to them.

Provenance: `source_suggested_black_box_confirmed` (`environment-attributes.md`, ENVA-CLK-003, and live 26.4 proxy run, 2026-12-20: dusk `12600` responds immediately to injected `set_time`). Kind: semantic. Confidence: high. Experiment: CWT-EXP-05.

### CWT-TIM-003: Client clock advance and rate rules

- **Observer:** a player: progression of the sun, moon, stars, and timeline attributes over ticks.
- **Inputs:** a target game time `G` and `last_tick_game_time` (`G0`).
- **Behavior:** as `environment-attributes.md`, ENVA-CLK-002, defines:
  1. On each normal tick, add `1` to the level game time, then execute steps 2 and 3 with `G` equal to that new game time.
  2. Compute `d = G − G0`, and set `G0` to `G`.
  3. For each clock already in the clock table, compute in binary64 arithmetic:
     - `x = partial_tick + d · rate`
     - `n = floor(x)`
     - Set `partial_tick` to `x − n`, converted to binary32.
     - Add `n` to `total_ticks`.
- **Rate behavior:**
  - A clock with `rate = 0.0` is stopped. Because `d · 0.0 = 0.0`, its `total_ticks` and `partial_tick` stay unchanged.
  - A clock with a custom positive rate (for example `0.25` or `2.5`) accumulates fractional ticks in `partial_tick` and carries whole ticks into `total_ticks`.
  - The advance formula applies no sign clamp to `d` or `rate`. A negative `d` or a negative `rate` moves the clock backward.
  - A valid server sends only `0.0` or a finite positive rate (`command-time.md`, CMD-TIME-009, CMD-TIME-014). Malformed non-finite `partial_tick` or `rate` entries are rejected (CWT-DEV-004).
- **Postconditions:**
  - Clocks that were not yet read and did not yet appear in `set_time` are not in the clock table. When first read, they start with `total_ticks = 0`, `partial_tick = 0.0`, and `rate = 1.0`.
  - With `rate = 0.0` and `partial_tick = 0.7`, the clock keeps `partial_tick = 0.7` and the same `total_ticks` across any number of ticks.

Provenance: `source_suggested_black_box_confirmed` (`environment-attributes.md`, ENVA-CLK-001 and ENVA-CLK-002; live 26.4 proxy run, 2026-12-20: `rate=0.0` held `sky_top (122.3, 102.7, 118.0)`, `rate=1.0` darkened to `(119.1, 96.2, 110.2)`, `rate=0.25` darkened ~1/4 to `(121.6, 101.1, 116.0)`, `rate=-1.0` brightened symmetrically to `(125.2, 109.6, 126.9)`). Kind: semantic. Confidence: high. Experiment: CWT-EXP-05.

### CWT-TIM-004: Singleplayer pause, frozen tick rate, and steps

- **Observer:** a player: whether the sky time and the entities advance while paused, frozen, or during a step.
- **Behavior:**
  1. A new play session starts with the tick rate state `20.0`, frozen flag `false`, and `0` steps that remain.
  2. At the start of each client tick without singleplayer pause, the client makes the decision "runs normally" one time. Then, if a step remains, the client decreases the steps that remain by `1`.
  3. One decision gates the level time advance (CWT-TIM-003, step 1) and the entity ticks (`client-entities.md`, CENTS-TIME-003). Thus a step of `n` ticks advances the game time, the clocks, and the entities by `n` ticks each.
  4. In a client tick in which the world does not run normally, level game time and clocks must not advance.
  5. When singleplayer pause is active, the client must not run client world ticks. The client does not make the decision of step 2, and the steps that remain do not decrease. Level game time, clocks, and entities must not advance.
  6. When singleplayer pause becomes active, the client saves the current tick residual. While paused, the frame partial tick equals that saved residual.
  7. When singleplayer pause ends, the client restores that saved residual before tick accumulation resumes.
  8. While the world does not run normally and the caller does not ignore frozen state, the frame partial tick is `1.0`. This rule has priority over step 6. During a step, the world runs normally, and the frame partial tick is the tick residual.
- **Edge cases:**
  - In multiplayer play (or on a published integrated server), an open escape menu does not activate singleplayer pause. Time continues to advance unless the server freezes the tick rate.
  - The server sends `ticking_state` and `ticking_step` in the level packets after each `respawn` (`dimension-change.md`, DIM-CHG-010). Thus the tick rate state between `respawn` and these packets has no observer. Whether a `respawn` resets the tick rate state is unspecified.

Provenance: `source_suggested_black_box_confirmed` for `/tick freeze` (live 26.4 run, 2026-12-20: dusk sky unchanged over 60 ticks) and singleplayer Escape pause (live 26.4 run, 2026-12-20: sky unchanged over 5 s while paused, then advanced after unpause). `source_suggested` for steps 1 to 3, for the steps that remain during pause, for the partial tick during a step, and for the exact saved and restored residual. Kind: semantic; unspecified for the reset on `respawn`. Confidence: high. Experiment: CWT-EXP-06.

---

## 3. Interpolation and dimension gating

### CWT-INT-001: Interpolated rain strength and thunder strength

- **Observer:** a player: fog colour, sky brightness, and weather attribute values in a frame.
- **Inputs:** `pt` (the frame partial tick); `prev_rain`, `curr_rain`, `prev_thunder`, and `curr_thunder`.
- **Behavior:** in binary32 arithmetic:
  1. `rain_strength(pt) = lerp(pt, prev_rain, curr_rain)`.
  2. `thunder_strength(pt) = lerp(pt, prev_thunder, curr_thunder) · rain_strength(pt)`.
- **Postconditions:**
  - The effective thunder strength returned to consumers is the interpolated thunder level multiplied by `rain_strength(pt)`. It is never returned unmultiplied.
  - When `rain_strength(pt) = 0.0`, `thunder_strength(pt) = 0.0` regardless of `curr_thunder`.
  - Because `game_event` types `7` and `8` set both previous and current levels to the same value, `rain_strength(pt)` equals `curr_rain` and `thunder_strength(pt)` equals `curr_thunder · curr_rain` for every `pt`.
  - Neither formula checks whether the dimension is a weather dimension (CWT-INT-003).

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run, 2026-12-20: `rain=0, thunder=1` matches clear sky; `rain=0.5, thunder=0.8` darkens below `rain=0.5, thunder=0.5`; `rain=1, thunder=1` reaches `(42.9, 46.7, 60.1)`). Kind: semantic. Confidence: high. Experiment: CWT-EXP-03.

### CWT-INT-002: Interpolation of clock-driven sky and time values

- **Observer:** a player: smooth motion of sky colours, sun angle, moon angle, and star angle between ticks.
- **Behavior:**
  1. Timeline tracks read only `total_ticks` of their clock (`environment-attributes.md`, ENVA-TL-005). The clock `partial_tick` does not enter timeline sampling.
  2. Sub-tick smoothness of sky colours and angles comes from the environment attribute partial-tick interpolation (`environment-attributes.md`, ENVA-LAYER-007). That step interpolates between the previous tick value and the current tick value with `pt`.
  3. When a clock has `rate = 0.0`, or when singleplayer pause or a frozen tick rate stops tick advances, `total_ticks` does not change. Successive ticks produce the same attribute value, so the sky stays still.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run, 2026-12-20: `rate=0.0` and `/tick freeze` hold sky constant). Kind: semantic. Confidence: high. Experiment: CWT-EXP-05.

### CWT-INT-003: Dimension gating of weather effects and flags

- **Observer:** a player: rain, thunder, and weather attribute shifts in different dimensions.
- **Behavior:**
  1. A dimension is a weather dimension if and only if its dimension type has `has_skylight` set to `true`, `has_ceiling` set to `false`, and its dimension id is not `minecraft:the_end`.
  2. The derived boolean `is_raining` is `true` if and only if the dimension is a weather dimension and `rain_strength(1.0) > 0.2`.
  3. The derived boolean `is_thundering` is `true` if and only if the dimension is a weather dimension and `thunder_strength(1.0) > 0.9`.
  4. The weather layer of environment attributes (`environment-attributes.md`, ENVA-LAYER-005) applies only in a weather dimension.
  5. In a non-weather dimension, the client does not clear `prev_rain`, `curr_rain`, `prev_thunder`, or `curr_thunder` on receipt of `game_event`. It keeps the stored values, and `rain_strength(pt)` and `thunder_strength(pt)` still return them. The sky and fog weather effects apply only in a weather dimension.
- **Postconditions:** in `minecraft:the_nether` (`has_ceiling: true`) and `minecraft:the_end` (id `minecraft:the_end`), `is_raining` and `is_thundering` are always `false`, even if the client receives `game_event` type `7` or `8` with `param = 1.0`.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run, 2026-12-20: Nether sky unchanged `(23.3, 36.7, 33.3)` and End sky unchanged `(19.0, 15.0, 19.0)` with no rain streaks under `event=7 1.0, 8 1.0`; note End terrain surface darkened `(70.8, 78.8, 52.8) -> (49.9, 53.1, 39.2)` because stored strengths remain `1.0`). Kind: semantic. Confidence: high. Experiment: CWT-EXP-04.

---

## 4. Initial values, dimension change and session boundaries

### CWT-RST-001: Initial values on a new play session

- **Observer:** a player or a state-inspection test immediately after the client joins a server.
- **Trigger:** the client receives `finish_configuration` (configuration, clientbound, id `3`) and then `login` (play, clientbound, id `51`).
- **Behavior:**
  1. The client starts the play session with an empty clock table and `last_tick_game_time = 0`.
  2. Any clock queried before a `set_time` packet populates it initializes with `total_ticks = 0`, `partial_tick = 0.0`, and `rate = 1.0`.
  3. The new client level starts with `game_time = 0`, `prev_rain = 0.0`, `curr_rain = 0.0`, `prev_thunder = 0.0`, and `curr_thunder = 0.0`.
- **Postconditions:** if no weather `game_event` arrives after `login`, the client stays in clear weather. A vanilla server sends the level packets after `login` (`dimension-change.md`, DIM-CHG-010): `set_time`, and in the rain case `game_event` types `1`, `7`, and `8` before event `13`.

Provenance: `black_box_confirmed` (`assets/mcrs/reports/packets.json` for packet ids `3` and `51`, and live 26.4 wire capture showing `respawn`, `set_time`, `event=1`, `event=7`, `event=8`, `event=13` on rainy return, 2026-12-20). Kind: semantic. Confidence: high. Experiment: CWT-EXP-07.

### CWT-RST-002: Dimension change on `respawn`

- **Observer:** a player who respawns or travels through a portal.
- **Trigger:** the client receives `respawn` (play, clientbound, id `85`).
- **Behavior:**
  1. The client compares only the dimension id of `respawn` with the current dimension id. The dimension type field of `respawn` does not take part in this decision.
  2. If the target dimension id differs from the current dimension id:
     - The client creates a new client level.
     - `prev_rain`, `curr_rain`, `prev_thunder`, and `curr_thunder` reset to `0`.
     - `game_time`, the clock table, and `last_tick_game_time` stay as they were. They do not reset (CWT-DEV-003).
  3. If the target dimension id equals the current dimension id:
     - The client keeps the current client level, with its dimension type, also when the dimension type field of `respawn` names another dimension type.
     - `prev_rain`, `curr_rain`, `prev_thunder`, `curr_thunder`, `game_time`, the clock table, and `last_tick_game_time` all stay as they were.
- **Edge cases:**
  - A vanilla server does not change the dimension type of a dimension during a play session. A `respawn` with the same dimension id and another dimension type comes only from another server.
  - Because `game_time` stays at its session value across cross-dimension `respawn`, ticks running before the next `set_time` advance clocks forward normally from `last_tick_game_time` with no backward jump and no double-advance (CWT-DEV-003).

Provenance: `black_box_confirmed` (`assets/mcrs/reports/packets.json` for packet id `85`); `source_suggested_black_box_confirmed` for reset and retention rules (live 26.4 proxy run, `wave2-weather-rst-26-4.txt`, 2026-12-20, server `set_time` dropped after noon setup: `01_clear_noon` `sky_top=(136.40,178.10,255.00)`, `02_rain_noon` `sky_top=(96.10,108.20,138.70)`, `03_after_same_dim_respawn` `sky_top=(96.00,108.10,138.70)` rain preserved, `04_in_nether` `sky_top=(44.80,14.70,11.00)`, `05_after_cross_dim_return` `sky_top=(136.40,178.10,255.00)` rain reset to clear and noon Overworld clock preserved); `source_suggested` for step 1 and for the dimension type in step 3. Kind: semantic for steps 1 to 3; deviation for retaining `game_time` in step 2 and the edge case (CWT-DEV-003). Confidence: high. Experiment: CWT-EXP-07.

### CWT-RST-003: Session boundary on `start_configuration` and disconnect

- **Observer:** a player who re-enters configuration or disconnects from a server.
- **Trigger:** the client receives `start_configuration` (play, clientbound, id `121`), or the connection disconnects.
- **Behavior:**
  1. The client clears the current client level and discards `prev_rain`, `curr_rain`, `prev_thunder`, `curr_thunder`, and `game_time`.
  2. The client discards the play session, with the clock table and `last_tick_game_time`.
- **Postconditions:** when a later `finish_configuration` (id `3`) and `login` (id `51`) begin the next play session, no weather or clock state remains from the previous session (CWT-RST-001).

Provenance: `black_box_confirmed` (`assets/mcrs/reports/packets.json` for packet id `121`); `source_suggested_black_box_confirmed` for disconnect/rejoin reset (live 26.4 proxy run via `/transfer`, `wave2-weather-rst003-26-4.txt`, 2026-12-20, weather and `set_time` dropped after reconnect: `01_before_transfer_dusk_rain` `sky_top=(57.50,64.60,85.00)` -> `02_after_transfer_dropped` `sky_top=(131.30,171.60,246.00)` clear morning); `source_suggested` for spontaneous server-initiated `start_configuration` id `121` mid-session (not run: stock vanilla server does not trigger id `121` during steady play without a custom configuration-capable server). Kind: semantic. Confidence: high. Experiment: CWT-EXP-07.

---

## 5. Intentional deviations

### CWT-DEV-001: Inverted rain levels on `game_event` types 1 and 2

- **Rule:** CWT-WTH-002, steps 2 and 3 (`event = 1` sets rain level to `1.0`; `event = 2` sets rain level to `0.0`).
- **Reference:** in the reference client, `event = 1` (sent when rain starts and on join or respawn in rain) sets both `prev_rain` and `curr_rain` to `0.0`, and `event = 2` (sent when rain stops) sets both to `1.0`.
- **Reason:** the values are inverted relative to the event meanings on the wire. A vanilla server always sends `event = 7` right after `event = 1` or `event = 2`, which hides the inversion in normal play.
- **Visible to the client:** no in normal play against a vanilla server; yes only if a server sends `event = 1` or `event = 2` with no later `event = 7`, or in the instant between the two packets.
- **Bug reference:** `none`.
- **Test:** a differential test does not send `event = 1` or `event = 2` alone for the inverted value. It compares weather state after the full transition sequence with `event = 7`.

### CWT-DEV-002: Handling of `NaN` in weather level clamping

- **Rule:** CWT-WTH-003, step 1 (`NaN` leaves stored rain and thunder levels unchanged).
- **Reference:** the reference clamp lets `NaN` pass through into both previous and current stored levels.
- **Reason:** a malformed float packet must not poison weather rendering, lighting, or fog calculations with `NaN`.
- **Visible to the client:** no against a valid server, because valid servers send finite values in `[0.0, 1.0]`.
- **Bug reference:** `none`.
- **Test:** a differential test does not expect `NaN` to be stored when `game_event` type `7` or `8` carries `NaN`.

### CWT-DEV-003: Retain `game_time` across cross-dimension `respawn`

- **Rule:** CWT-RST-002, step 2 and the last edge case.
- **Reference:** on a cross-dimension `respawn`, the reference client resets the new client level's `game_time` to `0`, while `last_tick_game_time` keeps the old session value. If a client tick runs before `set_time` arrives, the advance computes `d = 1 − last_tick_game_time` and moves every clock backward.
- **Reason:** keeping the single session `game_time` across cross-dimension `respawn` avoids a transient backward clock jump between `respawn` and the following `set_time` without duplicating game time state or suppressing ticks.
- **Visible to the client:** only if a client tick runs after a cross-dimension `respawn` and before the server's `set_time` packet arrives (on a vanilla server, `set_time` arrives immediately after `respawn`).
- **Bug reference:** `none`.
- **Test:** a differential test delivers `set_time` before comparing `game_time` or clock values after a cross-dimension `respawn`, or skips ticks in that gap.

### CWT-DEV-004: Handling of non-finite `partial_tick` or `rate` in `set_time`

- **Rule:** CWT-TIM-002, step 3 and CWT-TIM-003 (reject clock entries with non-finite `partial_tick` or `rate`).
- **Reference:** the reference client stores and computes with the received `partial_tick` and `rate` without rejecting `NaN` or `±∞`.
- **Reason:** a malformed `set_time` packet must not poison clock state or sky calculations with `NaN` or `±∞`. With finite binary32 inputs and a 64-bit tick difference, the binary64 catch-up result is always finite. Thus the client checks only the entry.
- **Visible to the client:** no against a valid server, because valid servers send finite values.
- **Bug reference:** `none`.
- **Test:** a differential test does not expect `NaN` or `±∞` to be stored when `set_time` carries non-finite `partial_tick` or `rate`.

---

## 6. Experiments

### CWT-EXP-01: Immediate update and clamping of `game_event` types 7 and 8

- **Steps:**
  1. Connect a client to a test server in the overworld in clear weather.
  2. Send `game_event` type `7` with `param = 0.6`. Inspect `prev_rain`, `curr_rain`, and `rain_strength(0.0)`.
  3. Send `game_event` type `7` with `param = 1.8` and then `param = −0.5`. Inspect `prev_rain` and `curr_rain`.
  4. Send `game_event` type `8` with `param = 0.4`, then `param = 2.0`, then `param = −1.0`. Inspect `prev_thunder` and `curr_thunder`.
- **Expected result:** `prev_rain` and `curr_rain` both equal `0.6`, then `1.0`, then `0.0`. `prev_thunder` and `curr_thunder` both equal `0.4`, then `1.0`, then `0.0`. `rain_strength(0.0)` equals `curr_rain` immediately with no ramp.

### CWT-EXP-02: No client-side weather stepping per tick

- **Steps:**
  1. Connect a client to a test server in the overworld.
  2. Send `game_event` type `7` with `param = 0.5` and `game_event` type `8` with `param = 0.5`.
  3. Advance 40 normal client ticks. Do not send another `game_event` packet.
  4. Inspect `prev_rain`, `curr_rain`, `prev_thunder`, and `curr_thunder`.
- **Expected result:** all four stored values stay `0.5`.

### CWT-EXP-03: Effective thunder strength multiplication

- **Steps:**
  1. Connect a client to a test server in the overworld.
  2. Send `game_event` type `7` with `param = 0.5` and `game_event` type `8` with `param = 0.8`.
  3. Read `thunder_strength(0.0)`, `thunder_strength(0.5)`, and `thunder_strength(1.0)`.
  4. Send `game_event` type `7` with `param = 0.0` and read `thunder_strength(1.0)`.
- **Expected result:** step 3 returns `0.4` for every partial tick (`0.5 · 0.8`). Step 4 returns `0.0` even though `curr_thunder` stays `0.8`.

### CWT-EXP-04: Dimension gating in non-weather dimensions

- **Steps:**
  1. Connect a client to a test server in `minecraft:the_nether`.
  2. Send `game_event` type `7` with `param = 1.0` and `game_event` type `8` with `param = 1.0`.
  3. Read `rain_strength(1.0)`, `thunder_strength(1.0)`, `is_raining`, `is_thundering`, and `visual/sky_color`.
  4. Repeat steps 1 to 3 in `minecraft:the_end`.
- **Expected result:** in both dimensions, `rain_strength(1.0)` and `thunder_strength(1.0)` return `1.0`, while `is_raining` and `is_thundering` are `false` and the weather attribute layer does not apply.

### CWT-EXP-05: Client clock advance with stopped, fractional, and negative rates

- **Steps:**
  1. Connect a client to a test server in the overworld.
  2. Send `set_time` with `game time = 100` and clock `minecraft:overworld` set to `total_ticks = 6000`, `partial_tick = 0.5`, `rate = 0.0`.
  3. Advance 20 normal client ticks. Inspect `total_ticks`, `partial_tick`, and the sun position.
  4. Send `set_time` with `game time = 120` and `rate = 0.25`, `total_ticks = 100`, `partial_tick = 0.0`. Advance 10 normal client ticks and inspect `total_ticks` and `partial_tick`.
  5. Send `set_time` with `game time = 130` and `rate = −1.0`, `total_ticks = 100`, `partial_tick = 0.0`. Advance 5 normal client ticks and inspect `total_ticks`.
- **Expected result:** after step 3, `total_ticks` is `6000`, `partial_tick` is `0.5`, and the sun does not move. After step 4, `total_ticks` is `102` and `partial_tick` is `0.5`. After step 5, `total_ticks` is `95`.

### CWT-EXP-06: Singleplayer pause and frozen tick rate

- **Steps:**
  1. Load an unpublished singleplayer world in the overworld with daylight that advances.
  2. Open the escape menu and wait 5 seconds. Close the menu and inspect `game time` and `minecraft:overworld` `total_ticks`.
  3. Run `/tick freeze` and wait 5 seconds. Inspect `game time`, `minecraft:overworld` `total_ticks`, and the frame partial tick.
- **Expected result:** neither `game time` nor `total_ticks` advances during step 2 or step 3. During step 3, the frame partial tick is `1.0`.

### CWT-EXP-07: Join, respawn, and configuration boundaries

- **Steps:**
  1. Join a test server that sends `login` with no `set_time` and no weather `game_event`. Inspect weather levels, `game_time`, and `minecraft:overworld` clock state.
  2. Send `set_time` with `game time = 500`, `total_ticks = 6000`, `partial_tick = 0.25`, `rate = 1.0`, and send `game_event` type `7` with `param = 0.7`.
  3. Send `respawn` with the same dimension id. Inspect weather levels, `game_time`, and the clock entry.
  4. Send `respawn` with a different dimension id (for example `minecraft:the_nether`). Inspect weather levels, `game_time`, and the clock entry before the next tick.
  5. Send `start_configuration`, complete configuration with `finish_configuration`, and send `login`. Inspect weather levels, `game_time`, and the clock entry.
- **Expected result:** step 1 shows all zeros with `rate = 1.0`. Step 3 keeps `curr_rain = 0.7`, `game_time = 500`, and `total_ticks = 6000`. Step 4 resets weather levels to `0`, retains `game_time = 500`, and keeps `minecraft:overworld` at `total_ticks = 6000`, `partial_tick = 0.25`, `rate = 1.0`. Step 5 resets weather levels, `game_time`, `last_tick_game_time`, and the clock table to their initial values.

---

## 7. Unresolved

None.
