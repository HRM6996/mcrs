# Entity fluid interaction, water physics and bubble columns: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how entities detect fluids, how fluid surfaces and currents act on entities,
how living entities move and jump in water and lava, how bubble columns push entities, and when a
player enters or leaves the swim state. It resolves `environment-damage.md` U1, the fluid scope of
`entity-physics.md` section 12, and unifies the surface height and `in_water` rules with
`client-fog.md` CFOG-TYPE-001 and `client-entities.md` CENTS-FLAG-002.

## 0. Conventions

### 0.1 Terms

- **Server**, **client**, **tick**, **entity**, **living entity**, **box**, **position**,
  **velocity** (`v`), **eye height**, **eye position**, **f32**, **f64**: as `entity-physics.md`,
  section 0.1, defines them.
- **Fluid cell**: a block position whose fluid state is non-empty.
- **Fluid surface height** `H`: the height of a fluid within its block cell in `[0, 1]`
  (FLD-SURF-001).
- **Camera surface height** `H_cam`: the surface height used by eye-in-fluid and camera-medium
  tests (FLD-SURF-002).
- **Fluid interaction box**: the shrunk bounding box tested against fluids (FLD-DET-001).
- **Affected by fluids**: true for each entity except a player with the flying ability on.
- **Pushed by fluid**: true for each entity except a player with the flying ability on.
- **Water fluid**, **lava fluid**: the registered fluids `minecraft:water` and `minecraft:lava`
  (and their tags `minecraft:water` and `minecraft:lava`).

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents".

The observer of each rule is a player in normal play (movement, position, air supply, fog, camera,
and third-person model) or the vanilla client (client-predicted movement and pose). Rules upgraded
after the 2026-12-20 live vanilla 26.4 `McProxy` run note their verified scope; the remaining
rules carry `source_suggested`.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `FLD-SURF` | fluid surface heights |
| `FLD-DET` | fluid interaction box, `in_water` and fluid height |
| `FLD-EYE` | `eyes_in_water` and `eyes_in_fluid` |
| `FLD-CUR` | fluid flow vectors and current impulses |
| `FLD-PHY` | water and lava drag, gravity, swimming pitch, jump and step-out |
| `FLD-BBL` | bubble column lift, drag, fall reset and air refill |
| `FLD-SWM` | swimming state entry and exit |
| `FLD-EXP` | experiments against vanilla 26.4 |

### 0.4 Fluid constants

| Fluid | `drag` | `fall_distance_multiplier` | `flow_scale` | Tags |
|-------|--------|----------------------------|--------------|------|
| `minecraft:water` | `0.8F` | `0.0F` | `0.014` | `minecraft:water`, `minecraft:swimmable`, `minecraft:entity_floatable` |
| `minecraft:lava` | `0.5F` | `0.5F` | `0.007` (`fast_lava`) / `0.007 / 3` (normal) | `minecraft:lava` |

The dimension environment attribute `fast_lava` selects the lava flow scale. The normal lava flow
scale as `f64` is `0.0023333333333333335`.

---

## 1. Fluid surface heights

### FLD-SURF-001: Entity and physics surface height

- **Observer:** a player or the vanilla client (movement, fluid height, jump threshold, currents).
- **Inputs:** a fluid cell at block position `p`; the fluid state `s` at `p`; the block above
  `p + (0, 1, 0)`.
- **Behavior:**
  1. If the fluid state at `p + (0, 1, 0)` holds the same fluid type as `s`, then `H = 1.0F`.
  2. Else `H = amount / 9.0F`, where `amount` is the integer fluid level in `[1, 8]` (a source
     block has `amount = 8`, giving `H = 8 / 9 ≈ 0.8888889F`).
- **Postconditions:**
  - The top of the fluid in world coordinates is `p.y + H`.
  - A fluid cell's collision-free box for movement intersection (FLD-PHY-001) spans
    `[p.x, p.x + 1] × [p.y, p.y + H] × [p.z, p.z + 1]`.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-SURF-002: Camera and eye surface height

- **Observer:** a player (fog, drowning, air bubbles HUD, swim entry).
- **Inputs:** a fluid cell at block position `p`; the fluid state `s` at `p`; the block above
  `p + (0, 1, 0)`.
