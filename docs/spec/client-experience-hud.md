# Experience bar, level number and experience orb visuals in the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how the vanilla client draws the experience bar, the level number and each
`experience_orb` entity. It states the layout, the sprites, the colour formulas, the conditions of
the draw and the priority in the shared bar. It states how the client handles the `set_experience`
packet (`experience.md`, XP-NET-001) across a session. The server rules of the experience are in
`experience.md`. The document does not prescribe an architecture.

## 0. Conventions

### 0.1 Terms

- **Local player**, **frame**, **tick**, **partial tick**: as `client-camera.md`, section 0.1,
  defines them. A tick of the client is a **client tick**.
- **HUD**, **HUD game mode**: as `client-hotbar.md`, section 0.1, defines them.
- **In a world**, **screen**: as `client-widget.md`, section 0.1, defines them.
- **GUI unit**, **W**, **H**: as `client-chat.md`, section 0.1, defines them. The origin is the top
  left corner of the GUI. `y` increases down.
- **GUI sprite**: as `client-gui-sprite.md`, section 0.1, defines it. The sprites of this document
  use the scaling `stretch`.
- **Hidden HUD**: as `client-health-hud.md`, section 0.1, defines it. The key F1 turns it on and
  off.
- **Level loading screen**: as `client-title-screen.md`, section 0.1, defines it.
- **Screen that hides the HUD**: a screen that stops the draw of each part of the HUD while it is
  open. The level loading screen is such a screen (`client-hotbar.md`, CHB-HUD-003).
- **Shared bar**: the place of 182 × 5 GUI units above the hotbar. In one frame it shows the
  experience bar, the locator bar or the vehicle jump bar, or it is empty (CXH-SHOW-002).
- **Experience bar**: the bar that shows the progress toward the next level.
- **Locator bar**: the bar that shows the waypoints of the client.
- **Vehicle jump bar**: the bar that shows the jump charge of a jumpable vehicle.
- **Jumpable vehicle**: a vehicle that the local player controls and that can make a charged jump,
  for example a horse with a saddle.
- **Jump in use**: the state in which the jump charge is more than 0, or in which the vehicle still
  waits after its last jump.
- **Level**, **progress**, **total**: the three experience values that the client stores from
  `set_experience` (`experience.md`, XP-STA-001; CXH-NET-001).
- **Points for a level**: as `experience.md`, XP-LVL-001, defines it. CXH-BAR-001 states the points
  for a level below 0.
- **Priority window**: a time of 100 client ticks in which the experience bar has priority over the
  locator bar (CXH-SHOW-002). CXH-NET-001 states when it starts.
- **Orb**: an entity of the type `minecraft:experience_orb` (numeric id 50).
- **Orb value**: the integer in the entity data index 8 of an orb (`experience.md`, XP-NET-003).
- **Icon tier**: an integer from 0 to 10 that selects one cell of the orb texture (CXH-ORB-001).
- **Orb age** `a`: the number of client ticks since the client added the orb, plus the partial tick.
- **Light probe**: as `client-entity-render.md`, section 0.1, defines it.
- **Billboard**: a flat quad that turns to match the orientation of the active camera.

### 0.2 Provenance, kind and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents".

The observer of each rule in sections 1, 2, 3 and 5 is a player in normal play. The player sees the
HUD at a known GUI scale, or sees an orb in the world. The observer of section 4 is a player in
normal play whose client receives `set_experience` packets from a server.

