# Experience bar, level number and experience orb visuals in the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how the vanilla client draws the experience bar, the level number and each
`experience_orb` entity. It states the layout, the sprites, the color formulas, the visibility
conditions and the priority in the contextual bar slot. It states how the client handles the
`set_experience` packet (`experience.md`, XP-NET-001) across a session. Server-side experience
rules stay in `experience.md`. The document does not prescribe an architecture.

## 0. Conventions

### 0.1 Terms

- **Local player**, **frame**, **tick**: as `client-camera.md`, section 0.1, defines them. A tick
  of the client is a **client tick**.
- **HUD**, **HUD game mode**: as `client-hotbar.md`, section 0.1, defines them.
- **In a world**, **screen**: as `client-widget.md`, section 0.1, defines them.
- **GUI unit**, **W**, **H**: as `client-chat.md`, section 0.1, defines them. The origin is the top
  left corner of the GUI. `y` increases down.
- **GUI sprite**: as `client-gui-sprite.md`, section 0.1, defines it. The sprites of this document
  use the scaling `stretch`.
- **Hidden HUD**: as `client-health-hud.md`, section 0.1, defines it. The key F1 turns it on and
  off.
- **Level loading screen**: as `client-title-screen.md`, section 0.1, defines it.
- **Contextual bar**: the single bar of 182 × 5 GUI units above the hotbar. In one frame, it shows
  one of four states: empty, experience bar, locator bar or vehicle jump bar (CXH-SHOW-002).
- **Experience bar**: the contextual bar state that shows the progress toward the next level.
- **Locator bar**: the contextual bar state that shows player waypoints.
- **Vehicle jump bar**: the contextual bar state that shows the jump charge of a rideable vehicle.
- **Level**, **progress**, **total**: the three experience values that the client stores from
  `set_experience` (`experience.md`, XP-STA-001, XP-NET-001).
- **Points for a level**: as `experience.md`, XP-LVL-001, defines it.
- **Display timer**: a client counter on the local player that remembers the client tick of the
  last progress change (CXH-SHOW-002).
- **Orb**: an entity of the type `minecraft:experience_orb` (numeric id 50).
- **Orb value**: the integer carried in entity data index 8 of an orb (`experience.md`, XP-NET-003).
- **Icon tier**: an integer from 0 to 10 that selects one cell of the orb texture (CXH-ORB-001).
- **Partial tick**: the fraction of the current client tick between 0.0 and 1.0 in a frame.
- **Light-probe position**: the world position at which an entity samples block light and sky light.
- **Billboard**: a flat quad that turns to match the orientation of the active camera.

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents".

The observer of each rule in sections 1, 2, 3 and 5 is a player in normal play who sees the HUD at
a known GUI scale or sees an orb in the world. The observer of section 4 is a player in normal play
who receives `set_experience` packets from a server.