- **Behavior:**
  1. If `s` is a source fluid and the bottom face (`DOWN`) of the block state at `p + (0, 1, 0)` is
     sturdy, then `H_cam = 1.0F`.
  2. Else `H_cam = H` (FLD-SURF-001).
- **Postconditions:**
  - This formula agrees identically with `client-fog.md` CFOG-TYPE-001 step 5.
  - Under a solid ceiling block above a 1-deep water source, `H_cam = 1.0F` even with no water
    above it, while `H = 8 / 9` for entity body height and jumping.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

---

## 2. Fluid detection and `in_water`

### FLD-DET-001: Fluid interaction box and cell scan

- **Observer:** a player or the vanilla client.
- **Inputs:** the entity's bounding box `B`; the entity's vehicle (if any); the loaded chunks.
- **Behavior:**
  1. Shrink `B` by `0.001` on every face (minimum edges increase by `0.001`, maximum edges decrease
     by `0.001`) to form the fluid interaction box `box`. If the entity rides a vehicle that alters
     its passenger fluid box, apply that modification.
  2. Compute integer cell bounds `x0 = floor(box.minX)`, `y0 = floor(box.minY)`,
     `z0 = floor(box.minZ)`, `x1 = ceil(box.maxX) − 1`, `y1 = ceil(box.maxY) − 1`,
     `z1 = ceil(box.maxZ) − 1`.
  3. Require every full chunk covering `[x0 − 1, x1 + 1] × [z0 − 1, z1 + 1]` to be loaded and at
     least one covered chunk section spanning `[y0, y1]` to contain a fluid. If not, report no
     fluid contact and stop.
  4. Reset each fluid tracker from the previous tick (marking it previously in fluid if it had
     `height > 0` or `eyes_inside`). Trackers that had neither are discarded.
  5. Scan every block cell `(x, y, z)` in `[x0..x1] × [y0..y1] × [z0..z1]`:
     - Skip empty fluid states.
     - Let `fluid_bottom = y` and `fluid_top = y + H` (FLD-SURF-001).
     - Skip the cell if `fluid_top < box.minY`.
     - Update the tracker for this fluid type with this cell position and
       `tracker.height = max(tracker.height, fluid_top − B.minY)`.
     - Update the eye-in-fluid test (FLD-EYE-001) and current accumulator (FLD-CUR-001).
- **Postconditions:**
  - Notice `fluid_top` is compared against the shrunk `box.minY` (`>=`), while `tracker.height` is
    measured from the unshrunk `B.minY`.
  - Entering a fluid that was not tracked as in-fluid on the previous tick fires the fluid-enter
    event (water splash) after the first tick.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-DET-002: `in_water`, `in_lava`, `in_fluid` and fluid height

- **Observer:** a player or the vanilla client (also resolves `CENTS-FLAG-002` and `POSE-REN-003`).
- **Inputs:** the fluid trackers populated by FLD-DET-001.
- **Behavior:**
  1. `fluid_height(tag)` is the maximum `tracker.height` across all trackers matching `tag`, or
     `0.0` if none match.
  2. `in_fluid(tag)` (and `in_fluid(id)`) is true when at least one matching tracker has
     `tracker.height > 0.0`.
  3. `in_water` is `in_fluid(minecraft:water)`. `in_lava` is `in_fluid(minecraft:lava)`.
     `in_swimmable_liquid` is `in_fluid(minecraft:swimmable)`.
  4. `in_any_liquid` is true when at least one tracker has `tracker.height > 0.0`.
  5. `in_shallow_water` is `in_water && !eyes_in_water`.
- **Postconditions:**
  - `CENTS-FLAG-002` on the client uses this exact `in_water` result.
  - Because `box.minY = B.minY + 0.001`, passing `fluid_top >= box.minY` guarantees
    `tracker.height >= 0.001 > 0.0` for any cell that contributes.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

---

## 3. Canonical `eyes_in_water` check

### FLD-EYE-001: Entity eyes in fluid

- **Observer:** a player or the vanilla client (drowning, air bubbles HUD, swim entry,
  `dismounts_underwater`, water vision, turtle helmet).
- **Inputs:** the entity's block position X and Z (`eye_block_x = floor(entity.x)`,
  `eye_block_z = floor(entity.z)`); the entity's eye height `e`; `eye_y = entity.y + e`; the fluid
  cells visited by FLD-DET-001.
