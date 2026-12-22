# The air bubbles of the HUD in the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how the vanilla client draws the air bubbles of the local player in the HUD.
It states when the bubbles show, their sprites, their position and their states. It also states the
shake of the empty bubbles and the local burst sound. The server side of the air
supply and drowning is in `environment-damage.md`, section 3. The eye-in-water test is in
`entity-fluids.md`, FLD-EYE-001. The health bar and the food bar are in `client-health-hud.md`.
The document does not prescribe an architecture.

## 0. Conventions

### 0.1 Terms

- **Local player**, **frame**, **client tick**, **HUD**, **HUD game mode**, **hidden HUD**,
  **level loading screen**, **GUI unit**, **W**, **H**, **GUI sprite**: as `client-health-hud.md`,
  section 0.1, defines them. All sprites of this document have the scaling `stretch` and a target
  of 9 × 9 GUI units.
- **Air supply** `a`: the integer value of entity data entry 1 of the local player (ENV-AIR-001).
- **Maximum air supply** `m`: the maximum air supply of the local player (ENV-AIR-001, 300 for a
  player).
- **Clamped air** `c`: `clamp(a, 0, m)`.
- **Eyes in water**: the Boolean result of FLD-EYE-001 for the local player on the client.
- **Bubble**: one of the 10 places of 9 × 9 GUI units in the air row, with index `b` from 1
  (rightmost) to 10 (leftmost).
- **Vehicle hearts** `V`: the number of hearts that the HUD shows for the vehicle (CAH-POS-002).
- **HUD tick count** `T`: the integer counter of `client-health-hud.md`, CHH-BLK-002.

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents".