`assets/mcrs/reports/packets.json` confirms the packet id of `set_experience`.
`assets/mcrs/reports/registries.json` confirms the entity type id of `experience_orb`. The client
jar confirms the sprite paths, the texture paths, the image sizes and the translation key
`gui.experience.level`. Section 8 holds the experiments that confirm the other rules. Each part
that no artefact and no experiment confirms keeps the label `source_suggested`.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CXH-BAR` | experience bar layout, sprites and fill width |
| `CXH-LVL` | level number text, colour, outline and position |
| `CXH-SHOW` | conditions of the draw and priority in the shared bar |
| `CXH-NET` | client handling of `set_experience` and session transitions |
| `CXH-ORB` | `experience_orb` texture, icon tier, colour, geometry and light |
| `CXH-EXP` | experiments |
| `CXH-DEV` | intentional deviations from the reference |

### 0.4 Scope

In scope:

- the layout, the sprites and the fill width of the experience bar;
- the format, the colours, the outline, the position and the draw order of the level number;
- the conditions of the draw and the priority in the shared bar;
- the client handling of `set_experience`, the initial values and the session boundaries;
- the draw of `experience_orb` entities in the client.

Out of scope:

- the storage of the experience on the server, the level formulas and the persistence
  (`experience.md`);
- the movement, the merge, the pickup and the death drop of orbs (`experience.md`);
- the screen of the enchanting table and the spend of levels;
- the draw of the locator bar and of the vehicle jump bar. This document states only their priority
  and their order with the level number;
- the sound `entity.experience_orb.pickup` and the level-up sound.

### 0.5 Constants

| Value | Data | Rule |
|-------|------|------|
| Size of the shared bar | 182 × 5 GUI units | CXH-BAR-001 |
| Left edge of the shared bar | `floor((W − 182) / 2)` | CXH-BAR-001 |
| Top edge of the shared bar | `H − 29` | CXH-BAR-001 |
| Factor of the fill width | `183.0`, with the result limited to 182 | CXH-BAR-003 |
| Top edge of the level number | `H − 35` | CXH-LVL-002 |
| Fill colour of the level number | `#FF80FF20` (ARGB) | CXH-LVL-001 |
| Outline colour of the level number | `#FF000000` (ARGB, 4 directions, 1 GUI unit) | CXH-LVL-001 |
| Length of the priority window | 100 client ticks | CXH-SHOW-002 |
| Size and grid of the orb texture | 64 × 64 px, 4 × 4 cells of 16 × 16 px | CXH-ORB-001 |
| Alpha of the orb colour | `128` (out of `255`) | CXH-ORB-002 |
| Vertical offset of the orb in the world | `+0.1` blocks | CXH-ORB-003 |
| Scale of the orb quad | `0.3` on X, Y and Z | CXH-ORB-003 |
| Block light bonus of the orb | `+7`, limited to `0..=15` | CXH-ORB-003 |
| Shadow radius and shadow strength of the orb | `0.15` blocks, `0.75` | CXH-ORB-003 |

### 0.6 Artefacts cited

- `assets/mcrs/reports/packets.json`: play clientbound packet `minecraft:set_experience` (id 106).
- `assets/mcrs/reports/registries.json`: entity type `minecraft:experience_orb` (id 50).
- Client jar sprites (182 × 5 px, scaling `stretch`):
  - `assets/minecraft/textures/gui/sprites/hud/experience_bar_background.png`
  - `assets/minecraft/textures/gui/sprites/hud/experience_bar_progress.png`
- Client jar entity texture (64 × 64 px):
  - `assets/minecraft/textures/entity/experience/experience_orb.png`
- Client jar language file `assets/minecraft/lang/en_us.json`: key `gui.experience.level` (`"%s"`).

---

## 1. The experience bar

### CXH-BAR-001: Position, dimensions and sprites

- **Observer:** a player in normal play who views the HUD at a known GUI scale.
- **Inputs:** `W` and `H`; the level of the local player.
- **Behavior:**
  1. The HUD draws the experience bar when both conditions are true:
     - the shared bar shows the experience bar (CXH-SHOW-002);
     - the points for the level are more than 0.
  2. The position and the size of the bar are:
     - left edge `x = floor((W − 182) / 2)`;
     - top edge `y = H − 29`;
     - size 182 × 5 GUI units.
  3. The HUD draws the GUI sprite `minecraft:hud/experience_bar_background` over the full bar.
  4. When the fill width `w` (CXH-BAR-003) is more than 0, the HUD draws the fill over the
     background. The fill is the left part of the GUI sprite `minecraft:hud/experience_bar_progress`
     with the size `w × 5` GUI units. Its top left corner is at `(x, y)`.
  5. For a level `L` below 0, the points for the level are `2 × L + 7`.