- **Behavior:**
  1. For each fluid cell `(x, y, z)` that passed FLD-DET-001 step 5, check:
     - `x == eye_block_x` and `z == eye_block_z`;
     - `eye_y >= y`;
     - `eye_y <= y + H_cam` (FLD-SURF-002).
  2. If all three hold, set `tracker.eyes_inside = true` for that cell's fluid type.
  3. `eyes_in_fluid(tag)` (and `eyes_in_fluid(id)`) is true when at least one matching tracker has
     `tracker.eyes_inside == true`.
  4. `eyes_in_water` is `eyes_in_fluid(minecraft:water)`.
- **Postconditions:**
  - This version has **no** `−0.11111111` vertical eye offset. The exact `eye_y` value is compared
    inclusively against `[y, y + H_cam]`.
  - Contrast with camera fog (`client-fog.md` CFOG-TYPE-001 step 1): camera fog tests the camera
    position cell with a strict inequality (`camera.y < y + H_cam`), whereas entity
    `eyes_in_water` tests the entity's block column `(eye_block_x, eye_block_z)` with an inclusive
    inequality (`eye_y <= y + H_cam`).
  - `ENV-AIR-002`, `ENV-AIR-007`, `CAH-SHOW-001`, `CAH-MAP-001`, and `FLD-SWM-001` all read this
    canonical result.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

---

## 4. Fluid flow and currents

### FLD-CUR-001: Flow vector and current impulse

- **Observer:** a player or the vanilla client standing in flowing water or lava.
- **Inputs:** each fluid cell visited by FLD-DET-001; whether the entity is pushed by fluid.
- **Behavior:**
  1. Skip current accumulation and impulse application when `pushed_by_fluid` is false.
  2. For each visited cell with flow vector `flow` (summed across horizontal neighbors using own
     height differences, plus `(0, −6, 0)` after horizontal normalization for falling fluid adjacent
     to a solid face, then normalized):
     - Update `current.height = max(current.height, tracker.height)`.
     - If `current.height < 0.4`, scale `flow` by `current.height`.
     - Add `flow` to `current.accumulated` and increment `current.count`.
  3. After scanning all cells, for each fluid tracker with `current.count > 0` and
     `|current.accumulated|² >= 1.0E-5F`:
     - For a player: `dir = current.accumulated / current.count`.
     - For any other entity: `dir = normalize(current.accumulated)`.
     - Add `dir · flow_scale` (section 0.4) to `total_impulse`.
  4. Let `vx' = v.x + total_impulse.x` and `vz' = v.z + total_impulse.z`. If
     `vx'² + vz'² < 9.0E-6` (`0.003²`) and `1.0E-5F < |total_impulse| < 0.0045000000000000005`,
     normalize `total_impulse` and scale it to `0.0045000000000000005`.
  5. Add `total_impulse` to the entity velocity `v`.
- **Postconditions:**
  - Water pushes entities with scale `0.014`. Lava pushes with scale `0.007` (`fast_lava`) or
    `0.0023333333333333335` (normal).
  - A flying player receives no current impulse.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

---

## 5. Water, lava and swimming movement physics

### FLD-PHY-001: Fall-distance multiplier in fluids

- **Observer:** a player or entity falling into water or lava.
- **Inputs:** the fluid trackers updated during movement and tick.
- **Behavior:**
  1. During movement, each fluid cell whose box (FLD-SURF-001) intersects the swept entity path
     marks its fluid type as `touched_while_moving`.
  2. Compute the fall multiplier starting at `1.0F`:
     - If any tracker has `touched_while_moving` true and `fall_distance_multiplier == 0.0F`
       (water), the multiplier is `0.0F` immediately.
     - Else, for each tracker with `height > 0.0`, take the minimum with that fluid's
       `fall_distance_multiplier` (`0.5F` for lava).
  3. Multiply `fall_distance` by this multiplier (`entity-physics.md`, section 8).
- **Postconditions:**
  - Touching water anywhere during a fall resets `fall_distance` to `0`.
  - Being inside lava halves `fall_distance` each tick.

Provenance: `source_suggested_black_box_confirmed` for water resetting fall distance to zero (`health_after = 20.0` from ~21.5-block drop, live 26.4 proxy run 2026-12-20); `source_suggested` for lava `0.5F` multiplier. Kind: client agreement. Confidence: medium.