The observer of each rule is a player in normal play who sees the HUD at a known GUI scale and
hears local client sounds.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CAH-SHOW` | when the HUD draws the air bubbles |
| `CAH-POS` | the position of the bubbles |
| `CAH-SPR` | the sprite resource IDs |
| `CAH-MAP` | the mapping from air supply to full, bursting, empty and blank bubbles |
| `CAH-FX` | the shake of the empty bubbles and the local burst sound |

---

## 1. Visibility

### CAH-SHOW-001: When the air bubbles show

- **Observer:** a player who looks at the HUD.
- **Inputs:** a frame in a world; `c`; `m`; eyes in water; the conditions of CHH-SHOW-001.
- **Behavior:** the HUD draws the air bubbles when all these conditions are true:
  1. The camera entity is a player and the HUD game mode is survival or adventure.
  2. The HUD is not hidden (F1).
  3. The level loading screen does not show (`client-hotbar.md`, CHB-HUD-003).
  4. Either eyes in water is true, or `c < m`.
- **Postconditions:**
  - In creative mode and in spectator mode, the HUD draws no air bubbles.
  - With eyes in water and `a = 300`, the HUD draws 10 full bubbles. An example is a player with the
    effect `water_breathing`.
  - When the local player leaves water with `a < 300`, the HUD keeps the bubbles visible until
    `a` refills to `300`.
  - A negative air supply `a < 0` gives `c = 0`, which satisfies `c < m` and keeps the bubbles
    visible.
  - An open screen does not stop the draw; the screen draws over the HUD.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium.

---

## 2. Layout and positioning

### CAH-POS-001: Horizontal layout of the 10 bubbles

- **Observer:** a player who looks at the HUD at a known GUI scale.
- **Inputs:** `W`; the bubble index `b` from 1 to 10.
- **Behavior:** the left edge of the bubble `b` is at `x = floor(W / 2) + 82 − 8 · (b − 1)`.
- **Postconditions:**
  - The right edge of bubble 1 is at `floor(W / 2) + 91`. The food bar has the same right edge
    (CHH-FOOD-002).
  - Adjacent bubbles overlap by 1 column of GUI units.
  - The bubbles deplete from the left (index 10) to the right (index 1).
  - Example: at `W = 480`, bubble 1 is at `x = 322` and bubble 10 is at `x = 250`.

Provenance: `source_suggested`. Kind: layout. Confidence: medium.

### CAH-POS-002: Vertical position and the hearts of the vehicle

- **Observer:** a player who looks at the HUD on foot and on a living vehicle.
- **Inputs:** `H`; the vehicle of the local player.
- **Behavior:**
  1. When the local player rides a living entity with the maximum health `M`, let
     `V = min(30, floor(floor(M + 0.5) / 2))`. Else `V = 0`.
  2. Let `rows = ceil(V / 10)`.
  3. The top of the air row is at `y = H − 49 − 10 · max(0, rows − 1)`.
- **Postconditions:**
  - The air row is 10 GUI units above the food bar, or above the top row of the vehicle hearts.
  - A boat and a minecart are not living entities, so they give `V = 0`.
  - Examples at `H = 270`:

| `M` of the vehicle | `V` | `rows` | `y` |
|--------------------|-----|--------|-----|
| no vehicle | 0 | 0 | 221 |
| 20 | 10 | 1 | 221 |
| 30 | 15 | 2 | 211 |
| 60 | 30 | 3 | 201 |

Provenance: `source_suggested`. Kind: layout. Confidence: medium.

---

## 3. Sprites

### CAH-SPR-001: Air bubble sprite names

- **Observer:** a player who sees the bubbles in the HUD.
- **Inputs:** the state of a bubble: full, bursting or empty.
- **Behavior:** the HUD draws these GUI sprites:

| State of the bubble | Sprite |
|---------------------|--------|
| Full | `minecraft:hud/air` |
| Bursting | `minecraft:hud/air_bursting` |
| Empty | `minecraft:hud/air_empty` |

Provenance: `source_suggested_black_box_confirmed` for the names, from
`assets/minecraft/textures/gui/sprites/hud/` of the client jar. `source_suggested` for the state
that each sprite shows. Kind: layout. Confidence: medium.

---

## 4. Mapping air supply to bubbles

### CAH-MAP-001: Full, bursting, empty and blank bubbles

- **Observer:** a player who watches the air row under water and during the refill.
- **Inputs:** `c`; `m`; eyes in water.
- **Behavior:**
  1. Let `n(k) = ceil(f32(10 · k) / f32(m))` for an integer `k`.
  2. The bubbles 1 to `n(c − 2)` are full.
  3. When eyes in water is true and `n(c)` is not equal to `n(c − 2)`, the bubble `n(c)` bursts.
  4. Let `e = n(c + 1)` when eyes in water is true and `c` is not 0. Else let `e = n(c)`. Each
     bubble with an index more than `e` is empty.
  5. Each other bubble is blank: the HUD draws nothing in its place.
- **Postconditions:**
  - For `m = 300` with eyes in water, the rule gives these states:

| `a` | Full | Bursting | Blank | Empty |
|-----|------|----------|-------|-------|
| 300 | 1 to 10 | none | none | none |
| 272, 271 | 1 to 9 | 10 | none | none |
| 270 | 1 to 9 | none | 10 | none |
| 269 | 1 to 9 | none | none | 10 |
| 150 | 1 to 5 | none | 6 | 7 to 10 |
| 149 | 1 to 5 | none | none | 6 to 10 |
| 30 | 1 | none | 2 | 3 to 10 |
| 2, 1 | none | 1 | none | 2 to 10 |
| 0 or less | none | none | none | 1 to 10 |

  - With `m = 300`, the bubble `b` bursts for two values of `c`, `30 · b − 28` and `30 · b − 29`.
  - Then a bubble from 2 to 10 is blank for one value, `c = 30 · b − 30`, and becomes empty.
    Bubble 1 has no blank state. It becomes empty at `c = 0`.
  - With eyes in water false, no bubble bursts, and `e = n(c)`. The bubble `n(c)` is blank when
    `n(c − 2)` is less than `n(c)`.

Provenance: `source_suggested`. Kind: layout. Confidence: medium.

---

## 5. Shake and burst sound

### CAH-FX-001: The shake of the empty bubbles

- **Observer:** a player who watches the air row with no air.
- **Inputs:** the empty bubbles (CAH-MAP-001); `T`.
- **Behavior:**
  1. When all 10 bubbles are empty and `T` is even, each bubble gets a shake of 0 or 1 GUI unit
     down. Else no bubble has a shake.
  2. The HUD chooses the shake for each bubble separately, with the chance 1/2 for each value.
  3. All frames of one client tick show the same choice.
- **Postconditions:**
  - The bubbles shake only when `a` is 0 or less.
  - The shake changes 10 times in each second at the normal tick rate, not in each frame.
- **Edge cases:** which bubble gets which value is unspecified, as in CHH-MOV-001.

Provenance: `source_suggested`. Kind: unspecified. Confidence: medium. Reason: a player sees the
shake, but not the choice for each bubble.

### CAH-FX-002: The local burst sound

- **Observer:** a player who listens while the air supply decreases under water.
- **Inputs:** the bubble `b` that bursts and the number `E` of empty bubbles (CAH-MAP-001).
- **Behavior:**
  1. When a bubble bursts, the client plays `minecraft:ui.hud.bubble_pop` one time for that bubble.
     The volume is `0.5 + 0.1 · max(0, E − 2)`. The pitch is `1.0 + 0.1 · max(0, E − 4)`.
  2. The sound does not play again until a bubble with a different index bursts, or until eyes in
     water becomes false.
- **Postconditions:**
  - With `m = 300`, the volume is `0.5` for the bubbles 10 to 8 and increases to `1.2` for bubble 1.
  - With `m = 300`, the pitch is `1.0` for the bubbles 10 to 6 and increases to `1.5` for bubble 1.
  - The server sends no packet for this sound.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium.

---

## 6. Unresolved

No artefact shows the air row. These checks need a capture of the vanilla HUD that a fixture can
hold.

- **E1** (screenshot). Set the GUI scale. Put the eyes of a survival player in water. Capture the
  row for each `a` of the table of CAH-MAP-001. Repeat on dry land with `a = 150` and `a = 271`.
  Compare the position and the state of each bubble (CAH-POS-001, CAH-MAP-001).
- **E2** (screenshot). Stay on dry land with `a = 150`. Ride a horse with the maximum health 20, 30
  and 60. Compare `y` with the table of CAH-POS-002.
- **E3** (screenshot). Capture two client ticks with `a = 0`, with two frames in each client tick.
  Compare the shake (CAH-FX-001).
- **E4** (sound). Record each local sound event while `a` decreases from 300 to 0 (CAH-FX-002).
- **E5** (screenshot). Use `a = 150` under water. Capture the HUD with F1, in creative mode and in
  spectator mode (CAH-SHOW-001).