- **Postconditions:**
  - The HUD does not stretch the fill. It cuts off the right part of the sprite.
  - When `w = 0`, the HUD draws only the background sprite.
  - For each level from 0, the points for the level are at least 7. Thus the bar draws.
  - A server can send a level below 0. The levels −1 to −3 draw the bar. The level −4 and each lower
    level hide the bar, because the points for the level are 0 or less.

Provenance: `source_suggested_black_box_confirmed` (sprite sizes of the client jar; CXH-EXP-001 for
the position; CXH-EXP-008 for the levels below 0). Kind: layout. Confidence: high.

### CXH-BAR-002: Vertical relationship to hotbar and status rows

- **Observer:** a player in normal play who views the HUD at a known GUI scale.
- **Inputs:** `W` and `H`; the heart row count `R` and the row height `Y` from
  `client-health-hud.md`, CHH-CNT-002.
- **Behavior:** the experience bar and the parts of the HUD near it have these positions:

| Part | Left edge | Top edge | Height | Bottom edge |
|------|-----------|----------|--------|-------------|
| Hotbar | `floor(W / 2) − 91` | `H − 22` | 22 | `H` |
| Experience bar | `floor((W − 182) / 2)` | `H − 29` | 5 | `H − 24` |
| Health row 0 (CHH-POS-001) | `floor(W / 2) − 91` | `H − 39` | 9 | `H − 30` |
| Food bar (CHH-FOOD-002) | `floor(W / 2) + 10` | `H − 39` | 9 | `H − 30` |
| Armor row, when it draws | `floor(W / 2) − 91` | `H − 39 − (R − 1) · Y − 10` | 9 | top edge + 9 |

- **Postconditions:**
  - The gap between the experience bar and the hotbar is 2 GUI units.
  - The gap between health row 0 and the experience bar is 1 GUI unit.
  - The armor row is one row above the top row of hearts.
  - For even and odd values of `W`, `floor((W − 182) / 2)` equals `floor(W / 2) − 91`. Thus the left
    and right edges of the experience bar match the edges of the hotbar.
  - For `W = 480` and `H = 270`, the hotbar starts at `(149, 248)`. The experience bar starts at
    `(149, 241)`, and health row 0 starts at `(149, 231)`.

Provenance: `source_suggested_black_box_confirmed` (CXH-EXP-001) for the experience bar, the hotbar
and health row 0. `source_suggested` for the armor row. Kind: layout. Confidence: high, and medium
for the armor row.

### CXH-BAR-003: Progress fill width formula

- **Observer:** a player in normal play who views the experience bar at a known progress.
- **Inputs:** the progress of the local player. CXH-NET-001 keeps it in `0.0..=1.0`.
- **Behavior:** the fill width in GUI units is `w = min(trunc(progress × 183.0), 182)`. The product
  is an `f32`.
- **Postconditions:**

| Progress | Case | `w` |
|----------|------|-----|
| `0.0` | no points | 0 |
| `1.0 / 7.0` | 1 point at the level 0 | 26 |
| `6.0 / 7.0` | 6 points at the level 0 | 156 |
| `111.0 / 112.0` | 111 points at the level 30 | 181 |
| `182.0 / 183.0` | the least progress with a full bar | 182 |
| `1.0` | the greatest stored progress | 182 |

Provenance: `source_suggested_black_box_confirmed` for a progress below 1.0 (CXH-EXP-002). `design`
for the limit of 182 at the progress 1.0 (CXH-DEV-001). Kind: layout; deviation at the progress 1.0.
Confidence: high.