The packet id of `set_experience` is confirmed in `assets/mcrs/reports/packets.json`. The entity
type id of `experience_orb` is confirmed in `assets/mcrs/reports/registries.json`. The sprite paths,
texture paths, image sizes and the translation key `gui.experience.level` are confirmed in the
client jar. Each rule that comes from the reference without a black-box run keeps the label
`source_suggested` and links to a verification experiment in section 8.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CXH-BAR` | experience bar layout, sprites and fill width |
| `CXH-LVL` | level number text, color, outline and position |
| `CXH-SHOW` | visibility rules and contextual bar slot priority |
| `CXH-NET` | client handling of `set_experience` and session transitions |
| `CXH-ORB` | `experience_orb` texture, icon tier, color, geometry and light |
| `CXH-EXP` | verification experiments (mostly run on vanilla 26.4, 2026-12-20) |
| `CXH-DEV` | intentional deviations from the reference |

### 0.4 Scope

In scope:

- the experience bar layout, sprites and fill width formula;
- the experience level number format, colors, outline, position and draw order;
- the visibility conditions and contextual bar slot priority;
- client handling of `set_experience`, initial values and session boundaries;
- client visual rendering of `experience_orb` entities.

Out of scope:

- Server-side experience storage, level formulas, orb physics, merges, pickups, death drops and
  persistence (`docs/spec/experience.md`).
- Enchanting table UI and spending levels.
- Locator bar waypoint rendering rules (only its slot priority relative to the experience bar is
  in scope).
- Sound playback (`entity.experience_orb.pickup` and level-up sound).

### 0.5 Constants

| Value | Data | Rule |
|-------|------|------|
| Contextual bar size | 182 × 5 GUI units | CXH-BAR-001 |
| Bottom margin below contextual bar | 24 GUI units | CXH-BAR-001 |
| Left edge of contextual bar | `floor((W − 182) / 2)` | CXH-BAR-001 |
| Top edge of contextual bar | `H − 29` (`H − 24 − 5`) | CXH-BAR-001 |
| Fill width scale factor | `183.0` (clamped to `0..=182`) | CXH-BAR-003 |
| Level text top edge | `H − 35` (`H − 24 − 9 − 2`) | CXH-LVL-002 |
| Level text fill color | `#FF80FF20` (ARGB) | CXH-LVL-001 |
| Level text outline color | `#FF000000` (ARGB, 4 directions, 1 GUI unit) | CXH-LVL-001 |
| Experience bar priority window | 100 client ticks | CXH-SHOW-002 |
| Orb texture size and grid | 64 × 64 px, 4 × 4 cells of 16 × 16 px | CXH-ORB-001 |
| Orb color alpha | `128` (out of `255`) | CXH-ORB-002 |
| Orb world vertical offset | `+0.1` blocks | CXH-ORB-003 |
| Orb quad scale | `0.3` on X, Y and Z | CXH-ORB-003 |
| Orb block light bonus | `+7`, clamped to `0..=15` | CXH-ORB-003 |
| Orb shadow radius and strength | `0.15` blocks, `0.75` | CXH-ORB-003 |

### 0.6 Artefacts cited

- `assets/mcrs/reports/packets.json`: play clientbound packet `minecraft:set_experience` (id 106).
- `assets/mcrs/reports/registries.json`: entity type `minecraft:experience_orb` (id 50).
- Client jar sprites (182 × 5 px, scaling `stretch`):
  - `assets/minecraft/textures/gui/sprites/hud/experience_bar_background.png`
  - `assets/minecraft/textures/gui/sprites/hud/experience_bar_progress.png`
- Client jar entity texture (64 × 64 px):
  - `assets/minecraft/textures/entity/experience/experience_orb.png`
- Client jar language file `assets/minecraft/lang/en_us.json`: key `gui.experience.level` (`"%s"`).
- Related specifications: `experience.md` (XP-STA-001, XP-LVL-001, XP-NET-001, XP-NET-003,
  XP-NET-004, XP-DRP-006), `client-health-hud.md` (CHH-POS-001, CHH-FOOD-002), `client-hotbar.md`
  (CHB-HUD-003).

---

## 1. The experience bar

### CXH-BAR-001: Position, dimensions and sprites

- **Observer:** a player in normal play who views the HUD at a known GUI scale.
- **Inputs:** GUI dimensions `W` and `H`; the local player `level`.
- **Behavior:**
  1. When the active contextual bar is the experience bar (CXH-SHOW-002) and points for a level
     (`experience.md`, XP-LVL-001) is more than 0, the HUD draws the bar at:
     - left edge `x = floor((W − 182) / 2)`;
     - top edge `y = H − 24 − 5 = H − 29`;
     - size 182 × 5 GUI units.
  2. First, the HUD draws the GUI sprite `minecraft:hud/experience_bar_background` over the full
     182 × 5 GUI units.
  3. Next, if the fill width `w` (CXH-BAR-003) is more than 0, the HUD draws the left slice
     `(0, 0)` to `(w, 5)` of the GUI sprite `minecraft:hud/experience_bar_progress` at `(x, y)`
     with size `w × 5` GUI units.
- **Postconditions:**
  - The HUD does not stretch the filled segment horizontally; it clips the progress sprite from the
    left edge.
  - Both sprites are 182 × 5 px and use the scaling `stretch` with no extra metadata file.
  - When `w = 0`, the HUD draws only the background sprite.
  - For any `level >= 0`, points for a level is at least 7, so the bar draws.

Provenance: `source_suggested_black_box_confirmed` (client jar sprites 182 × 5 px and live 26.4 run at GUI scale 2, 1280×720, 2026-12-20: bar spans `x = 229..411`, `y = 331..336`). Kind: layout. Confidence: high.

### CXH-BAR-002: Vertical relationship to hotbar and status rows

