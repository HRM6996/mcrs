# Utility hotkeys, F3 chords, and screenshots of the client: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states the behaviour of the utility keys, the debug modifier chords, and the screenshot capture of the client. It defines dispatch order, suppression rules, preconditions, permission checks, and chat feedback for each action. It cross-references rules that other client specifications already define.

## 0. Conventions

### 0.1 Terms

- **Debug modifier**: the key binding `key.debug.modifier`, "Debug Modifier Key". Its default key is F3.
- **Debug overlay**: the text overlay over the world that the key binding `key.debug.overlay`, "Toggle Overlay", shows and hides. Its default key is F3.
- **Debug chord**: a key press that occurs while the debug modifier is down and that triggers a debug action.
- **Consumed flag**: a client flag that records whether the current press of the debug modifier triggered a debug chord.
- **Global utility key**: a key that acts before an open screen receives key input, when the debug modifier is not down. Examples are `key.fullscreen` and `key.screenshot`.
- **Hidden HUD**: the state that `key.toggleGui` turns on and off (`client-health-hud.md`, section 0.1).
- **Reduced debug state**: the state in which the client restricts coordinate and debug data (`client-crosshair.md`, CHR-SRC-002).
- **Debug profile file**: the file `debug-profile.json` in the game directory of the client (`client-crosshair.md`, CHR-SRC-003).
- **Debug feedback message**: a client system message added to chat with the prefix `debug.prefix`, `"[Debug]:"`, in bold yellow (`FFFF55`), followed by one space and the message body.
- **Screen**: an open GUI screen (`client-widget.md`, section 0.1). **No screen** means the player is in a world with no screen open.
- **In-game world**: the state in which a local player and a loaded world exist on the client.
- **Local player**, **camera entity**, **camera mode**: as `client-camera.md`, section 0.1, defines them.
- **Edit box**, **edit mode**: as `client-edit-box.md`, section 0.1, defines them.
- **Focused edit box**: an edit box on the open screen that is active, focused, editable, and in edit mode.
- **Options file**: `options.txt` in the game directory of the client (`client-menu.md`, section 0.1).
- **Game directory**: the directory in which the client stores its options, debug profile, and screenshots.
- **Key press** and **key repeat**: a key press is the initial down event for a key. A key repeat is a repeated down event generated while the key stays down.