---

## 2. The level number

### CXH-LVL-001: Text format, colour and outline

- **Observer:** a player in normal play who has a level above 0 in survival or adventure mode.
- **Inputs:** the level of the local player.
- **Behavior:**
  1. The client formats the level through the translation key `gui.experience.level`. The English
     pattern is `"%s"`.
  2. The text has an outline in opaque black, `#FF000000` (ARGB). The outline is the same text at
     the offsets `(+1, 0)`, `(−1, 0)`, `(0, +1)` and `(0, −1)` GUI units.
  3. The text at the offset `(0, 0)` is bright green, `#FF80FF20` (ARGB). It covers the outline.
- **Postconditions:**
  - The text has no drop shadow.
  - The outline has no copy of the text at a diagonal offset.

Provenance: `source_suggested_black_box_confirmed` (`assets/minecraft/lang/en_us.json` of the client
jar; CXH-EXP-001). Kind: layout. Confidence: high.

### CXH-LVL-002: Position, centre alignment, draw order and hide condition

- **Observer:** a player in normal play who has levels, or whose shared bar changes.
- **Inputs:** `W` and `H`; the width `tw` of the level text in GUI units; the level of the local
  player.
- **Behavior:**
  1. When the level is 0 or less, the HUD does not draw the level number.
  2. When the level is more than 0 and the conditions of CXH-SHOW-001 are true, the HUD draws the
     level number at:
     - left edge `x = floor((W − tw) / 2)`;
     - top edge `y = H − 35`.
  3. Where these parts overlap, a later part of this list covers an earlier part:
     1. the hearts of the health bar and the food bar;
     2. the bar that the shared bar shows, without the waypoint icons of the locator bar;
     3. the level number with its outline;
     4. the waypoint icons of the locator bar.
- **Postconditions:**
  - The level number is on top of the hearts and of the food icons.
  - The digits are 7 GUI units high. Thus the digits cover the top row of the shared bar, and the
    outline covers the next row.
  - The gap between heart 9 and food icon 9 is 20 GUI units wide. It goes from `floor(W / 2) − 10`
    to `floor(W / 2) + 10`.
  - In the default font, a number of one to three digits fits in this gap. A number of four digits
    reaches heart 9 and food icon 9, and it covers them there.

Provenance: `source_suggested_black_box_confirmed` for the position, for the order of items 2 and 3
(CXH-EXP-001) and for item 4 (CXH-EXP-003). `source_suggested` for the order of the level number and
item 1. Kind: layout. Confidence: high, and medium for the order with item 1.

---

## 3. Visibility and priority in the shared bar

### CXH-SHOW-001: Conditions to show the experience bar and level number

- **Observer:** a player in normal play who changes the game mode, presses F1 or opens a screen.
- **Inputs:** the HUD game mode; the hidden HUD state; the open screen.
- **Behavior:**
  1. The HUD draws the experience bar and the level number only when all these conditions are true:
     - the HUD game mode is survival or adventure;
     - the HUD is not hidden;
     - the open screen, if there is one, is not a screen that hides the HUD.
  2. CXH-SHOW-002 and CXH-BAR-001 add their conditions for the experience bar. CXH-LVL-002 adds its
     condition for the level number.
  3. The choice of the shared bar does not change the draw of the level number.
- **Postconditions:**
  - In creative mode and in spectator mode, the HUD draws no experience bar and no level number. The
    locator bar can still show there when the client has waypoints.
  - While the level loading screen is open, the HUD draws no experience bar and no level number.
  - Each other screen, for example the chat screen or the death screen, does not stop the draw. The
    screen draws over the HUD.
  - A change of the HUD game mode shows in the first frame after the change.
  - A survival player with the level 5 rides a horse with a saddle. The player sees the vehicle jump
    bar and the number 5.