- **Observer:** a player in normal play who views the HUD at a known GUI scale.
- **Inputs:** GUI dimensions `W` and `H`; the heart row count `R` and row height `Y` from
  `client-health-hud.md`, CHH-CNT-002.
- **Behavior:** the experience bar aligns with the other lower HUD elements as follows:
  - Hotbar: left `floor(W / 2) − 91`, top `H − 22`, height 22 GUI units (bottom at `H`).
  - Experience bar: left `floor((W − 182) / 2)`, top `H − 29`, height 5 GUI units (bottom at
    `H − 24`), which is 2 GUI units above the top of the hotbar.
  - Health row 0 and food bar (`client-health-hud.md`, CHH-POS-001, CHH-FOOD-002): top `H − 39`,
    height 9 GUI units (bottom at `H − 30`), which is 1 GUI unit above the top of the experience
    bar.
  - Armor row (when drawn): top `H − 39 − (R − 1) · Y − 10`, which sits one row above the top row
    of hearts.
- **Postconditions:**
  - For both even and odd integer values of `W`, `floor((W − 182) / 2)` equals
    `floor(W / 2) − 91`. Thus the left and right edges of the experience bar match the hotbar edges
    exactly.
  - Example: for `W = 480` and `H = 270`, the hotbar starts at `(149, 248)`, the experience bar
    starts at `(149, 241)` and ends at `y = 246`, and health row 0 starts at `(149, 231)`.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run at GUI scale 2, 1280×720, 2026-12-20). Kind: layout. Confidence: high.

### CXH-BAR-003: Progress fill width formula

- **Observer:** a player in normal play who views the experience bar at known `progress` values.
- **Inputs:** the `f32` value `progress` of the local player (CXH-NET-001).
- **Behavior:** the client computes the integer fill width `w` in GUI units as follows:
  1. If `progress` is `NaN` or less than or equal to `0.0`, set `w = 0`.
  2. If `progress` is positive infinity or greater than or equal to `1.0`, set `w = 182`.
  3. Otherwise, compute `raw = trunc(progress * 183.0)` in `f32` arithmetic and clamp `raw` to
     `0..=182`.
- **Postconditions:**
  - `progress = 0.0` gives `w = 0`.
  - `progress = 1.0 / 7.0` (one point at level 0) gives `trunc(26.142857) = 26`.
  - `progress = 6.0 / 7.0` (six points at level 0) gives `trunc(156.85715) = 156`.
  - `progress = 111.0 / 112.0` (111 points at level 30) gives `trunc(181.36607) = 181`.
  - `progress >= 182.0 / 183.0` gives `w = 182` (full bar).
  - The fill never extends beyond the 182-GUI-unit background sprite (CXH-DEV-001).

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run at GUI scale 2, 2026-12-20: exact filled GUI-unit columns vs `0.0` measured `0`, `26` for `1/7`, `156` for `6/7`, `182` for `182/183`, and `182` plus 1-unit overflow at `gx=182` for `1.0`); `design` for the `0..=182` clamp and `NaN`/infinite guards (CXH-DEV-001). Kind: layout (with deviation CXH-DEV-001). Confidence: high.

---

## 2. The level number

### CXH-LVL-001: Text format, color and outline

- **Observer:** a player in normal play who has `level > 0` in survival or adventure mode.
- **Inputs:** the integer `level` of the local player.
- **Behavior:**
  1. The client formats `level` through the translation key `gui.experience.level` (default English
     pattern `"%s"`).
  2. The client draws the text with no drop shadow in five passes:
     - four outline passes at offsets `(+1, 0)`, `(−1, 0)`, `(0, +1)` and `(0, −1)` GUI units in
       opaque black `#FF000000` (ARGB);
     - one foreground pass at offset `(0, 0)` in bright green `#FF80FF20` (ARGB).
- **Postconditions:**
  - No diagonal outline pass is drawn at `(±1, ±1)`.
  - The foreground pass draws after all four outline passes.

Provenance: `source_suggested_black_box_confirmed` (client jar `assets/minecraft/lang/en_us.json` and live 26.4 run at GUI scale 2, 2026-12-20: `#FF80FF20` glyph with 4-direction `#FF000000` outline). Kind: layout. Confidence: high.

### CXH-LVL-002: Position, center alignment, draw order and hide condition

- **Observer:** a player in normal play who has experience levels or changes contextual bars.
- **Inputs:** GUI dimensions `W` and `H`; the rendered width `tw` of the level text in GUI units;
  the `level` of the local player.