### 0.2 Provenance, kind, and observer

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`, section "Semantics, not accidents". The language keys and their English texts are in `assets/minecraft/lang/en_us.json` of the client jar.

The observer of each rule is a player in normal play who presses the key and checks the world, the GUI, the clipboard, the chat log, the options file, or the screenshot file, unless the rule states another observer.

Each rule in this document that cites a packet id takes that id from `assets/mcrs/reports/packets.json` (`black_box_confirmed` for the packet id). Each rule without a run against the game keeps the label `source_suggested`.

### 0.3 ID prefixes

| Prefix | Subject |
|--------|---------|
| `CUH-CTX` | input contexts and dispatch priority |
| `CUH-F3` | debug modifier chord dispatch, consumed flag, suppression, and feedback |
| `CUH-KEY` | individual utility keys and debug chord actions |
| `CUH-SHOT` | F2 screenshot capture |
| `CUH-EXP` | experiments |
| `CUH-DEV` | intentional deviations |

### 0.4 Scope

In scope:

- dispatch order and suppression rules for utility keys and debug modifier chords;
- the keys `F1` and `F4`;
- the debug chords `F3+A`, `F3+B`, `F3+C` (copy location only), `F3+D`, `F3+G`, `F3+I`, `F3+N`, `F3+P`, `F3+T`, and `F3+F6`;
- screenshot capture with `F2`;
- cross-references to utility keys and debug chords specified in other documents.

Out of scope:

- Narrator toggle (`Ctrl+B` / `Cmd+B`).
- Technical profiling and debug shortcuts (`F3+1`, `F3+2`, `F3+3`, `F3+4`, `F3+L`, `F3+S`, `F3+V`, `F3+X`, and manual crash on held `F3+C`).
- Help shortcut (`F3+Q`).
- Movement, combat, and inventory key bindings, and the key-binding settings screen.
- `keybind` text component substitution.

### 0.5 Cross-references

This document does not duplicate rules for the keys below.

| Key | Binding id | Action | Specification |
|-----|-----------|--------|---------------|
| `F3` | `key.debug.overlay` | toggle the debug overlay | `client-menu.md`, section 0.1; `client-crosshair.md`, CHR-SRC-003 |
| `F5` | `key.togglePerspective` | cycle the camera mode | `client-camera.md`, CCAM-VIEW-001 |
| `F11` | `key.fullscreen` | toggle fullscreen | `client-menu.md`, MENU-DISP-005 |
| `F3+F4` | `key.debug.switchGameMode` | open the game mode switcher | `client-game-mode-switcher.md`, CGMS-ENT-001 to CGMS-LAY-003; `command-permissions.md`, PERM-LEVEL-003 |
| `F3+H` | `key.debug.showAdvancedTooltips` | toggle advanced tooltips | `client-debug-keys.md`, `CDBG-KEY-001` to `CDBG-MSG-002` |
| `F3+Esc` | `key.debug.modifier` + Escape | open pause screen with no menu | `client-menu.md`, MENU-PAUSE-007, MENU-PAUSE-008, MENU-PAUSE-010, MENU-DEV-015 |

### 0.6 Constants

| Key / Value | Default / Format | Rule |
|-------------|------------------|------|
| `key.toggleGui` | `F1` | CUH-KEY-001 |
| `key.screenshot` | `F2` | CUH-SHOT-001 |
| `key.debug.modifier` | `F3` | CUH-F3-001 |
| `key.debug.overlay` | `F3` | CUH-F3-001 |
| `key.toggleSpectatorShaderEffects` | `F4` | CUH-KEY-002 |
| `key.debug.reloadChunk` | `F3+A` | CUH-KEY-003 |
| `key.debug.showHitboxes` | `F3+B` | CUH-KEY-004 |
| `key.debug.copyLocation` | `F3+C` | CUH-KEY-005 |
| `key.debug.clearChat` | `F3+D` | CUH-KEY-006 |
| `key.debug.showChunkBorders` | `F3+G` | CUH-KEY-007 |
| `key.debug.showAdvancedTooltips` | `F3+H` | `client-debug-keys.md` (`CDBG-TIP-002`) |
| `key.debug.copyRecreateCommand` | `F3+I` | CUH-KEY-008 |
| `key.debug.spectate` | `F3+N` | CUH-KEY-009 |
| `key.debug.focusPause` | `F3+P` | CUH-KEY-010 |
| `key.debug.reloadResourcePacks` | `F3+T` | CUH-KEY-011 |
| `key.debug.debugOptions` | `F3+F6` | CUH-KEY-012 |
| Screenshot directory | `<game directory>/screenshots` | CUH-SHOT-002 |
| Screenshot filename pattern | `yyyy-MM-dd_HH.mm.ss` (with `_2`, `_3`, ... before `.png` on collision) | CUH-SHOT-002 |
| `advancedItemTooltips` default | `false` | `client-debug-keys.md` (`CDBG-TIP-001`) |
| `pauseOnLostFocus` default | `true` | CUH-KEY-010 |

---

## 1. Input contexts and dispatch priority

### CUH-CTX-001: Keyboard dispatch order

- **Observer:** a player who presses a key in a world, on a menu screen, in chat, or on the title screen.
- **Inputs:** a keyboard event (key press, key repeat, or key release), the open screen (if any), and the state of the debug modifier.
- **Behavior:** on each keyboard event for the game window, the client processes handlers in this order:
  1. For a key press (not a key repeat), check global utility keys (`key.fullscreen`, `key.screenshot`) when the debug modifier is not down. If a global utility key matches, run its action and stop.
  2. If a screen is open, pass the event to the open screen. If the screen consumes the event, stop. For a key release of the debug modifier that the screen consumes, reset the consumed flag to `false`.
  3. Update the debug overlay toggle rule of CUH-F3-001.
  4. On a key release, mark the physical key as released for gameplay key bindings and stop.
  5. On a key press or key repeat, if no screen is open, or if the open screen is the pause screen with no menu or the game mode switcher, and the key is Escape, handle pause (`client-menu.md`, MENU-PAUSE-001 and MENU-PAUSE-007). Set the consumed flag when the debug modifier is down.
  6. Otherwise, if the debug modifier is down, test the debug chords of section 3 (CUH-F3-002).
  7. If no screen is open and step 5 or step 6 triggered a debug action, suppress the gameplay key binding for that key (CUH-F3-002). Otherwise, if no screen is open, forward the key press to gameplay key bindings.
  8. If a screen is open and the key matches the debug modifier, mark the debug modifier as down only if step 5 and step 6 did not trigger a debug action.
- **Postconditions:**
  - Global utility keys (`F2`, `F11`) work in a world, on every screen, on the title screen, and while an edit box has focus, except while the debug modifier is down.
  - A screen that consumes a key (such as Escape, `E` to close an inventory, or `F4` in the game mode switcher) prevents a debug chord from running for that event.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: CUH-EXP-01, CUH-EXP-02.

### CUH-CTX-002: Context matrix for utility keys and debug chords

- **Observer:** a player who presses each key in each context.
- **Behavior:** the table below lists whether each action runs when no screen consumes the key event first:

| Key | In world (no screen) | Pause screen (with or without menu) | Container / menu screen | Open chat (edit box focused) | Title screen |
|-----|---------------------|-------------------------------------|-------------------------|------------------------------|--------------|
| `F1` | yes | no | no | no | no |
| `F2` | yes | yes | yes | yes | yes |
| `F4` | yes | no | no | no | no |
| `F3+A` | yes | yes | yes | yes | yes (no world chunks) |
| `F3+B` | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | no |
| `F3+C` | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | no |
| `F3+D` | yes | yes | yes | yes | yes |
| `F3+G` | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | no |
| `F3+H` | yes | yes | yes | yes | yes |
| `F3+I` | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | yes (if reduced debug off) | no |
| `F3+N` | yes (permission check) | yes (permission check) | yes (permission check) | yes (permission check) | error message |
| `F3+P` | yes | yes | yes | yes | yes |
| `F3+T` | yes | yes | yes | yes | yes |
| `F3+F4` | yes | no | no | no | no |
| `F3+F6` | yes | yes (if screen allows interrupt) | yes (if screen allows interrupt) | yes (if screen allows interrupt) | yes |

- **Postconditions:**
  - `F1` and `F4` are gameplay key bindings and run only when no screen is open and the player is in a world.
  - Printable letter keys do not cause an edit box key-press handler to consume the event. Therefore, `F3` chords with letter keys still run while chat or a text field is open. CUH-F3-002 and CUH-DEV-001 state the text-input rule.
  - `F3+F6` can interrupt an open screen only when that screen allows closing with Escape and the client is not tearing down the current world.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: CUH-EXP-01, CUH-EXP-02, CUH-EXP-10.

---

## 2. Debug modifier chord dispatch and feedback

### CUH-F3-001: Consumed flag and debug overlay toggle

This rule generalizes `client-debug-keys.md`, `CDBG-KEY-001` and `CDBG-KEY-003`, to the remaining debug chords in section 3; `client-debug-keys.md` remains the normative source for `F3+H`, chord press/repeat handling, and modifier-release suppression.

- **Observer:** a player who presses and releases the debug modifier alone or with another key.
- **Inputs:** whether `key.debug.modifier` and `key.debug.overlay` are bound to the same key, the key event action, and the consumed flag.
- **Behavior:**
  1. When `key.debug.modifier` and `key.debug.overlay` are bound to the same key (the default, `F3`):
     - The debug overlay toggles on the **release** of that key, not on its press.
     - If the consumed flag is `true` on release, the client resets the consumed flag to `false` and does **not** toggle the debug overlay.
     - If the consumed flag is `false` on release, the client toggles the debug overlay.
     - When a debug chord runs while the modifier is down, the client sets the consumed flag to `true`.
  2. When `key.debug.modifier` and `key.debug.overlay` are bound to different keys:
     - The debug overlay toggles on the initial **press** of `key.debug.overlay`.
     - Debug chords do not change the consumed flag for the debug overlay.
- **Postconditions:**
  - Pressing and releasing `F3` alone toggles the debug overlay.
  - Pressing `F3`, pressing `B`, releasing `B`, and releasing `F3` toggles entity hitboxes and leaves the debug overlay unchanged.
  - Holding `F3` and pressing two chords before releasing `F3` runs both chords and leaves the debug overlay unchanged.
  - If `key.debug.modifier` has no bound key, no debug chord triggers.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `F3` release opens/closes overlay; `F3+B` and `F3+G` run without toggling overlay). Kind: semantic. Confidence: high. Experiment: CUH-EXP-01.

### CUH-F3-002: Suppression of gameplay bindings and text input

For `F3+H`, see `client-debug-keys.md`, `CDBG-KEY-002` and `CDBG-DEV-001` (note: `CDBG-KEY-002`, step 4, lets the focused text field receive the character in vanilla, whereas CUH-DEV-001 records the proposed suppression for matched chords in mcrs).

- **Observer:** a player who presses a debug chord while in a world or while an edit box is focused.
- **Inputs:** a key press or key repeat that triggers a debug chord in section 3.
- **Behavior:**
  1. While the debug modifier is down, global utility keys (`F2`, `F11`) do not act.
  2. When a debug chord matches on a key press or key repeat, the client suppresses the ordinary gameplay key binding for that second key. For example, pressing `F3+D` with `D` bound to strafe right does not start movement to the right.
  3. While the debug modifier is down and the key press matches a debug chord, the client must also suppress the character event that the same physical key generates, so no letter is inserted into a focused edit box (CUH-DEV-001).
  4. When a chord's precondition fails:
     - For `F3+I`, `F3+N`, `F3+F4`, and `F3+F6`, the chord still counts as matched: it sets the consumed flag and suppresses the gameplay key binding.
     - For `F3+B`, `F3+G`, and `F3+C`, when there is no local player or the reduced debug state is on, the chord does not match: it does not set the consumed flag and does not suppress the gameplay key binding.
- **Postconditions:**
  - Pressing `F3+A` does not start movement to the left.
  - Pressing `F3+D` while the chat screen is open clears the chat messages and does not insert `d` into the chat input box (CUH-DEV-001).
  - Pressing `F3+B` while reduced debug info is on does not toggle hitboxes and does not set the consumed flag.

Provenance: `source_suggested` for steps 1, 2, and 4; `design` for step 3 (CUH-DEV-001). Kind: semantic; deviation for step 3. Confidence: medium. Experiment: CUH-EXP-02.

### CUH-F3-003: Debug feedback message format

Shared format is defined in `client-debug-keys.md`, `CDBG-MSG-001` and `CDBG-MSG-002`; this rule applies that same format to the remaining debug chords in section 3.

- **Observer:** a player who triggers a debug chord and reads the chat log.
- **Behavior:**
  1. Every debug chord feedback message consists of the translation `debug.prefix` (`"[Debug]:"`) in bold yellow (`FFFF55`), followed by one space, followed by the message body in default formatting.
  2. The client adds the message locally to the chat log as a client system message. It does not send the message to the server.
- **Postconditions:**
  - A player with no server connection or on a server with chat restrictions still sees the debug feedback message in the local chat log.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `[System] [CHAT] [Debug]: ...` prefix and text confirmed for `F3+A/B/G/H/P`). Kind: semantic. Confidence: high. Experiment: CUH-EXP-03.

### CUH-F3-004: Debug entry toggle statuses

- **Observer:** a player who toggles a debug entry (`entity_hitboxes` or `chunk_borders`) with the debug overlay visible or hidden, and restarts the client.
- **Inputs:** the current status of the entry in the debug profile (`alwaysOn`, `inOverlay`, or `never`), and whether the debug overlay is currently visible.
- **Behavior:** when a debug chord toggles a debug entry, the client computes the new status as follows:
  1. `alwaysOn` becomes `never` (result: hidden).
  2. `inOverlay` becomes `never` (result: hidden) if the debug overlay is visible, or `alwaysOn` (result: shown) if the debug overlay is hidden.
  3. `never` (or absent) becomes `inOverlay` (result: shown) if the debug overlay is visible, or `alwaysOn` (result: shown) if the debug overlay is hidden.
  4. The client clears the active preset profile name and writes the updated statuses to the debug profile file.
  5. When the reduced debug state is on, an entry restricted by reduced debug info is not active even if its stored status is `alwaysOn` or `inOverlay`.
- **Postconditions:**
  - The entry is visible when its status is `alwaysOn`, or when its status is `inOverlay` and the debug overlay is visible, provided the reduced debug state is off.
  - The stored status persists across client restarts in `debug-profile.json`.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `debug-profile.json` records `minecraft:chunk_borders: "alwaysOn"` and `minecraft:entity_hitboxes: "never"`). Kind: semantic. Confidence: high. Experiment: CUH-EXP-04.

---

## 3. Utility and debug chord actions

### CUH-KEY-001: Toggle HUD (`F1`)

- **Observer:** a player in a world who presses `F1` (`key.toggleGui`, "Toggle GUI").
- **Inputs:** a press of `key.toggleGui` while no screen is open and the player is in a world.
- **Behavior:**
  1. Each press or queued click of `key.toggleGui` inverts the hidden HUD flag.
  2. The flag starts `false` (HUD visible) when the client starts. It is not saved to the options file.
  3. While the hidden HUD flag is `true`:
     - The client does not draw the HUD elements listed in `client-health-hud.md` (hotbar, bars, effects, boss bar, crosshair, scoreboard, overlay message, title, chat, tab list, subtitles, demo overlay, camera overlays).
     - The client does not draw the first-person hand and held item (`client-camera.md`, CCAM-VIEW-002, step 6).
     - The client does not draw the 3D crosshair (`client-crosshair.md`, CHR-SHOW-003).
     - The client does not draw the block selection outline.
     - The client still draws the sleep overlay.
     - If an in-game UI screen is open while the hidden HUD flag is `true`, the client still draws the subtitle overlay.
  4. The hidden HUD flag does not prevent opening screens such as chat, inventory, or pause.
  5. On a press of `key.toggleGui` in spectator mode, the flag toggles in the same way. The hand is already hidden in spectator mode (CCAM-VIEW-002, step 6).
- **Postconditions:**
  - Pressing `F1` once hides the HUD, crosshair, first-person hand, and block outline. Pressing `F1` again shows them.
  - Opening the pause screen or chat screen while the HUD is hidden still shows that screen.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `F1` hides HUD/hand/outline, chat screen still renders). Kind: semantic. Confidence: high. Experiment: CUH-EXP-05.

### CUH-KEY-002: Toggle spectator shader effects (`F4`)

- **Observer:** a player in spectator mode who spectates a mob that has a camera post-effect shader.
- **Inputs:** a press of `key.toggleSpectatorShaderEffects` ("Toggle Spectator Shader Effects", default `F4`) while no screen is open and the player is in a world.
- **Behavior:**
  1. Each press inverts an active flag for the spectated entity post-effect shader.
  2. When the camera entity changes in first person, the client sets the shader according to the camera entity type:
     - creeper: `minecraft:creeper`;
     - spider: `minecraft:spider`;
     - enderman: `minecraft:invert`;
     - any other entity, or no entity: clears the shader and sets the active flag to `false`.
  3. Selecting a camera entity with a shader sets the active flag to `true`.
  4. Switching between first person and third person checks the camera entity again: third person clears the shader (`null`).
  5. The shader applies only when a shader is set and the active flag is `true`.
- **Postconditions:**
  - While spectating a creeper, spider, or enderman in first person, pressing `F4` turns off the post-effect shader. Pressing `F4` again turns it back on.
  - While not spectating one of those mobs, pressing `F4` has no visible effect.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: CUH-EXP-06.

### CUH-KEY-003: Reload chunks (`F3+A`)

- **Observer:** a player who presses `F3+A` (`key.debug.reloadChunk`, "Reload Chunks").
- **Preconditions:** debug modifier down; no screen consumed the key. No player or reduced-debug-info check applies.
- **Behavior:**
  1. The client marks all loaded chunk sections for rebuild so their chunk meshes reload.
  2. The client adds the debug feedback message `debug.reload_chunks.message` (`"Reloading all chunks"`).
- **Postconditions:**
  - Loaded chunks rebuild without disconnecting from the server or requesting new chunk packets.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `[Debug]: Reloading all chunks`). Kind: semantic. Confidence: high. Experiment: CUH-EXP-03.

### CUH-KEY-004: Toggle entity hitboxes (`F3+B`)

- **Observer:** a player who presses `F3+B` (`key.debug.showHitboxes`, "Show Hitboxes").
- **Preconditions:** debug modifier down; a local player exists; the reduced debug state is off (`CHR-SRC-002`).
- **Behavior:**
  1. The client toggles the debug entry `entity_hitboxes` according to CUH-F3-004.
  2. If the new result is shown, the client adds the debug feedback message `debug.show_hitboxes.on` (`"Hitboxes: shown"`).
  3. If the new result is hidden, the client adds the debug feedback message `debug.show_hitboxes.off` (`"Hitboxes: hidden"`).
- **Postconditions:**
  - While reduced debug info is on, the key does nothing and shows no message.
  - When shown, the client draws entity hitbox debug lines in the world.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `[Debug]: Hitboxes: shown/hidden` and white hitbox on pig). Kind: semantic. Confidence: high. Experiment: CUH-EXP-04.

### CUH-KEY-005: Copy location (`F3+C`)

- **Observer:** a player who presses `F3+C` (`key.debug.copyLocation`, "Copy Location").
- **Preconditions:** debug modifier down; a local player exists; the reduced debug state is off (`CHR-SRC-002`).
- **Behavior:**
  1. The client adds the debug feedback message `debug.copy_location.message` (`"Copied location to clipboard"`).
  2. The client formats a teleport command using the root locale (`.` as decimal separator) and copies it to the system clipboard:
     ```
     /execute in <dimension> run tp @s <x> <y> <z> <yaw> <pitch>
     ```
  3. `<dimension>` is the identifier of the local player's current dimension (for example `minecraft:overworld`).
  4. `<x>`, `<y>`, `<z>`, `<yaw>`, and `<pitch>` are the local player's current coordinates, yaw, and pitch, each formatted with exactly two digits after the decimal point (`%.2f`).
- **Postconditions:**
  - The clipboard holds the formatted `/execute` command.
  - While reduced debug info is on, the key does nothing, does not change the clipboard, and shows no message.
  - Holding `F3+C` is excluded from this specification (section 0.4).

Provenance: `source_suggested`. Kind: semantic. Confidence: high. Experiment: CUH-EXP-07.

### CUH-KEY-006: Clear chat (`F3+D`)

- **Observer:** a player who presses `F3+D` (`key.debug.clearChat`, "Clear Chat").
- **Preconditions:** debug modifier down; no screen consumed the key. No player or reduced-debug-info check applies.
- **Behavior:**
  1. The client flushes pending queued chat messages, clears the pending message deletion queue, clears the displayed wrapped chat lines, and clears the stored chat message list.
  2. The client keeps the sent-message history (the inputs recalled with Up and Down) and the command history (`command_history.txt`).
  3. The client adds no chat feedback message.
- **Postconditions:**
  - The chat log is empty immediately after pressing `F3+D`.
  - Pressing Up in the chat input box still recalls previously sent messages and commands.

Provenance: `source_suggested_black_box_confirmed` for clearing chat log (live 26.4 run, 2026-12-20); `source_suggested` for history recall. Kind: semantic. Confidence: high. Experiment: CUH-EXP-03.

### CUH-KEY-007: Toggle chunk borders (`F3+G`)

- **Observer:** a player who presses `F3+G` (`key.debug.showChunkBorders`, "Show Chunk Boundaries").
- **Preconditions:** debug modifier down; a local player exists; the reduced debug state is off (`CHR-SRC-002`).
- **Behavior:**
  1. The client toggles the debug entry `chunk_borders` according to CUH-F3-004.
  2. If the new result is shown, the client adds the debug feedback message `debug.chunk_boundaries.on` (`"Chunk borders: shown"`).
  3. If the new result is hidden, the client adds the debug feedback message `debug.chunk_boundaries.off` (`"Chunk borders: hidden"`).
- **Postconditions:**
  - While reduced debug info is on, the key does nothing and shows no message.
  - When shown, the client draws chunk boundary debug lines around the player's current chunk.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `[Debug]: Chunk borders: shown/hidden` and yellow/blue/red borders rendered). Kind: semantic. Confidence: high. Experiment: CUH-EXP-04.

### CUH-KEY-008: Copy targeted block or entity data (`F3+I` and `Shift+F3+I`)

- **Observer:** a player who targets a block or an entity and presses `F3+I` or `Shift+F3+I` (`key.debug.copyRecreateCommand`, "Copy Data").
- **Preconditions:** debug modifier down; a local player exists; the reduced debug state is off (`CHR-SRC-002`). If the precondition fails, no copy occurs, but the chord still counts as matched (CUH-F3-002, step 4).
- **Behavior:**
  1. If the player targets neither a block nor an entity, the client copies nothing and adds no message.
  2. Let `includeNbt` be `true` when the local player has permission level `gamemasters` or higher (`command-permissions.md`, PERM-LEVEL-003), else `false`.
  3. Let `fromServer` be `true` when `Shift` is **not** down, else `false`.
  4. **Targeted block** at integer coordinates `(x, y, z)` with block state `state`:
     - Serialize `state` as block identifier followed by non-default properties in brackets (when any).
     - If `includeNbt` is `true` and `fromServer` is `true`: send `minecraft:block_entity_tag_query` to the server with a new transaction id and `(x, y, z)`. When `minecraft:tag_query` arrives with the matching transaction id, format `/setblock <x> <y> <z> <state><snbt>` (omitting `<snbt>` if the tag is absent), copy it to the clipboard, and add `debug.inspect.server.block` (`"Copied server-side block data to clipboard"`).
     - If `includeNbt` is `true` and `fromServer` is `false`: read the client-side block entity data without metadata (if the block has a block entity), format `/setblock <x> <y> <z> <state><snbt>` (omitting `<snbt>` if absent), copy it to the clipboard, and add `debug.inspect.client.block` (`"Copied client-side block data to clipboard"`).
     - If `includeNbt` is `false`: format `/setblock <x> <y> <z> <state>` with no NBT, copy it to the clipboard, and add `debug.inspect.client.block`.
  5. **Targeted entity** with type identifier `id` and position `(x, y, z)`:
     - Format `x`, `y`, and `z` in the root locale with exactly two digits after the decimal point (`%.2f`).
     - If NBT data is included, remove the keys `UUID` and `Pos` from the compound tag before formatting it as SNBT, and append one space followed by the SNBT.
     - If `includeNbt` is `true` and `fromServer` is `true`: send `minecraft:entity_tag_query` to the server with a new transaction id and the entity network id. When `minecraft:tag_query` arrives with the matching transaction id, copy `/summon <id> <x> <y> <z> <snbt>` (or without `<snbt>` if absent) to the clipboard, and add `debug.inspect.server.entity` (`"Copied server-side entity data to clipboard"`).
     - If `includeNbt` is `true` and `fromServer` is `false`: read the client-side entity data without the entity id, copy `/summon <id> <x> <y> <z> <snbt>` to the clipboard, and add `debug.inspect.client.entity` (`"Copied client-side entity data to clipboard"`).
     - If `includeNbt` is `false`: copy `/summon <id> <x> <y> <z>` with no NBT to the clipboard, and add `debug.inspect.client.entity`.
- **Postconditions:**
  - The client keeps only one pending tag-query callback at a time. A new query replaces the previous pending transaction callback.
  - A player below `gamemasters` permission never sends a tag-query packet and always gets client-side data without NBT.

Provenance: `source_suggested` (`black_box_confirmed` for the packet ids `minecraft:block_entity_tag_query`, `minecraft:entity_tag_query`, and `minecraft:tag_query` in `assets/mcrs/reports/packets.json`). Kind: semantic; wire for the tag-query packets. Confidence: medium. Experiment: CUH-EXP-08.

### CUH-KEY-009: Cycle between Spectator and previous game mode (`F3+N`)

- **Observer:** a player who presses `F3+N` (`key.debug.spectate`, "Cycle Spectator").
- **Preconditions:** debug modifier down; no screen consumed the key.
- **Behavior:**
  1. If there is no local player, or the local player does not have permission level `gamemasters` or higher (`command-permissions.md`, PERM-LEVEL-003), the client adds the debug feedback message `debug.creative_spectator.error` (`"Unable to switch game mode; no permission"`) and sends no packet.
  2. Otherwise, if the local player is not in `spectator` mode, the client sends `minecraft:change_game_mode` requesting `spectator`.
  3. Otherwise (the local player is in `spectator` mode), the client chooses the previous game mode recorded by the client. If no previous game mode is recorded, the fallback is `creative`. The client sends `minecraft:change_game_mode` requesting that mode.
  4. The client updates the recorded previous game mode whenever the local player's mode changes to a different mode (and on login when the server sends a previous mode).
- **Postconditions:**
  - A player in survival mode with `gamemasters` permission switches to spectator on the first press and back to survival on the second press.
  - A player who joins directly in spectator mode with no previous mode switches to creative on the first press.
  - The server applies the mode change according to `command-gamemode.md`, CMD-GM-003.

Provenance: `source_suggested_black_box_confirmed` for operator cycle survival -> spectator -> survival (live 26.4 run, 2026-12-20) and `minecraft:change_game_mode` packet id (`assets/mcrs/reports/packets.json`); `source_suggested` for unprivileged error and initial-spectator fallback. Kind: semantic; wire for `minecraft:change_game_mode`. Confidence: high. Experiment: CUH-EXP-09.

### CUH-KEY-010: Toggle pause on lost focus (`F3+P`)

- **Observer:** a player who presses `F3+P` (`key.debug.focusPause`, "Toggle Lost Focus Pause").
- **Preconditions:** debug modifier down; no screen consumed the key. No player or reduced-debug-info check applies.
- **Behavior:**
  1. The client inverts the option `pauseOnLostFocus`. Its default is `true`.
  2. The client writes the options file immediately.
  3. If the new value is `true`, the client adds the debug feedback message `debug.pause_focus.on` (`"Pause on lost focus: enabled"`).
  4. If the new value is `false`, the client adds the debug feedback message `debug.pause_focus.off` (`"Pause on lost focus: disabled"`).
- **Postconditions:**
  - When `pauseOnLostFocus` is `false`, losing window focus does not open the pause screen automatically.
  - The new value persists in `options.txt` under the key `pauseOnLostFocus`.

Provenance: `source_suggested_black_box_confirmed` (live 26.4 run, 2026-12-20: `options.txt` `pauseOnLostFocus: false -> true`, `[Debug]: Pause on lost focus: enabled`). Kind: semantic. Confidence: high. Experiment: CUH-EXP-03.

### CUH-KEY-011: Reload resource packs (`F3+T`)

- **Observer:** a player who presses `F3+T` (`key.debug.reloadResourcePacks`, "Reload Resource Packs").
- **Preconditions:** debug modifier down; no screen consumed the key. No player or reduced-debug-info check applies.
- **Behavior:**
  1. The client adds the debug feedback message `debug.reload_resourcepacks.message` (`"Reloaded resource packs"`).
  2. The client starts a resource pack reload.
- **Postconditions:**
  - Updated textures, models, sounds, and language files from active resource packs take effect after the reload completes.

Provenance: `source_suggested`. Kind: semantic. Confidence: high. Experiment: CUH-EXP-03.

### CUH-KEY-012: Open Debug Options screen (`F3+F6`)

- **Observer:** a player who presses `F3+F6` (`key.debug.debugOptions`, "Debug Options").
- **Preconditions:** debug modifier down; no screen consumed the key.
- **Behavior:**
  1. If the open screen is the Debug Options screen, the client closes it.
  2. Otherwise, if no screen is open or the open screen allows interruption (it closes on Escape), and the client is not tearing down the current world:
     - If a screen is open, the client closes it.
     - The client opens the Debug Options screen (title: `debug.options.title`, `"Debug Options"`).
  3. While the Debug Options screen is open, it pauses a local world that is not open to LAN (the default screen pause behaviour).
  4. If a debug chord toggles a debug entry while the Debug Options screen is open, the screen refreshes its option rows to show the new status.
- **Postconditions:**
  - Pressing `F3+F6` opens the Debug Options screen. Pressing `F3+F6` again or pressing Escape closes it.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: CUH-EXP-10.

---

## 4. Screenshot capture

### CUH-SHOT-001: Trigger and allowed contexts (`F2`)

- **Observer:** a player who presses `F2` (`key.screenshot`, "Take Screenshot").
- **Inputs:** a key press (not a key repeat) of `key.screenshot` while the debug modifier is not down.
- **Behavior:**
  1. `F2` is a global utility key (CUH-CTX-001, step 1). It acts in a world, with any screen open, on the title screen, and while an edit box has focus.
  2. While the debug modifier is down, `F2` does not capture a screenshot.
  3. A key repeat while `F2` stays down does not capture additional screenshots.
  4. The client captures the current full main framebuffer image, including the HUD, overlays, and any open screen.
- **Postconditions:**
  - Pressing `F2` once captures exactly one frame image.

Provenance: `source_suggested_black_box_confirmed` for repeat suppression (live 26.4 run, 2026-12-20: holding `F2` with 10 repeat messages saved 1 file); `source_suggested` for debug-modifier/title-screen cases. Kind: semantic. Confidence: high. Experiment: CUH-EXP-11.

### CUH-SHOT-002: Format, directory, and filename

- **Observer:** a user inspecting the game directory after pressing `F2`.
- **Behavior:**
  1. The client writes screenshots into `<game directory>/screenshots`, creating the directory if it does not exist.
  2. The image format is opaque PNG (alpha forced to 255 for every pixel).
  3. The base name uses the local wall-clock date and time in the pattern `yyyy-MM-dd_HH.mm.ss` (root locale).
  4. For the first file at a given timestamp, the filename is `<base>.png`.
  5. If that file already exists, the client tries `<base>_2.png`, `<base>_3.png`, and so on, using the first integer `n >= 2` for which the file does not exist.
  6. The client encodes and writes the file asynchronously off the render thread.
- **Postconditions:**
  - Two screenshots taken within the same second produce `<base>.png` and `<base>_2.png` without overwriting either file.
- **Note:** open owner decisions on screenshot destination, clipboard behaviour, directory layout, and launcher flag are listed in section 8.

Provenance: `source_suggested_black_box_confirmed` for directory, PNG format, and `_2.png` suffix (live 26.4 run, 2026-12-20: `2026-12-20_12.19.21.png` and `2026-12-20_12.19.21_2.png`). Kind: semantic. Confidence: high. Experiment: CUH-EXP-11.

### CUH-SHOT-003: Screenshot chat feedback

- **Observer:** a player who presses `F2` and reads the chat log.
- **Behavior:**
  1. When the write succeeds, the client adds the local client system message `screenshot.success` (`"Saved screenshot as %s"`). The argument is the filename (without directory path), underlined, with a click event that opens the absolute file path.
  2. When the write fails, the client adds the local client system message `screenshot.failure` (`"Couldn't save screenshot: %s"`). The argument is the failure message text.
  3. The client does not add the `[Debug]:` prefix to screenshot messages.
- **Postconditions:**
  - Clicking the underlined filename in chat opens the saved PNG file.
  - A failed write reports the error in chat and does not claim success.

Provenance: `source_suggested_black_box_confirmed` for success chat message without `[Debug]:` prefix (live 26.4 run, 2026-12-20: `Saved screenshot as 2026-12-20_12.19.21.png`); `source_suggested` for failure message. Kind: semantic. Confidence: high. Experiment: CUH-EXP-11.

---

## 5. Experiments

Partial live 26.4 runs were completed on 2026-12-20 for rules marked `source_suggested_black_box_confirmed` above (`CUH-F3-001`, `CUH-F3-003`, `CUH-F3-004`, `CUH-KEY-001`, `CUH-KEY-003`, `CUH-KEY-004`, `CUH-KEY-006`, `CUH-KEY-007`, `CUH-KEY-009`, `CUH-KEY-010`, `CUH-SHOT-001` to `CUH-SHOT-003`). Remaining steps stay `source_suggested`.

### CUH-EXP-01: Debug modifier consumed flag and overlay toggle

1. Join a world with no screen open and the debug overlay hidden.
2. Press and release `F3`. Record that the debug overlay opens.
3. Press and release `F3`. Record that the debug overlay closes.
4. Hold `F3`, press and release `B`, then release `F3`. Record that hitboxes toggle and the debug overlay stays closed.
5. Hold `F3`, press and release `B`, press and release `G`, then release `F3`. Record that both toggles ran and the debug overlay stays closed.
6. Rebind `key.debug.overlay` to a different key than `key.debug.modifier`. Press the overlay key without releasing it. Record that the debug overlay toggles on press.

Decides: CUH-CTX-001, CUH-F3-001.

### CUH-EXP-02: Gameplay suppression and edit box suppression

1. Join a world with no screen open.
2. Hold `F3` and press `A`. Record that the player does not move left.
3. Open the chat screen. Type `x`, then hold `F3` and press `D`. Record that the chat log clears and check whether `d` appears in the input box.
4. Hold `F3` and press `F2` and `F11`. Record that no screenshot saves and fullscreen does not toggle.
5. Enable reduced debug info. Hold `F3` and press `B` while `B` is bound to a gameplay action. Record that hitboxes do not toggle and check whether the gameplay binding runs.

Decides: CUH-CTX-001, CUH-CTX-002, CUH-F3-002, CUH-DEV-001.

### CUH-EXP-03: Unconditional debug chords (`F3+A`, `F3+D`, `F3+H`, `F3+P`, `F3+T`)

1. Join a world. Send one chat message so chat and history are non-empty.
2. Press `F3+A`. Record the exact chat message text and prefix colour.
3. `F3+H` is specified in `client-debug-keys.md`, `CDBG-TIP-001` and `CDBG-TIP-002`.
4. Press `F3+P`. Record the chat message text and the value of `pauseOnLostFocus` in `options.txt`.
5. Press `F3+T`. Record the chat message text and that resource packs reload.
6. Press `F3+D`. Record that the chat log is empty. Open chat and press Up. Record that the sent message is still in history.
7. Repeat steps 2 to 6 with the pause menu open, with an inventory screen open, and on the title screen (checking chat after entering a world).

Decides: CUH-F3-003, CUH-KEY-003, CUH-KEY-006, CUH-KEY-010, CUH-KEY-011.

### CUH-EXP-04: Hitboxes and chunk borders (`F3+B`, `F3+G`)

1. Join a world with reduced debug info off and the debug overlay hidden.
2. Press `F3+B`. Record the chat message, hitbox rendering, and `entity_hitboxes` in `debug-profile.json`.
3. Press `F3+G`. Record the chat message, chunk border rendering, and `chunk_borders` in `debug-profile.json`.
4. Turn the debug overlay on, reset entries to `never`, and repeat steps 2 and 3. Record that statuses become `inOverlay`.
5. Turn reduced debug info on. Press `F3+B` and `F3+G`. Record that nothing toggles and no message appears.

Decides: CUH-F3-004, CUH-KEY-004, CUH-KEY-007.

### CUH-EXP-05: Toggle HUD (`F1`)

1. Join a world in survival mode with a held item, looking at a block.
2. Press `F1`. Record that the hotbar, crosshair, held item, and block outline disappear.
3. Open chat while HUD is hidden. Record that the chat input screen still renders.
4. Close chat and press `F1`. Record that the HUD, held item, and block outline reappear.
5. Restart the client. Record that the HUD starts visible.

Decides: CUH-KEY-001.

### CUH-EXP-06: Spectator shader toggle (`F4`)

1. Enter spectator mode and spectate a creeper in first person. Record that the green post-effect shader is active.
2. Press `F4`. Record that the shader turns off.
3. Press `F4` again. Record that the shader turns back on.
4. Repeat with a spider and an enderman.
5. Press `F5` to switch to third person while spectating a creeper. Record that the shader clears.

Decides: CUH-KEY-002.

### CUH-EXP-07: Copy location (`F3+C`)

1. Join a world with reduced debug info off. Teleport to a known position and orientation in `minecraft:overworld`.
2. Press `F3+C` briefly and release it.
3. Record the chat message and the exact clipboard string. Verify the format `/execute in minecraft:overworld run tp @s %.2f %.2f %.2f %.2f %.2f`.
4. Enable reduced debug info, clear the clipboard, and press `F3+C`. Record that the clipboard stays unchanged.

Decides: CUH-KEY-005.

### CUH-EXP-08: Copy block and entity data (`F3+I`, `Shift+F3+I`)

1. As an operator (`gamemasters` or higher), target a chest with items and press `F3+I`. Record the chat message, clipboard `/setblock` command, and captured tag-query packet.
2. Repeat with `Shift+F3+I`. Record the client-side chat message and clipboard command.
3. Repeat both presses while targeting an entity (for example a pig). Verify two-decimal coordinates and absence of `UUID` and `Pos` in SNBT.
4. Demote the player below `gamemasters` and repeat steps 1 and 3. Record that no NBT appears, no tag-query packet is sent, and the client-side message appears.
5. Enable reduced debug info and press `F3+I`. Record that the clipboard stays unchanged.

Decides: CUH-KEY-008.

### CUH-EXP-09: Cycle Spectator (`F3+N`)

1. As a player below `gamemasters`, press `F3+N`. Record the error message and that no packet is sent.
2. As an operator in survival mode, press `F3+N`. Record the mode change to spectator.
3. Press `F3+N` again. Record the mode change back to survival.
4. Join a world directly in spectator mode as an operator and press `F3+N`. Record the mode change to creative.

Decides: CUH-KEY-009.

### CUH-EXP-10: Debug Options screen (`F3+F6`)

1. Join a singleplayer world (not open to LAN) and press `F3+F6`. Record that the Debug Options screen opens and the world pauses.
2. Press `F3+F6` again. Record that the screen closes.
3. Open a screen that does not close on Escape, if available, and press `F3+F6`. Record that the Debug Options screen does not replace it.

Decides: CUH-CTX-002, CUH-KEY-012.

### CUH-EXP-11: Screenshot capture (`F2`)

1. In a world with no screen open, press `F2` twice within one second. Record the saved filenames, image format, alpha values, and chat messages.
2. Click the underlined filename in chat. Record that the file opens.
3. Hold `F2` for two seconds. Record that only one screenshot is saved.
4. Press `F2` on the pause screen, on the title screen, and while typing in chat. Record that each saves a screenshot of the current framebuffer.
5. Make the `screenshots` directory unwritable and press `F2`. Record that `screenshot.failure` appears in chat.

Decides: CUH-SHOT-001, CUH-SHOT-002, CUH-SHOT-003.

---

## 6. Intentional deviations

### CUH-DEV-001: Suppress character input for a matched F3 chord

- **Rule:** CUH-F3-002, step 3.
- **Reference:** when the player presses a debug chord with a letter key (for example `F3+D`) while an edit box has focus, the keyboard character-input handler does not check whether the debug modifier is down or whether the key press matched a debug chord. The letter can still be inserted into the edit box.
- **Reason:** a player who runs a debug chord such as `F3+D` while chat is open intends to run the debug action, not to type the letter `d` into the message box.
- **Visible to the client:** yes. In mcrs, the focused edit box receives no character from the matched chord key. In the reference, the letter can appear in the box.
- **Bug reference:** none.
- **Test:** a differential test does not compare the edit box text after a matched `F3+<letter>` chord while a text field is focused.

---

## 7. Known vanilla quirks

None.

---

## 8. Unresolved

1. **F2 screenshot destination setting**: it is not yet decided where the owner wants the screenshot destination setting to live.
2. **F2 file vs clipboard**: it is not yet decided whether `F2` saves to a file only, copies to the clipboard only, or does both.
3. **F2 directory layout and filename**: it is not yet decided whether the client keeps the vanilla `<game directory>/screenshots/yyyy-MM-dd_HH.mm.ss.png` layout or uses a different client directory layout or filename pattern.
4. **F2 temporary launcher flag**: it is not yet decided whether a temporary launcher flag is wanted to control screenshot saving while items 1 to 3 remain open.
5. **Development-key collision on `F4`**: `F4` is bound to `key.toggleSpectatorShaderEffects` (CUH-KEY-002) and to `F3+F4` for the game mode switcher, and can collide with development shortcuts. The final resolution is not yet decided.
6. **Development-key collision on `C`**: `F3+C` is bound to `key.debug.copyLocation` (CUH-KEY-005) and excluded crash-on-hold, and can collide with development shortcuts. The final resolution is not yet decided.
7. **Development-key collision on `F6`**: `F3+F6` is bound to `key.debug.debugOptions` (CUH-KEY-012), and can collide with development shortcuts. The final resolution is not yet decided.
8. **`F3+Esc` reconciliation**: `client-menu.md`, MENU-DEV-015, deviates from the reference when the player closes the pause screen with no menu using `F3+Esc` after releasing `F3` between open and close. Reconciliation of CUH-CTX-001 step 5 and CUH-F3-001 with `client-menu.md` MENU-PAUSE-007, MENU-PAUSE-010, and MENU-DEV-015 remains open for confirmation.