Provenance: `source_suggested_black_box_confirmed` (CXH-EXP-003 and CXH-EXP-004; `client-hotbar.md`,
CHB-HUD-003, for the level loading screen). `source_suggested` for the first frame after a change of
the HUD game mode and for the screens other than the chat screen. Kind: semantic. Confidence: high,
and medium for the parts with the label `source_suggested`.

### CXH-SHOW-002: Priority in the shared bar

- **Observer:** a player in normal play who has waypoints, rides a jumpable vehicle or gains
  experience.
- **Inputs:** the waypoints that the client tracks; the vehicle of the local player; the jump in
  use; the HUD game mode; the priority window.
- **Behavior:** in each frame, one row of this table gives the content of the shared bar:

| Waypoints | Jumpable vehicle | HUD game mode and priority window | Shared bar |
|-----------|------------------|-----------------------------------|------------|
| one or more | yes, with the jump in use | any | vehicle jump bar |
| one or more | none, or the jump is not in use | survival or adventure, window open | experience bar |
| one or more | none, or the jump is not in use | survival or adventure, window not open | locator bar |
| one or more | none, or the jump is not in use | creative or spectator | locator bar |
| none | yes | any | vehicle jump bar |
| none | none | survival or adventure | experience bar |
| none | none | creative or spectator | empty |

- **Postconditions:**
  - Without waypoints, the priority window has no effect.
  - With waypoints and with no jump in use, a change of the progress shows the experience bar for
    100 client ticks. This is 5 seconds at 20 ticks per second. Then the locator bar shows again.

Provenance: `source_suggested_black_box_confirmed` (CXH-EXP-003) for the rows of a survival player
without a vehicle and for the row of a vehicle without waypoints. `source_suggested` for the other
rows and for the exact length of the priority window. Kind: semantic. Confidence: high for the
confirmed rows, and medium for the other parts.

---

## 4. Client behavior for experience packets

### CXH-NET-001: Behavior on `set_experience`

- **Observer:** a player in normal play whose client receives `set_experience` (play clientbound
  106).
- **Inputs:** a `set_experience` packet with the fields progress (`f32`), level (`VarInt`) and total
  (`VarInt`), in this wire order (`experience.md`, XP-NET-001).
- **Behavior:**
  1. A new local player has the progress 0.0, the level 0, the total 0 and no open priority window.
  2. When the packet arrives, the client normalizes the progress field one time, with this table.
     The result is the new progress:

| Progress field | New progress |
|----------------|--------------|
| NaN | `0.0` |
| `0.0` or less, also negative infinity | `0.0` |
| more than `0.0` and less than `1.0` | the value of the field |
| `1.0` or more, also positive infinity | `1.0` |

  3. The first `set_experience` packet of a local player does not start the priority window.
  4. For each later packet, the client compares the new progress with the stored progress. When they
     differ, a priority window of 100 client ticks starts at this client tick. It replaces a window
     that is open.
  5. After the comparison, the client stores the new progress, the level field and the total field.
     It does not change the level or the total.
  6. The client does not compute the level or the progress from the total.
- **Postconditions:**
  - The stored progress is always in `0.0..=1.0`. Each rule that reads the progress uses this value.
  - A packet that changes only the level or the total does not start the priority window. It also
    does not make an open window longer.
  - The HUD shows the stored progress and the stored level in the next frame.

Provenance: `black_box_confirmed` for the packet id (`assets/mcrs/reports/packets.json`).
`source_suggested_black_box_confirmed` for the field order and for a packet that keeps the progress
(CXH-EXP-005). `source_suggested` for step 6 and for the values of a new local player. `design` for
step 2 (CXH-DEV-001) and for step 3 (CXH-DEV-002). Kind: wire for the packet; semantic for steps 1,
4, 5 and 6; deviation for steps 2 and 3. Confidence: high, and medium for step 6.

### CXH-NET-002: Session boundaries, respawn and dimension change