- **Behavior:**
  1. When `level <= 0`, the HUD does not draw the level number.
  2. When the HUD game mode is survival or adventure and `level > 0` (CXH-SHOW-001), the HUD draws
     the level text at:
     - left edge `x = floor((W − tw) / 2)`;
     - top edge `y = H − 24 − 9 − 2 = H − 35`.
  3. The HUD draws the level number after the background layer of the active contextual bar and
     before the foreground icon layer of the active contextual bar.
- **Postconditions:**
  - The level text overlaps the top 3 GUI units of the 5-GUI-unit contextual bar (`y = H − 29` to
    `H − 24`) when the text glyph height is 9 GUI units (`y = H − 35` to `H − 26`).
  - The level text sits horizontally inside the 20-GUI-unit gap between heart 9 (right edge
    `floor(W / 2) − 10`) and food icon 9 (left edge `floor(W / 2) + 10`) for short numbers.
  - Because the level text draws before the foreground layer of the active contextual bar, waypoint
    icons of the locator bar draw over the level text when both are visible.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run at GUI scale 2, 2026-12-20: level text spans `y = 325..332` overlapping the bar top, and waypoint dot draws over the level text). Kind: layout. Confidence: high.

---

## 3. Visibility and contextual bar priority

### CXH-SHOW-001: Conditions to show the experience bar and level number

- **Observer:** a player in normal play who switches game modes, presses F1, or opens a screen.
- **Inputs:** the HUD game mode; the hidden HUD state; the active screen; the level loading screen
  state (`client-hotbar.md`, CHB-HUD-003).
- **Behavior:**
  1. The experience bar and the level number require all of these conditions:
     - the HUD game mode is survival or adventure;
     - the HUD is not hidden (F1 toggle is off);
     - the level loading screen does not show.
  2. In creative mode and spectator mode, the HUD never draws the experience bar and never draws the
     level number.
  3. An open screen (such as chat, pause or death) does not hide the experience bar or the level
     number. The screen draws over the HUD.
  4. If the locator bar or the vehicle jump bar shows, the level number still shows when
     conditions 1 and 2 hold and `level > 0`.
- **Postconditions:**
  - A change of the HUD game mode applies on the first frame after the change.
  - A player in survival mode who rides a jumpable horse with `level = 5` sees the vehicle jump
    bar and still sees the number `5` above the bar.
  - A player in creative mode sees no experience bar and no level number, even when `level > 0`.
    The locator bar can still show in creative mode when waypoints exist.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: visible in survival and adventure, hidden in creative, spectator, and F1; visible behind open chat; level number persists over horse jump bar and locator bar; level loading screen confirmed by `client-hotbar.md`, CHB-HUD-003). Kind: semantic. Confidence: high.

### CXH-SHOW-002: Contextual bar slot priority

- **Observer:** a player in normal play who has waypoints, rides a jumpable vehicle, or gains
  experience.
- **Inputs:**
  - `has_waypoints`: true when the client tracks at least one locator bar waypoint;
  - `has_vehicle_jump`: true when the local player rides a jumpable vehicle;
  - `prioritize_jump`: true when the jump charge scale is more than `0.0` or the vehicle jump
    cooldown is more than `0`;
  - `has_experience`: true when the HUD game mode is survival or adventure;
  - `prioritize_xp`: true when `display_start_tick + 100 > player_tick_count`.
- **Behavior:** in each frame, the HUD selects the contextual bar state using the first true
  branch:
  1. If `has_waypoints` is true:
     1. If `has_vehicle_jump` and `prioritize_jump` are both true: **vehicle jump bar**.
     2. Else if `has_experience` and `prioritize_xp` are both true: **experience bar**.
     3. Else: **locator bar**.
  2. Else if `has_vehicle_jump` is true: **vehicle jump bar**.
  3. Else if `has_experience` is true: **experience bar**.
  4. Else: **empty**.