### FLD-PHY-002: Water travel, drag, `water_movement_efficiency` and `dolphins_grace`

- **Observer:** a player or living entity moving in water.
- **Inputs:** movement input vector `input`; effective gravity `g`; `is_falling = (v.y <= 0.0)`;
  `old_y = entity.y`; `on_ground`; `is_sprinting`; attribute `water_movement_efficiency` (`wme`);
  effect `dolphins_grace`.
- **Behavior:** when `in_any_liquid`, `affected_by_fluids`, cannot stand on the fluid, and
  `in_water` is true:
  1. `slow_down = 0.9F` if `is_sprinting`, else `0.8F`.
  2. `speed = 0.02F`.
  3. Let `ww = wme` if `on_ground`, else `wme · 0.5F`.
  4. If `ww > 0.0F`:
     - `slow_down += (0.54600006F − slow_down) · ww`.
     - `speed += (entity_speed − speed) · ww`.
  5. If the entity has `dolphins_grace`, set `slow_down = 0.96F`.
  6. Apply relative movement acceleration `speed` from `input`, then move by `v`.
  7. If horizontally colliding and climbable, set `v.y = 0.2`.
  8. Multiply `v` by `(slow_down, 0.8F, slow_down)`.
  9. Apply fluid falling gravity adjustment (FLD-PHY-004) with `g` and `is_falling`.
  10. Run step-out auto-lift (FLD-PHY-005) with `old_y`.
- **Postconditions:**
  - `water_movement_efficiency` (Depth Strider) blends water drag toward ground friction `0.54600006F`
    and acceleration toward walking speed, halved when off the ground.
  - `dolphins_grace` overrides horizontal drag to `0.96F`.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-PHY-003: Lava travel

- **Observer:** a player or living entity moving in lava.
- **Inputs:** `input`; `g`; `is_falling`; `old_y`.
- **Behavior:** when traveling in fluid and `in_water` is false:
  1. Apply relative movement acceleration `0.02F` from `input`, then move by `v`.
  2. If `fluid_height(minecraft:lava) > fluid_jump_threshold` (FLD-PHY-006):
     - Multiply `v` by `(0.5F, 0.5F, 0.5F)`.
  3. Else:
     - Multiply `v` by `(0.5F, 0.8F, 0.5F)`.
     - Apply fluid falling gravity adjustment (FLD-PHY-004) with `g` and `is_falling`.
  4. If `g != 0.0`, add `(0, −g / 4.0, 0)` to `v`.
  5. Run step-out auto-lift (FLD-PHY-005) with `old_y`.
- **Postconditions:**
  - Lava applies `0.5` drag in deep lava and `0.5` horizontal / `0.8` vertical drag in shallow lava.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-PHY-004: Fluid falling gravity adjustment

- **Observer:** a player or living entity sinking in water or shallow lava.
- **Inputs:** effective gravity `g`; `is_falling`; current velocity `v`; `is_sprinting`.
- **Behavior:**
  1. If `g == 0.0` or `is_sprinting` is true, leave `v` unchanged.
  2. Else:
     - If `is_falling` and `|v.y − 0.005| >= 0.003` and `|v.y − g / 16.0| < 0.003`, set
       `v.y = −0.003`.
     - Else set `v.y = v.y − g / 16.0`.
- **Postconditions:**
  - Sprinting in water cancels the sinking gravity term so the player stays level when looking
    horizontally.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-PHY-005: Step-out-of-water auto-lift

- **Observer:** a player swimming or jumping against a ledge at a water or lava edge.
- **Inputs:** `old_y`; current velocity `v`; `horizontal_collision`; `is_jumping`, `is_swimming`,
  or `has_controlling_passenger`.
- **Behavior:** if any of `is_jumping`, `is_swimming`, or `has_controlling_passenger` is true, and
  `horizontal_collision` is true, and the entity bounding box shifted by
  `(v.x, v.y + 0.6F − entity.y + old_y, v.z)` has no collision, set `v.y = 0.3F`.
- **Postconditions:**
  - Pressing into a 1-block bank while jumping or swimming launches the entity cleanly out of the
    fluid with upward velocity `0.3F`.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-PHY-006: Jump in fluid, sink in water, and ridden buoyancy