- **Observer:** a player who respawns, changes the dimension, enters the configuration phase or
  disconnects.
- **Inputs:** a `login` packet; a `respawn` packet; the start of the configuration phase; a
  disconnect.
- **Behavior:**
  1. Each `login` packet and each `respawn` packet gives a new local player. CXH-NET-001, step 1,
     states its values.
  2. The client does not copy the experience of the old local player. This is also true for a change
     of the dimension and for the game rule `keep_inventory`. The server sends a new
     `set_experience` packet (`experience.md`, XP-DRP-006 and XP-NET-002).
  3. When the client enters the configuration phase or disconnects, it discards the local player
     with its experience.
- **Postconditions:**
  - No level, progress, total or priority window of the old local player stays after one of these
    events.
  - Until the server sends `set_experience`, a survival player without waypoints sees an empty
    experience bar and no level number.

Provenance: `source_suggested_black_box_confirmed` (CXH-EXP-006) for a `respawn` packet that changes
the dimension. `source_suggested` for the other events. Kind: semantic. Confidence: high for the
confirmed part, and medium for the other events.

---

## 5. Experience orb visuals

### CXH-ORB-001: Texture, grid layout and icon tier map

- **Observer:** a player in normal play who sees orbs of different values.
- **Inputs:** the orb value `v`.
- **Behavior:**
  1. The client uses the texture `assets/minecraft/textures/entity/experience/experience_orb.png`.
     It is a grid of 4 × 4 cells of 16 × 16 px.
  2. The icon tier is the tier of the highest threshold that `v` reaches. The table gives the cell
     of each tier and its range on the U and V axes. The column and the row start at the top left:

| Threshold | Icon tier | Cell (column, row) | U range | V range |
|-----------|-----------|--------------------|---------|---------|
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

- **Postconditions:**
  - The 11 icon tiers match the 11 value tiers of `experience.md`, XP-VAL-001.
  - Each value below 3, also a negative value, has the icon tier 0.
  - No orb value selects one of the last 5 cells of the grid.

Provenance: `source_suggested_black_box_confirmed` for the texture (client jar) and for the
thresholds 3, 7, 73 and 617 (CXH-EXP-007). `source_suggested` for the other thresholds and for the
cell of each tier. Kind: layout. Confidence: medium.

### CXH-ORB-002: Colour cycle and opacity

- **Observer:** a player in normal play who watches an orb over time.
- **Inputs:** the orb age `a`.
- **Behavior:**
  1. The client multiplies the texture by a tint. Each channel is an integer in `0..=255`, and the
     sine takes radians:

| Channel | Value | Range |
|---------|-------|-------|
| red | `trunc((sin(a / 2) + 1) × 127.5)` | `0..=255` |
| green | `255` | `255` |
| blue | `trunc((sin(a / 2 + 4π / 3) + 1) × 25.5)` | `0..=51` |
| alpha | `128` | `128` |

  2. The client draws the orb with a translucent blend. Thus the orb is half transparent.
- **Postconditions:**
  - The orb changes between green and yellow in a smooth cycle.
  - The period of the cycle is `4π` client ticks, which is 0.63 seconds at 20 ticks per second.

Provenance: `source_suggested_black_box_confirmed` for the change of the red, green and blue
channels over time (CXH-EXP-007). `source_suggested` for the exact formulas and for the alpha. `design`
for the exact sine (CXH-DEV-003). Kind: layout; deviation for the sine. Confidence: medium.

### CXH-ORB-003: Billboard transform, quad geometry, light and shadow

- **Observer:** a player in normal play who looks at an orb from different angles and light levels.
- **Inputs:**
  - the interpolated position of the orb;
  - the orientation of the active camera;
  - the light at the light probe of the orb;
  - the cell of CXH-ORB-001 and the tint of CXH-ORB-002.