- **Postconditions:**
  - Without waypoints and without a jumpable vehicle, the experience bar always shows in survival
    and adventure mode, regardless of `prioritize_xp`.
  - With waypoints and without an active vehicle jump, a change in `progress` shows the experience
    bar for 100 client ticks (5 seconds at 20 ticks per second), then returns to the locator bar.
  - With waypoints and a jumpable vehicle, an active jump charge or jump cooldown overrides both
    the experience bar and the locator bar.
  - Without waypoints, a jumpable vehicle always overrides the experience bar even when idle.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 proxy run with `waypoint_transmit_range` pig and saddled horse, 2026-12-20: idle pig shows locator bar with dot over level text; progress change switches to experience bar and reverts after 110 ticks; riding horse replaces bar while keeping level number). Kind: semantic. Confidence: high.

---

## 4. Client behavior for experience packets

### CXH-NET-001: Behavior on `set_experience`

- **Observer:** a client that receives `set_experience` (play clientbound 106,
  `assets/mcrs/reports/packets.json`).
- **Inputs:** a `set_experience` packet with fields `progress` (`f32`), `level` (`VarInt`) and
  `total` (`VarInt`) in that wire order (`experience.md`, XP-NET-001).
- **Behavior:**
  1. A new local player starts with `progress = 0.0`, `level = 0`, `total = 0` and the display
     timer unset.
  2. On each `set_experience` packet, the client executes these steps in order:
     1. If the display timer is unset (first packet for this local player), mark the display timer
        as ready and do not start the 100-tick priority window (CXH-DEV-002).
     2. Else if `packet.progress != current_progress`, set `display_start_tick` to the current
        `player_tick_count`.
     3. Store `current_progress = packet.progress`, `current_total = packet.total` and
        `current_level = packet.level`.
  3. The client does not compute `level` or `progress` from `total`.
- **Postconditions:**
  - A change to only `level` or `total` while `progress` stays equal does not start the 100-tick
    experience bar priority window over the locator bar.
  - A packet that sets `progress` to the same value as `current_progress` does not extend the
    priority window.
  - The HUD displays `current_progress` and `current_level` directly on the next frame.

Provenance: `source_suggested_black_box_confirmed` for packet id `106` (`assets/mcrs/reports/packets.json`), wire field order `progress, level, total`, immediate level update, and same-progress non-override (live 26.4 proxy run with waypoint pig, 2026-12-20); `design` for step 2.1 when the first packet has `progress == 0.0` (CXH-DEV-002). Kind: wire / semantic (with deviation CXH-DEV-002). Confidence: high.

### CXH-NET-002: Session boundaries, respawn and dimension change

- **Observer:** a player who respawns, changes dimension, enters configuration, or disconnects.
- **Inputs:** `login`, `respawn`, start of `configuration`, and disconnect events.
- **Behavior:**
  1. Each `login` packet creates a new local player with `progress = 0.0`, `level = 0`, `total = 0`
     and the display timer unset (CXH-NET-001).
  2. Each `respawn` packet creates a new local player with `progress = 0.0`, `level = 0`,
     `total = 0` and the display timer unset. The client does not copy experience fields from the
     old local player, even on dimension change or when `keep_inventory` is true. The server sends
     a new `set_experience` packet (`experience.md`, XP-DRP-006, XP-NET-002).
  3. When the client enters the `configuration` phase or disconnects, the client discards the local
     player and its experience state. The next `login` starts fresh.
- **Postconditions:**
  - No stale `level`, `progress`, `total` or `display_start_tick` carries across a respawn, a
    dimension change, a reconfiguration or a disconnect.
  - On the next frame in a world, the contextual bar state is recomputed from the new local player
    and world state (CXH-SHOW-002).

Provenance: `source_suggested_black_box_confirmed` for cross-dimension `respawn` reset (live 26.4 proxy run dropping `set_experience` on Nether transfer, 2026-12-20: bar empty and level number hidden until packet arrives). Kind: semantic. Confidence: high.

---

## 5. Experience orb visuals

### CXH-ORB-001: Texture, grid layout and icon tier map

- **Observer:** a player in normal play who sees `experience_orb` entities of different values.
- **Inputs:** the orb value `v` (entity data index 8, `experience.md`, XP-NET-003).
- **Behavior:**
  1. The client uses the texture `assets/minecraft/textures/entity/experience/experience_orb.png`
     (64 × 64 px), arranged as a 4 × 4 grid of 16 × 16 px cells.
  2. The client maps the orb value `v` to an icon tier `k` in `0..=10` from the highest threshold
     that `v` reaches:

| Threshold | Icon tier `k` | Grid `(col, row)` | `u0..u1` | `v0..v1` |
|-----------|---------------|-------------------|----------|----------|
| `v >= 2477` | `10` | `(2, 2)` | `0.50..0.75` | `0.50..0.75` |
| `v >= 1237` | `9` | `(1, 2)` | `0.25..0.50` | `0.50..0.75` |
| `v >= 617` | `8` | `(0, 2)` | `0.00..0.25` | `0.50..0.75` |
| `v >= 307` | `7` | `(3, 1)` | `0.75..1.00` | `0.25..0.50` |
| `v >= 149` | `6` | `(2, 1)` | `0.50..0.75` | `0.25..0.50` |
| `v >= 73` | `5` | `(1, 1)` | `0.25..0.50` | `0.25..0.50` |
| `v >= 37` | `4` | `(0, 1)` | `0.00..0.25` | `0.25..0.50` |
| `v >= 17` | `3` | `(3, 0)` | `0.75..1.00` | `0.00..0.25` |
| `v >= 7` | `2` | `(2, 0)` | `0.50..0.75` | `0.00..0.25` |
| `v >= 3` | `1` | `(1, 0)` | `0.25..0.50` | `0.00..0.25` |
| `v < 3` | `0` | `(0, 0)` | `0.00..0.25` | `0.00..0.25` |

  3. For any icon tier `k`, the cell column is `col = k mod 4`, the cell row is `row = floor(k / 4)`,
     and the UV rectangle is:
     - `u0 = (col * 16) / 64.0`, `u1 = (col * 16 + 16) / 64.0`;
     - `v0 = (row * 16) / 64.0`, `v1 = (row * 16 + 16) / 64.0`.
- **Postconditions:**
  - The 11 thresholds match the 11 value tiers in `experience.md`, XP-VAL-001.
  - Values below `3` (for example `0`, `1`, `2` and negative values) map to icon tier `0`.
  - Cells `11` through `15` are never selected.

Provenance: `source_suggested_black_box_confirmed` for texture path and 64 × 64 px dimensions (client jar) and for 5 distinct outer size groups across thresholds `3`, `7`, `73`, `617` (live 26.4 run, `wave2-xp-orbs-26-4.txt`, 2026-12-20, sealed obsidian room: `1, 2` -> `708 px (28×27)`, `3` -> `1002 px (34×33)`, `7, 17, 37` -> `1372 px (40×41)`, `73, 149, 307` -> `1796 px (48×47)`, `617, 1237, 2477` -> `2594 px (54×55)`); `source_suggested` for exact UV formula and intra-size cell boundaries (inner sprite dots not individually resolved in the dark room). Kind: layout. Confidence: medium.

### CXH-ORB-002: Color cycle and opacity

- **Observer:** a player in normal play who watches an orb over time.
- **Inputs:** the orb entity tick count `ticks` and the frame partial tick `partial`.
- **Behavior:**
  1. Let `t = (ticks + partial) / 2.0` (in radians).
  2. The client computes the vertex tint color as integers in `0..=255`:
     - `red = trunc((sin(t) + 1.0) * 0.5 * 255.0)` (range `0..=255`);
     - `green = 255`;
     - `blue = trunc((sin(t + 4 * pi / 3) + 1.0) * 0.1 * 255.0)` (range `0..=51`);
     - `alpha = 128`.
  3. The client draws the orb with translucent blend mode so that the alpha of `128` makes the orb
     semi-transparent.
- **Postconditions:**
  - The green channel stays at full intensity `255`.
  - The red channel cycles smoothly between `0` and `255`. This gives the orb a green-to-yellow tint.
  - The blue channel stays subtle between `0` and `51`.
  - The color period is `4 * pi` client ticks (about `12.57` ticks, or `0.63` seconds at 20 TPS).

Provenance: `source_suggested_black_box_confirmed` for red/green/blue pulsing in a dark room (live 26.4 run, `wave2-xp-orbs-26-4.txt`, 2026-12-20, value `37` over 4 frames: `mean_rgb` `(18.3,23.5,3.4)`, `(22.4,25.1,0.1)`, `(0.0,23.5,3.1)`, `(24.3,23.0,2.4)`); `source_suggested` for exact integer truncation formula and `alpha = 128`. Kind: layout. Confidence: medium.

### CXH-ORB-003: Billboard transform, quad geometry, light and shadow