- **Observer:** a player holding jump or sneak in water, or riding a horse in water.
- **Inputs:** `is_jumping`; `is_sneaking` (local player); `on_ground`; `eye_height`;
  `affected_by_fluids`.
- **Behavior:**
  1. `fluid_jump_threshold = 0.0` when `eye_height < 0.4`, else `0.4`.
  2. In the jump step, when `is_jumping` and `affected_by_fluids`:
     - Let `threshold = fluid_jump_threshold` if `on_ground`, else `0.0`.
     - If any fluid tracker has `tracker.height > threshold`, add `+0.04F` to `v.y` (instead of a
       ground jump).
  3. For a local player, when `in_water`, `shift` is held, and `affected_by_fluids`, add `−0.04F`
     to `v.y`.
  4. When a living entity is ridden, its type is in entity type tag `can_float_while_ridden`, and
     `fluid_height(minecraft:entity_floatable) > fluid_jump_threshold`, add `+0.04F` to `v.y` after
     fluid travel.
- **Postconditions:**
  - A player holding jump at the surface bobs upward by `+0.04F` per tick whenever fluid height
    exceeds `0.4` on ground (or `0.0` while airborne).
  - Holding shift in water sinks by `−0.04F` per tick.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-PHY-007: 3D swimming pitch steering and flying-in-fluid damping

- **Observer:** a player looking up or down while swimming.
- **Inputs:** `is_swimming`; unit look vector `look`; `is_jumping`; fluid state at
  `(floor(x), floor(y + 1.0 − 0.1), floor(z))`; flying ability.
- **Behavior:**
  1. For a non-passenger player with `is_swimming` true:
     - Let `multiplier = 0.085` when `look.y < −0.2`, else `0.06`.
     - If `look.y <= 0.0`, or `is_jumping` is true, or the fluid state at
       `(floor(x), floor(y + 0.9), floor(z))` is non-empty, add
       `(0, (look.y − v.y) · multiplier, 0)` to `v`.
  2. For a player with the flying ability on, save `orig_vy = v.y` before the fluid/air travel
     call and restore `v.y = orig_vy · 0.6` after it.
- **Postconditions:**
  - Looking down (`look.y < −0.2`) steers downward faster (`0.085`) than looking gently down or
    up (`0.06`).
  - Near the surface, looking up without jumping stops adding upward velocity once the cell at
    `y + 0.9` is dry.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

---

## 6. Bubble columns and swimming state

### FLD-BBL-001: Bubble column vertical motion, fall reset and air refill

- **Observer:** a player inside or just above a soul sand or magma block bubble column.
- **Inputs:** a `bubble_column` block cell at `p` with property `drag` (`true` for whirlpool /
  `enables_bubble_column_drag_down` such as `magma_block`, `false` for upward /
  `enables_bubble_column_push_up` such as `soul_sand`); whether the inside check is precise
  (deflated box overlaps `p` or entity moved far).
- **Behavior:**
  1. A `bubble_column` block has fluid state `minecraft:water` (source), so it gives `in_water`
     and `eyes_in_water`.
  2. When the inside check is precise, let `nothing_above` be true when the block at `p + (0, 1, 0)`
     has an empty collision shape and no fluid.
  3. If `nothing_above` is true (above column):
     - If `drag == true`: `v.y = max(−0.9, v.y − 0.03)`.
     - If `drag == false`: `v.y = min(1.8, v.y + 0.1)`.
  4. If `nothing_above` is false (inside column):
     - If `drag == true`: `v.y = max(−0.3, v.y − 0.03)`.
     - If `drag == false`: `v.y = min(0.7, v.y + 0.06)`.
     - Reset `fall_distance` to `0`.
  5. When the block at `(floor(x), floor(eye_y), floor(z))` is `bubble_column`, ENV-AIR-002 takes
     the air refill branch (`+4` air per tick up to maximum) and skips drowning and
     `dismounts_underwater`.
- **Postconditions:**
  - Soul sand columns launch entities upward at up to `0.7` inside and `1.8` at the top.
  - Magma columns pull entities downward at up to `−0.3` inside and `−0.9` at the top.
  - Standing with eyes inside either column refills air supply instead of drowning.

Provenance: `source_suggested`. Kind: client agreement. Confidence: medium.

### FLD-SWM-001: Swimming state entry and exit