- **Behavior:**
  1. The orb is one quad. The client applies these transforms to it, from the interpolated position:
     1. a move of `(0.0, +0.1, 0.0)` blocks in the world;
     2. a rotation to the orientation of the active camera, thus the quad is a billboard;
     3. a scale of `0.3` on each axis.
  2. Before the transforms, the quad is in the plane `z = 0.0`. It goes from `x = −0.5` to `x = 0.5`
     and from `y = −0.25` to `y = 0.75`.
  3. The cell of the texture covers the quad. The top edge of the cell is at `y = 0.75`, and its
     left edge is at `x = −0.5`.
  4. The normal of the quad is `(0.0, 1.0, 0.0)` before the transforms. The quad has no red overlay.
  5. The block light of the orb is the block light at the light probe plus 7, limited to `0..=15`.
     The sky light is the sky light of an entity (`client-entity-render.md`, CEREN-SURF-003).
  6. The orb has a ground shadow with the radius `0.15` blocks and the strength `0.75`.
- **Postconditions:**
  - The quad measures 0.3 × 0.3 blocks in the world.
  - An orb in a place without block light and sky light has the block light 7. Thus it stays
    visible.

Provenance: `source_suggested_black_box_confirmed` for the visible orb in the dark (CXH-EXP-007).
`source_suggested` for the exact geometry, light and shadow values. Kind: layout. Confidence:
medium.

---

## 6. Intentional deviations

### CXH-DEV-001: The stored progress and the fill width stay in range

- **Rule:** CXH-NET-001, step 2, and CXH-BAR-003.
- **Reference:** the vanilla client stores the progress field as it arrives. The fill width has no
  upper limit. For the progress 1.0, the fill is 183 GUI units wide and goes 1 GUI unit past the
  background. A greater progress gives a wider fill. The client also compares the raw values for the
  priority window. Thus a change from 1.0 to 1.5 starts the window, and each NaN counts as a change.
- **Reason:** a fill must not go past its background when a server sends a progress out of range.
  One normalization at the packet gives each reader of the progress a value in `0.0..=1.0`.
- **Visible to the client:** yes, but only when a server sends NaN, a progress below 0.0 or a
  progress of 1.0 or more. The fill then ends at the edge of the bar. With waypoints, the experience
  bar can also stay away where the reference shows it. For a progress from 0.0 to less than 1.0, the
  result is the same.
- **Bug reference:** none.
- **Test:** a differential test ignores the fill width for a progress of 1.0 or more. It ignores the
  priority window when a progress field is NaN, below 0.0, or 1.0 or more.

### CXH-DEV-002: The first packet never starts the priority window, and the next change always does

- **Rule:** CXH-NET-001, steps 3 and 4.
- **Reference:** in the vanilla client, the first change of the progress of a local player does not
  start the priority window. A first packet with the progress 0.0 changes nothing. Thus the first
  gain after that packet does not start the window.
- **Reason:** the first gain of a player must show the experience bar. This must not depend on the
  progress in the first packet.
- **Visible to the client:** yes. A player with waypoints joins with the progress 0.0 and then gains
  experience. The player sees the experience bar for 100 client ticks. In the reference, the locator
  bar stays.
- **Bug reference:** none.
- **Test:** a differential test has a first packet with the progress 0.0. It ignores the shared bar
  for 100 client ticks after the first gain.

### CXH-DEV-003: The colour of the orb uses the exact sine

- **Rule:** CXH-ORB-002, step 1.
- **Reference:** the vanilla client uses an approximation of the sine.
- **Reason:** the colour has no effect on the game state, and the difference is not visible.
- **Visible to the client:** yes. The red or the blue channel differs by 1 of 255 at most.
- **Bug reference:** none.
- **Test:** a differential test accepts a difference of 1 in the red and the blue channel of the tint.

---

## 7. Known vanilla quirks

None.

---

## 8. Experiments