- **Observer:** a player in normal play who looks at an orb from different angles and light levels.
- **Inputs:** the interpolated orb position; the active camera orientation; the block light and sky
  light at the orb's light-probe position; the UV rectangle `(u0, v0)..(u1, v1)` from CXH-ORB-001;
  the tint `(red, green, blue, alpha)` from CXH-ORB-002.
- **Behavior:**
  1. From the interpolated entity position, the client applies these transforms in order:
     1. Translate `(0.0, +0.1, 0.0)` in world space.
     2. Rotate to match the active camera orientation (full billboard that faces the camera).
     3. Scale uniformly by `(0.3, 0.3, 0.3)`.
  2. The client submits one quad on local plane `z = 0.0`, with normal `(0.0, 1.0, 0.0)`, no hurt
     or flash overlay, and the four vertices in this order:
     - `(-0.5, -0.25, 0.0)` with UV `(u0, v1)`;
     - `( 0.5, -0.25, 0.0)` with UV `(u1, v1)`;
     - `( 0.5,  0.75, 0.0)` with UV `(u1, v0)`;
     - `(-0.5,  0.75, 0.0)` with UV `(u0, v0)`.
  3. Light: the block light level is `clamp(world_block_light + 7, 0, 15)` at the orb's light-probe
     position. The sky light level is the standard entity sky light level at that position.
  4. Ground shadow: shadow radius is `0.15` blocks, and shadow strength is `0.75`.
- **Postconditions:**
  - The rendered quad measures `0.3 × 0.3` blocks in world space.
  - Because `v` increases downward in texture space, the top edge of the cell (`v0`) maps to local
    `y = +0.75` and the bottom edge (`v1`) maps to local `y = -0.25`.
  - In complete darkness (`world_block_light = 0`, `sky_light = 0`), the orb still receives block
    light `7`.

Provenance: `source_suggested` for exact geometry/shadow/sky-light constants; dark-room illumination confirmed in live 26.4 run (`wave2-xp-orbs-26-4.txt`, 2026-12-20, sealed obsidian room `block_light = 0`, `sky_light = 0`: all 12 orb values visibly lit at `max_g = 32..35`). Kind: layout. Confidence: medium.

---

## 6. Intentional deviations

### CXH-DEV-001: Clamp and non-finite guards for the fill width

- **Rule:** CXH-BAR-003.
- **Reference:** the vanilla client computes `trunc(progress * 183.0)` with no upper clamp and no
  `NaN`/infinity check. For `progress = 1.0`, the fill width is `183` GUI units (1 GUI unit past
  the 182-GUI-unit background, and it reads past `u = 1.0`). For positive infinity, integer
  conversion saturates to `2147483647`.
- **Reason:** a clamp to `0..=182` stops the progress bar from overflow past its background and
  stops reads outside its texture bounds when a server sends out-of-range progress values.
- **Visible to the client:** only if a server sends `progress >= 1.0` or non-finite `progress`. For
  all normal server values (`0.0 <= progress < 1.0`), the output matches the reference exactly.
- **Bug reference:** none.
- **Test:** a differential test ignores a 1-GUI-unit overflow or non-finite width when it feeds
  synthetic `progress >= 1.0` or non-finite values.

### CXH-DEV-002: First `set_experience` clears the unset state even at `progress == 0.0`

- **Rule:** CXH-NET-001, step 2.1.
- **Reference:** the vanilla client only moves the display timer from its initial unset state to
  ready when `packet.progress != current_progress`. If a player joins with `progress == 0.0` (the
  default), the first `set_experience` keeps the timer unset. Then the first real progress gain
  only marks the timer ready and does not start the 100-tick priority window over the locator bar.
- **Reason:** whether the first XP gain overrides the locator bar must not depend on whether the
  join packet had `progress = 0.0` or a non-zero value.
- **Visible to the client:** yes. After a join with `progress = 0.0` while waypoints exist, the
  first XP gain shows the experience bar for 100 client ticks instead of the locator bar.
- **Bug reference:** none.
- **Test:** a differential test ignores the absent 100-tick override on the first XP gain after a
  join with `progress = 0.0`.

---

## 7. Known vanilla quirks

None.

---

## 8. Experiments

Experiments below were executed against vanilla Java 26.4 on 2026-12-20 (`wave2-xp-26-4.txt`, `wave2-xp-followup-26-4.txt`, `wave2-xp-orbs-26-4.txt`), except where noted in individual rule provenance (e.g., exact intra-size orb cell boundaries and `alpha = 128` constant).