- **Observer:** a player and each viewer (`player-pose.md`, POSE-SRV-003).
- **Inputs:** current swim state; sprint state; `in_swimmable_liquid` (FLD-DET-002);
  `eyes_in_fluid(minecraft:swimmable)` (FLD-EYE-001); passenger state; fluid at the entity's
  block position; player flying and spectator states.
- **Behavior:**
  1. For a player with flying on, the swim state is set to false.
  2. Otherwise, in the base tick (after FLD-DET-001):
     - If the swim state is currently on, keep it on when all are true: sprint state is on,
       `in_swimmable_liquid` is true, and not a passenger.
     - If the swim state is currently off, turn it on when all are true: sprint state is on,
       `eyes_in_fluid(minecraft:swimmable)` is true, not a passenger, and the fluid at the entity's
       block position has tag `minecraft:swimmable`.
     - Else set the swim state to off.
  3. On a player, the effective `is_swimming` query also requires `!flying && !spectator`.
- **Postconditions:**
  - Matches `player-pose.md` POSE-SRV-003 (confirmed on the server) and specifies the exact fluid
    predicates that drive it on both server and client.

Provenance: `source_suggested_black_box_confirmed` for sprint-swim entry/exit flag `0x10` and pose `3` (`0x08 -> 0x18/pose=3 -> 0x10 -> 0x00/pose=0`, live 26.4 proxy run 2026-12-20); `source_suggested` for flying/passenger/spectator edges. Kind: client agreement. Confidence: medium.

---

## 7. Experiments

FLD-EXP-09 (water fall-distance reset) and the FLD-SWM-001 sprint-swim pose transition ran against
vanilla 26.4 on 2026-12-20. FLD-EXP-01 through FLD-EXP-08 remain to be run cleanly (the initial
ceiling/open eye-height shots spawned inside stone and were displaced by collision):

- **FLD-EXP-01 (surface height under sturdy ceiling vs open top):** Build a 1-deep water source
  column with stone above it and another open to air. Test eye position at `y + 0.90` and
  `y + 0.95`. Expect `eyes_in_water` true under stone and false in open air (FLD-SURF-001,
  FLD-SURF-002, FLD-EYE-001).
- **FLD-EXP-02 (no −0.11111111 eye offset):** Place the player in 1-deep open water with `eye_y`
  at `y + 8/9` (`0.8888...`) and at `y + 0.90`. Verify drowning/air bubbles toggle directly at
  `8/9`, with no `0.11111111` downward shift (FLD-EYE-001).
- **FLD-EXP-03 (in_water shrunk box):** Stand on the edge of a water block within `0.001` blocks.
  Verify `in_water` and water splash do not trigger until the `0.001`-shrunk box overlaps the cell
  below `fluid_top` (FLD-DET-001, FLD-DET-002).
- **FLD-EXP-04 (water drag, depth strider, dolphin's grace):** Measure terminal horizontal speed in
  still water walking, sprinting, with Depth Strider III (`wme = 1.0`), and with `dolphins_grace`
  (FLD-PHY-002).
- **FLD-EXP-05 (3D swimming pitch steering and surface clamp):** Sprint-swim underwater looking at
  pitch `+45°` (down) and `−45°` (up). Measure vertical acceleration and confirm looking up stops
  lifting at the surface without jump (FLD-PHY-007, FLD-SWM-001).
- **FLD-EXP-06 (jump in water and step-out auto-lift):** Hold jump in water against a 1-block bank
  and verify `+0.04F` lift and `0.3F` step-out impulse (FLD-PHY-005, FLD-PHY-006).
- **FLD-EXP-07 (flowing water current):** Drop a player and a non-player mob into a flowing water
  channel. Confirm push direction and scale (`0.014`) match FLD-CUR-001.
- **FLD-EXP-08 (bubble column lift, drag and air refill):** Submerge in a soul sand column and a
  magma block column. Confirm velocity clamps (`0.7`/`1.8` and `−0.3`/`−0.9`), fall distance reset,
  and `+4` air refill per tick (FLD-BBL-001).
- **FLD-EXP-09 (fall distance reset in water):** Drop from ~21.5 blocks (`y = −38.0` into water at
  `y = −59.5`) or deeper into 1-deep water. Confirm zero fall damage (FLD-PHY-001).

---

## 8. Unresolved

None.