Each experiment runs on the vanilla client. Some steps need a value that the server does not send.
For these steps, a proxy between the client and the server changes, adds or drops `set_experience`
packets.

### CXH-EXP-001: Experience bar and level number layout

1. Start a survival world with a player at the level 0 and the progress 0.0. Use no waypoints and no
   vehicle.
2. Capture the window at the GUI scale 2.
3. Give the player the level 12 and the progress 0.5.
4. Capture the window at the GUI scale 2.

Result: the bar is at the position of CXH-BAR-001. It is 2 GUI units above the hotbar and 1 GUI unit
below health row 0. The text "12" is centred with its top edge at `H − 35`, and it covers the top of
the bar. Its colour is `#FF80FF20`. Its outline is `#FF000000` in four directions, with no diagonal
copy and no drop shadow.

### CXH-EXP-002: Fill width truncation and boundaries

1. Place a survival player at the level 0 with no waypoints.
2. Set the progress to `0.0`, `1.0 / 7.0`, `6.0 / 7.0` and `182.0 / 183.0`, one after the other.
3. Capture the window at the GUI scale 2 after each value.
4. Count the columns of the fill in GUI units.

Result: the fill has 0, 26, 156 and 182 columns.

### CXH-EXP-003: Priority in the shared bar and the level number

1. Place a survival player at the level 5. Give a pig near the player the attribute
   `waypoint_transmit_range`, so that the client has a waypoint.
2. Change the progress with a small gain of experience.
3. Capture the window at once, and again 110 client ticks later.
4. Remove the waypoint. Ride a horse with a saddle.

Result: before the gain, the locator bar shows. The number 5 is over the bar, and the waypoint icon
is over the number. After the gain, the experience bar shows. After 110 client ticks, the locator
bar shows again. On the horse, the vehicle jump bar replaces the experience bar, and the number 5
stays.

### CXH-EXP-004: Game mode, F1 and screen visibility

1. Set the player to the level 10 in survival mode.
2. Press F1. Press F1 again.
3. Open the chat screen. Close it.
4. Change to adventure mode, then to creative mode and then to spectator mode.

Result: the bar and the number show in survival mode and in adventure mode. They also show behind
the chat screen. They do not show while the HUD is hidden, in creative mode or in spectator mode.

### CXH-EXP-005: `set_experience` without progress change

1. Give the client a waypoint, so that the locator bar shows.
2. Send a `set_experience` packet that changes the level and the total and keeps the progress.

Result: the level number changes at once. The locator bar stays.

### CXH-EXP-006: Dimension change without `set_experience`

1. Give a survival player a level above 0 and a progress above 0.0.
2. Drop each `set_experience` packet in the proxy.
3. Move the player to the nether.
4. Let the packets pass again.

Result: after the move, the bar is empty and no level number shows. They show the values of the
server when the packet arrives.

### CXH-EXP-007: Experience orb size, colour and light

1. Make a closed room of obsidian with the block light 0 and the sky light 0.
2. Summon orbs with the values `1`, `2`, `3`, `7`, `17`, `37`, `73`, `149`, `307`, `617`, `1237` and
   `2477`.
3. Capture the window, and compare the outer size of the orbs.
4. Capture an orb of the value `37` in four frames.

Result: all the orbs are visible in the dark. The orbs have five outer sizes, and the size increases
at the values 3, 7, 73 and 617. The red, green and blue channels of the orb of step 4 change between
the frames. The captures do not show the inner part of an orb. Thus they do not separate two icon
tiers of the same outer size.

### CXH-EXP-008: Levels below 0

1. Place a survival player with no waypoints and no vehicle.
2. Send `set_experience` packets with the progress 0.5 and the levels `12`, `0`, `−1`, `−3`, `−4`
   and `−5`, one after the other.
3. Capture the window after each packet.

Result: the bar shows for the levels 12, 0, −1 and −3. It does not show for the levels −4 and −5.

---

## 9. Unresolved

None.