### CXH-EXP-001: Experience bar and level number layout

1. Start a survival world with a local player at level 0 and `progress = 0.0`, with no waypoints
   and no vehicle.
2. Capture a screenshot at GUI scale 2. Verify the background bar sits at `x = floor((W − 182)/2)`,
   `y = H − 29`, size 182 × 5 GUI units, 2 GUI units above the hotbar and 1 GUI unit below row 0 of
   the hearts.
3. Grant level 12 and `progress = 0.5`.
4. Capture a screenshot at GUI scale 2. Verify `"12"` is centered at `y = H − 35` in `#FF80FF20`
   with a 1-GUI-unit `#FF000000` outline in the four cardinal directions and no diagonal outline or
   drop shadow.

### CXH-EXP-002: Fill width truncation and boundaries

1. Place a player at level 0 in survival mode with no waypoints.
2. Set `progress` successively to `0.0`, `1.0 / 7.0`, `6.0 / 7.0` and `182.0 / 183.0`.
3. Capture a screenshot after each step at a known GUI scale.
4. Measure the filled green pixel width in GUI units and confirm `0`, `26`, `156` and `182`.

### CXH-EXP-003: Contextual bar priority and level number persistence

1. In survival mode at level 5, enable a locator bar waypoint so the locator bar shows. Confirm
   that the number `5` still draws above the bar, with waypoint icons drawn over the text.
2. Grant a small XP gain that changes `progress`. Confirm that the experience bar replaces the
   locator bar for 100 client ticks, then returns to the locator bar.
3. Mount a horse (jumpable vehicle) with no waypoints and confirm the jump bar replaces the
   experience bar while the number `5` remains visible.
4. With both a waypoint and a horse active, charge a jump and confirm the jump bar takes priority.

### CXH-EXP-004: Game mode, F1 and screen visibility

1. Set the player to level 10 in survival mode.
2. Press F1 to hide the HUD. Confirm both the bar and the number disappear. Press F1 again.
3. Open chat. Confirm the bar and the number draw behind the chat screen.
4. Switch to creative mode and then to spectator mode. Confirm both the bar and the number hide in
   both modes.

### CXH-EXP-005: `set_experience` without progress change

1. Enable a locator bar waypoint so the locator bar shows.
2. Send a `set_experience` packet that changes `level` and `total` but keeps `progress` unchanged.
3. Confirm the level number updates immediately and the locator bar stays visible (no 100-tick
   experience bar override).

### CXH-EXP-006: Respawn and dimension change reset

1. Set the player to level 20 and `progress = 0.5`.
2. Send a `respawn` packet with no `set_experience` after it.
3. Confirm the client shows level 0 and an empty bar until the server sends `set_experience`.

### CXH-EXP-007: Experience orb icon tiers, color and light

1. Summon orbs with values `1`, `2`, `3`, `7`, `17`, `37`, `73`, `149`, `307`, `617`, `1237` and
   `2477` in a dark enclosed room (`block_light = 0`, `sky_light = 0`).
2. Verify orbs of values `1` and `2` share tier `0`, and each threshold selects the next cell in
   the 4 × 4 grid of `experience_orb.png`.
3. Record multiple frames over one second. Verify the orb cycles from green to yellow with
   semi-transparency (`alpha = 128`), faces the camera from all view angles, and stays visibly lit
   (block light 7) in darkness.

---

## 9. Unresolved

- **U1 (Negative levels on the wire):** Confirmed on vanilla 26.4 (2026-12-20) via `set_experience`
  with `progress = 0.5`: levels `12`, `0`, `-1`, and `-3` draw the experience bar (`75` pixels matching the bright-green color filter in the automated check; filled bar spans half width as expected), while levels `-4` and `-5` hide the bar (`0` cols), matching `XP-LVL-001` points for a level
  `<= 0`. Confirm whether mcrs keeps the `points_for_level > 0` hide rule or clamps `level >= 0`.
- **U2 (Orb sine approximation):** The vanilla client computes `sin` in CXH-ORB-002 with its
  lookup table rather than exact IEEE 754 `sin`. Confirm whether the standard `f32` sine function
  is acceptable.
- **U3 (First XP gain after a join at `progress == 0.0`):** Owner decision on CXH-DEV-002
  (whether to deviate from the reference so the first XP gain always overrides the locator bar).
