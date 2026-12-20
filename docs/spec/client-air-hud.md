# The air bubbles of the HUD in the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how the vanilla client draws the air bubbles of the local player in the HUD.
It states when the bubbles show, their sprites, their position, the mapping from air supply to
bubble states, the empty-bubble wobble, and the local bubble pop sound. The server side of the air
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
- **Vehicle hearts** `V`: the number of health hearts that the HUD shows for the living entity
  that the local player rides (0 when the player rides no such entity, clamped to 30 maximum;
  CAH-POS-002).
- **HUD tick count** `T`: the integer counter of `client-health-hud.md`, CHH-BLK-002.
- **Last popped bubble** `P`: an integer state of the HUD that starts at 0.

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents".

The observer of each rule is a player in normal play who sees the HUD at a known GUI scale and
hears local client sounds. Rules upgraded after the 2026-12-20 live vanilla 26.4 `McProxy` runs
note their verified scope; the remaining rules and sub-conditions carry `source_suggested`.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CAH-SHOW` | when the HUD draws the air bubbles |
| `CAH-POS` | the position and vehicle-row offset of the bubbles |
| `CAH-SPR` | the sprite resource IDs |
| `CAH-MAP` | the mapping from air supply to full, bursting, empty and blank bubbles |
| `CAH-FX` | the empty-bubble wobble and the local pop sound |
| `CAH-EXP` | experiments against the vanilla client |

### 0.4 Constants

| Value | Data | Rule |
|-------|------|------|
| Number of bubbles | 10 | CAH-POS-001 |
| Size of each bubble sprite | 9 × 9 GUI units | CAH-POS-001 |
| Horizontal step between bubbles | 8 GUI units | CAH-POS-001 |
| Right edge anchor `xRight` | `floor(W / 2) + 91` | CAH-POS-001 |
| Base row top `yBase` | `H − 49` | CAH-POS-002 |
| Vehicle row height | 10 GUI units | CAH-POS-002 |
| Maximum vehicle hearts counted | 30 | CAH-POS-002 |
| Bursting tick offset | `−2` | CAH-MAP-001 |
| Empty delay duration (underwater, `c != 0`) | `1` | CAH-MAP-001 |
| Pop sound base volume, step, threshold | `0.5`, `0.1`, `3` | CAH-FX-002 |
| Pop sound base pitch, step, threshold | `1.0`, `0.1`, `5` | CAH-FX-002 |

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
  - When the local player has eyes in water and `a = 300` (for example with `water_breathing` or
    in a `bubble_column`), condition 4 is true and the HUD draws 10 full bubbles.
  - When the local player leaves water with `a < 300`, the HUD keeps the bubbles visible until
    `a` refills to `300`.
  - A negative air supply `a < 0` gives `c = 0`, which satisfies `c < m` and keeps the bubbles
    visible.
  - An open screen does not stop the draw; the screen draws over the HUD.

Provenance: `source_suggested_black_box_confirmed` for underwater `air = 300`, dry refill `air = 150`, and F1 hide (live 26.4 proxy run 2026-12-20); `source_suggested` for creative/spectator/level-loading screen cases. Kind: semantic. Confidence: medium.

---

## 2. Layout and positioning

### CAH-POS-001: Horizontal layout of the 10 bubbles

- **Observer:** a player who looks at the HUD at a known GUI scale.
- **Inputs:** `W`; bubble index `b` from 1 to 10.
- **Behavior:**
  1. Let `xRight = floor(W / 2) + 91`.
  2. The left edge of bubble `b` is `x = xRight − (b − 1) · 8 − 9`.
  3. Each bubble sprite is drawn at size 9 × 9 GUI units.
- **Postconditions:**
  - Bubble 1 is at the right end. Its right edge aligns with the right edge of the hotbar and of
    the food bar (`CHH-FOOD-002`, with `j = b − 1`).
  - Adjacent bubbles overlap by 1 column of GUI units.
  - Bubbles deplete from left (index 10) to right (index 1).
  - Example: at `W = 480`, `xRight = 331`. Bubble 1 is at `x = 322` and bubble 10 is at `x = 250`.

Provenance: `source_suggested_black_box_confirmed` (bubble alignment and left-to-right depletion, live 26.4 proxy run 2026-12-20). Kind: layout. Confidence: high.

### CAH-POS-002: Vertical position and vehicle health offset

- **Observer:** a player who looks at the HUD on foot and while riding a living vehicle.
- **Inputs:** `H`; the vehicle of the local player (if any).
- **Behavior:**
  1. If the local player rides a living entity whose health the HUD shows, compute
     `V = min(30, floor(max_vehicle_health + 0.5) / 2)` using integer division after the floor.
     Else `V = 0`.
  2. Let `rows = ceil(V / 10.0)` (0 when `V = 0`, 1 for `1 ≤ V ≤ 10`, 2 for `11 ≤ V ≤ 20`, 3 for
     `21 ≤ V ≤ 30`).
  3. The base air line is `yLine = H − 49`.
  4. When `V = 0`, the food bar draws at `H − 39` and the air line stays effectively `H − 49`.
     When `V > 0`, the food bar does not draw and the vehicle hearts take `rows` rows starting at
     `H − 39` going up by 10 GUI units per row; the air line moves up to
     `yLine = H − 49 − (rows − 1) · 10`.
- **Postconditions:**
  - The single formula `y = H − 49 − max(0, rows − 1) · 10` holds for all values of `V`:
    - `V = 0` (on foot, or riding a boat or minecart): `y = H − 49` (10 GUI units above the food
      bar at `H − 39`).
    - `1 ≤ V ≤ 10` (1 row of mount hearts): `y = H − 49` (10 GUI units above the mount hearts).
    - `11 ≤ V ≤ 20` (2 rows of mount hearts): `y = H − 59`.
    - `21 ≤ V ≤ 30` (3 rows of mount hearts): `y = H − 69`.
  - Example: at `H = 270` with no mount, `y = 221`. With a horse of 30 max health (`V = 15`,
    `rows = 2`), `y = 211`.

Provenance: `source_suggested_black_box_confirmed` for 1/2/3-row mount offsets `H − 49`, `H − 59`, `H − 69` on dry land (`pr7_cah_12_mount_1row_dry.png`, `pr7_cah_13_mount_2row_dry.png`, `pr7_cah_14_mount_3row_dry.png`, live 26.4 follow-up 2026-12-20; no accompanying text log). Kind: layout. Confidence: high.

---

## 3. Sprites

### CAH-SPR-001: Air bubble sprite names

- **Observer:** a player who sees the bubbles in the HUD.
- **Inputs:** the state of a bubble (full, bursting or empty).
- **Behavior:** the HUD draws these GUI sprites from the default namespace:

| Bubble state | Sprite resource ID | Asset path |
|--------------|--------------------|------------|
| Full | `minecraft:hud/air` | `assets/minecraft/textures/gui/sprites/hud/air.png` |
| Bursting | `minecraft:hud/air_bursting` | `assets/minecraft/textures/gui/sprites/hud/air_bursting.png` |
| Empty | `minecraft:hud/air_empty` | `assets/minecraft/textures/gui/sprites/hud/air_empty.png` |

- **Postconditions:** all three sprites exist in the client assets and render at 9 × 9 GUI units
  with stretch scaling.

Provenance: `source_suggested_black_box_confirmed` (`air`, `air_bursting` at `air = 272`/`271`, and `air_empty`, live 26.4 proxy run 2026-12-20). Kind: layout. Confidence: high.

---

## 4. Mapping air supply to bubbles

### CAH-MAP-001: Full, bursting, empty and blank counts

- **Observer:** a player who watches the air row while submerged and while refilling.
- **Inputs:** `a`; `m`; eyes in water.
- **Behavior:**
  1. Let `c = clamp(a, 0, m)`.
  2. Define `slot(c, m, offset) = ceil(f32((c + offset) · 10) / f32(m))`.
  3. Compute:
     - `full = slot(c, m, −2)`.
     - `pop_pos = slot(c, m, 0)`.
     - `delay = 1` when `c != 0` and eyes in water is true; else `delay = 0`.
     - `empty = 10 − slot(c, m, delay)`.
     - `has_burst = (full != pop_pos)`.
  4. When eyes in water is false, reset the last popped bubble `P = 0`.
  5. For each bubble `b` from 1 to 10, draw the first matching case:
     - If `b ≤ full`: draw `minecraft:hud/air` at `(x, y)`.
     - Else if `has_burst` and `b == pop_pos` and eyes in water is true: draw
       `minecraft:hud/air_bursting` at `(x, y)`, and run CAH-FX-002 for bubble `b`.
     - Else if `b > 10 − empty`: draw `minecraft:hud/air_empty` at `(x, y + wobble)` (CAH-FX-001).
     - Else: draw nothing for bubble `b` (a blank gap).
- **Postconditions:**
  - For a player with `m = 300` underwater, the rule gives these exact states:

| `a` | `c` | `full` | `pop_pos` | `empty` | Bubble result (1..10) |
|-----|-----|--------|-----------|---------|-----------------------|
| 300 | 300 | 10 | 10 | −1 | 10 full |
| 272 | 272 | 9 | 10 | 0 | 9 full, #10 bursting (plays pop sound) |
| 271 | 271 | 9 | 10 | 0 | 9 full, #10 bursting (no repeat sound) |
| 270 | 270 | 9 | 9 | 0 | 9 full, #10 blank (1-tick gap) |
| 269 | 269 | 9 | 9 | 1 | 9 full, #10 empty |
| 150 | 150 | 5 | 5 | 4 | 5 full, #6 blank, 4 empty (#7..10) |
| 149 | 149 | 5 | 5 | 5 | 5 full, 5 empty (#6..10) |
| 30 | 30 | 1 | 1 | 8 | 1 full, #2 blank, 8 empty (#3..10) |
| 2 | 2 | 0 | 1 | 9 | #1 bursting, 9 empty (#2..10) |
| 1 | 1 | 0 | 1 | 9 | #1 bursting, 9 empty (#2..10) |
| 0 | 0 | 0 | 0 | 10 | 10 empty (wobbling) |
| −10 | 0 | 0 | 0 | 10 | 10 empty (wobbling) |

  - Each bubble spends 2 air ticks in the bursting state (`c` at `30·b − 28` and `30·b − 29` for
    `m = 300`), then 1 air tick blank (`c = 30·b − 30`), then becomes empty.
  - When `eyes in water` is false (refilling out of water), `has_burst` never draws the bursting
    sprite and never plays the pop sound; `delay = 0` removes the 1-tick gap so each bubble steps
    from blank (when `b == pop_pos`) to full.

Provenance: `source_suggested_black_box_confirmed` for `300`, `272`/`271` bursting, `270` blank gap, `150`, `30`, `0`/`−10`, and dry refill at `150` with no blank gap (live 26.4 proxy run 2026-12-20); `source_suggested` for dry `272`/`271` bursting suppression and remaining `delay = 1` edge rows. Kind: layout. Confidence: medium.

---

## 5. Wobble and pop sound

### CAH-FX-001: Empty-bubble wobble

- **Observer:** a player who watches the air row while at zero air.
- **Inputs:** `empty` (CAH-MAP-001); `T`.
- **Behavior:**
  1. When `empty == 10` and `T mod 2 == 0`, each empty bubble adds a vertical offset `wobble` of 0
     or 1 GUI unit downward.
  2. Else `wobble = 0` for each empty bubble.
  3. The choice uses the HUD random sequence of CHH-MOV-001 (seeded once per client tick with
     `T · 312871`, after the hearts and the food bar consume their values).
- **Postconditions:**
  - All 10 empty bubbles wobble on even client ticks only when `c = 0` (i.e. `a ≤ 0`).
  - Which individual bubble shifts by 1 GUI unit is unspecified.

Provenance: `source_suggested`. Kind: unspecified. Confidence: medium.

### CAH-FX-002: Local bubble pop sound

- **Observer:** a player who listens while losing air underwater.
- **Inputs:** bursting bubble index `b`; `empty` (CAH-MAP-001); `P`.
- **Behavior:**
  1. When `P != b`, the client plays `minecraft:ui.hud.bubble_pop` locally on the player:
     - `volume = 0.5 + 0.1 · max(0, empty − 3 + 1)`
     - `pitch = 1.0 + 0.1 · max(0, empty − 5 + 1)`
  2. Set `P = b`.
  3. When eyes in water becomes false, CAH-MAP-001 step 4 resets `P = 0`.
- **Postconditions:**
  - Each bubble plays the pop sound one time as it enters the bursting state.
  - For `m = 300`, the volume starts at `0.5` for bubbles 10..8 (`empty = 0..2`), then rises by
    `0.1` per popped bubble up to `1.2` for bubble 1 (`empty = 9`).
  - For `m = 300`, the pitch starts at `1.0` for bubbles 10..6 (`empty = 0..4`), then rises by
    `0.1` per popped bubble up to `1.5` for bubble 1 (`empty = 9`).
  - The server sends no packet for this sound.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium.

---

## 6. Experiments

CAH-EXP-01, CAH-EXP-02, CAH-EXP-03 (visual burst only), CAH-EXP-04, CAH-EXP-05, CAH-EXP-06
(empty sprite only), CAH-EXP-07 (visual refill only), CAH-EXP-08 (dry-land 1/2/3-row horse
offsets), and CAH-EXP-09 ran against vanilla 26.4 on 2026-12-20. Local pop audio (`CAH-FX-002`),
per-tick empty wobble (`CAH-FX-001`), and `delay = 1` edge rows remain to be verified:

- **CAH-EXP-01 (air = 300 underwater):** Submerge the player in survival with `water_breathing` or
  a `bubble_column`. Capture a frame. Expect 10 `minecraft:hud/air` sprites at `y = H − 49`
  (CAH-SHOW-001, CAH-POS-001, CAH-POS-002, CAH-MAP-001).
- **CAH-EXP-02 (air = 270 underwater):** Force `air = 270` with eyes in water. Expect 9 full bubbles
  and bubble 10 blank (CAH-MAP-001).
- **CAH-EXP-03 (bubble pop burst, air = 272 and 271):** Force `air = 272` then `271` with eyes in
  water. Expect `minecraft:hud/air_bursting` on bubble 10 and one `minecraft:ui.hud.bubble_pop` at
  volume `0.5` and pitch `1.0` (CAH-MAP-001, CAH-FX-002).
- **CAH-EXP-04 (air = 150 underwater):** Force `air = 150` with eyes in water. Expect 5 full
  bubbles, bubble 6 blank, and 4 empty bubbles (CAH-MAP-001).
- **CAH-EXP-05 (air = 30 underwater):** Force `air = 30` with eyes in water. Expect 1 full bubble,
  bubble 2 blank, and 8 empty bubbles (CAH-MAP-001).
- **CAH-EXP-06 (air = 0 and −10 underwater):** Force `air = 0` and `air = −10` with eyes in water.
  Expect 10 `minecraft:hud/air_empty` sprites wobbling by 0 or 1 GUI unit on even client ticks
  (CAH-MAP-001, CAH-FX-001).
- **CAH-EXP-07 (air refilling out of water):** Surface with `air = 150`. Expect bubbles visible
  above the food bar until `air = 300`, with no bursting sprite and no pop sound (CAH-SHOW-001,
  CAH-MAP-001, CAH-FX-002).
- **CAH-EXP-08 (mount health overlap):** Ride a horse with 30 max health (`V = 15`, `rows = 2`)
  and a horse with 20 max health (`V = 10`, `rows = 1`) underwater. Expect `y = H − 59` and
  `y = H − 49`, respectively (CAH-POS-002).
- **CAH-EXP-09 (F1 hidden HUD):** Press F1 while underwater with `air = 150`. Expect no air
  bubbles drawn (CAH-SHOW-001).

---

## 7. Unresolved

None.
