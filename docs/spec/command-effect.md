# The `effect` command: behavioural specification

| Field | Value |
|-------|-------|
| Parser ids | `minecraft:bool` 4, `minecraft:entity` 12, `minecraft:integer` 24, `minecraft:resource_or_tag` 45 |

Version: see `assets/minecraft/version.json`. Source of the parser ids: `assets/mcrs/reports/registries.json`, registry
`minecraft:command_argument_type`.

This document states the tree of `effect`, the forms `effect give` and `effect clear`, the effect
that `effect give` adds, the messages and the result. `status-effects.md` states the add, the merge,
the removal and the packets of an effect. This document cites those rules and does not repeat
them. It does not prescribe an architecture.

## 0. Conventions

- **Node**, **source**, **error**: as `command-parser.md` defines them.
- **Display name**, **result**: as `command-execute.md`, section 0, defines them.
- **Living entity**: as `entity-physics.md`, section 0.1, defines it.
- **Effect kind**, **effect**, **amplifier**, **duration**, **infinite duration**, **ambient**,
  **visible**, **icon**, **active effects**: as `status-effects.md`, section 0.1, defines them.
- **Target**: an entity that `<targets>` finds. For `effect clear` with no argument, the target is
  the source entity.
- **Kind list**: the effect kinds that `<effect>` names. An identifier names one kind. A tag key
  names each kind of the tag, in the member order of the tag (`registry.md`, REG-TAG-005).
- **Instant kind**: one of the effect kinds `instant_health`, `instant_damage` and `saturation`.
  An effect of an instant kind acts in each tick of its duration (`status-effects.md`, EFX-ACT-004
  and EFX-ACT-009).
- **Count of a target**: the number of kinds of the kind list that the command changed on the
  target. For `effect clear` with no `<effect>`, it is 1 when the target lost at least one effect,
  and 0 when not.
- **Changed target**: a target with a count of 1 or more.
- **Total**: the sum of the counts of all targets.
- **Int argument**: an argument of a translatable text with the number kind int
  (`text-component.md`, TXT-CNT-004).
- Provenance labels: `registry.md`, section 0.3. ID prefix: `CMD-EFF`.

## 1. Scope

These subjects are out of scope:

| Subject | Where |
|---------|-------|
| The add, the merge, the hidden effect, the removal and the packets of one effect | `status-effects.md`, EFX-ADD-001 to EFX-ADD-003, EFX-REM-001, EFX-REM-002 and section 8 |
| The action of each effect kind | `status-effects.md`, section 6 |
| The advancement trigger that fires when the effects of a player change, and the source entity that it receives | `status-effects.md`, section 10 |

---

### CMD-EFF-001: Tree

```
effect                                              require command_level gamemasters
├── clear                                           executable
│   └── <targets: minecraft:entity>                 executable; entities (0x00)
│       └── <effect: minecraft:resource_or_tag>     executable; registry minecraft:mob_effect
└── give
    └── <targets: minecraft:entity>                 entities (0x00)
        └── <effect: minecraft:resource_or_tag>     executable; registry minecraft:mob_effect
            ├── <seconds: minecraft:integer>        executable; min 1, max 1000000
            │   └── <amplifier: minecraft:integer>  executable; min 0, max 255
            │       └── <hideParticles: minecraft:bool>   executable
            └── infinite                            executable
                └── <amplifier: minecraft:integer>  executable; min 0, max 255
                    └── <hideParticles: minecraft:bool>   executable
```

The permission is PERM-LEVEL-001, level `gamemasters`. `argument-entity.md` states
`minecraft:entity`. `argument-resource.md`, ARG-RES-006, states `minecraft:resource_or_tag`.
`command-parser.md`, CMD-ARG-002, states the bounds of `minecraft:integer`:

- a value of `<seconds>` less than 1 fails with `argument.integer.low`, and a value more than
  1000000 fails with `argument.integer.big`;
- a value of `<amplifier>` more than 255 fails with `argument.integer.big`.

These errors are errors of the parse, with a position. An identifier that is not an effect kind
fails with `argument.resource.not_found`, with the identifier and `minecraft:mob_effect`. A tag key
that is not a tag of the registry fails with `argument.resource_tag.not_found`, with the same two
arguments. The vanilla data pack has no tag of the registry `minecraft:mob_effect`. Thus each tag
key fails with the vanilla data pack. A data pack can add such a tag.

Provenance: `source_suggested_black_box_confirmed`. Kind: wire. Confidence: high. Experiments:
CMD-EFF-E1 and CMD-EFF-E5.

### CMD-EFF-002: Targets

- `effect give <targets>` and `effect clear <targets>`: the targets are the entities that the
  selector finds (`argument-entity.md`, ARG-ENT-013), in the order of the selector. If the selector
  finds none, the command fails with `argument.entity.notfound.entity` (ARG-ENT-016).
- `effect clear` with no argument: the target is the source entity. If the source has no entity,
  the command fails with `permissions.requires.entity`. Thus `effect clear` from the server console
  fails.
- A target that is not a living entity, for example a `marker`, stays a target. The command does
  not change it, and its count is 0. It counts in the number of targets of CMD-EFF-005 and
  CMD-EFF-008.
- When a target is a player in another dimension than the source dimension, the command fails
  with `command.failed` and changes no target. The result of the command depends on the effects
  of the target (`command-execute.md`, CMD-EX-073).

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic. Confidence: high. Experiments:
CMD-EFF-E2, CMD-EFF-E3 and CMD-EFF-E5. The target in another dimension: `design`, kind deviation
(`command-execute.md`, CMD-EX-DEV-004).

### CMD-EFF-003: An empty kind list

- **Behavior:** if the kind list of `effect give` or of `effect clear <targets> <effect>` is empty,
  the command fails with `commands.effect.no_effects`, with no arguments. No target changes.
- **Postconditions:** only a tag with no members gives an empty kind list. A data pack can add such
  a tag.

Provenance: `source_suggested`. Kind: semantic. Confidence: medium. Experiment: add a data pack with
the file `data/test/tags/mob_effect/empty.json`, with the content `{"values": []}`. Run
`effect give @s #test:empty`. The reply is `commands.effect.no_effects`.

### CMD-EFF-004: The duration in ticks

- **Behavior:** `effect give` gives each kind of the kind list a duration in ticks. The duration
  depends on the form and on whether the kind is an instant kind:

| Form | Kind that is not an instant kind | Instant kind |
|------|----------------------------------|--------------|
| no `<seconds>` and no `infinite` | 600 | 1 |
| `<seconds>` with the value `s` | `20 * s` | `s` |
| `infinite` | the infinite duration, -1 | the infinite duration, -1 |

- **Postconditions:**
  - The largest duration is 20000000 ticks. It fits in a signed 32-bit integer.
  - An instant kind acts once in each tick of its duration (`status-effects.md`, EFX-ACT-004).
    Thus `effect give @s minecraft:instant_health` heals one time, and `<seconds>` with the value
    `s` heals `s` times.
  - An instant kind with `infinite` acts in each tick until a removal ends it.
  - One command can give a tag of mixed kinds. Each kind then gets its own duration from the table.

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic. Confidence: high. Experiment:
CMD-EFF-E4.

### CMD-EFF-005: The effect that `effect give` adds

- **Behavior:** for each kind of the kind list, the command adds a new effect with these fields
  (`status-effects.md`, EFX-INS-001):

| Field | Value |
|-------|-------|
| kind | the kind |
| duration | the duration of CMD-EFF-004 |
| amplifier | `<amplifier>`; 0 when the argument is absent |
| ambient | false |
| visible | the inverse of `<hideParticles>`; true when the argument is absent |
| icon | the same value as visible |
| hidden effect | none |

- **Postconditions:**
  - `<hideParticles>` true hides the particles and the icon in the HUD of the target.
  - The amplifier is the level minus 1. Thus `effect give @s minecraft:speed 10 1` gives the
    level 2.

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic. Confidence: high. Experiment:
CMD-EFF-E4.

### CMD-EFF-006: `effect give`

- **Behavior:**
  1. If the kind list is empty, fail as CMD-EFF-003 states.
  2. For each target, in the order of CMD-EFF-002, and for each kind of the kind list, in the
     order of the list: if the target is a living entity, add the effect of CMD-EFF-005 to it with
     the steps of `status-effects.md`, EFX-ADD-001. The count of the target is the number of adds
     with the result "changed".
  3. If the total is 0, fail with the error of CMD-EFF-008.
  4. Else send the success message of CMD-EFF-007. The result is the total.
- **Postconditions:**
  - An add has the result "not changed" in these cases, for example:
    - the target already has a stronger or a longer effect of that kind (`status-effects.md`,
      EFX-ADD-002);
    - an immunity tag refuses the kind for the type of the target (EFX-INS-002).
  - The vanilla client sees no packet for an add with the result "not changed".
  - An add that changed sends the packets of EFX-NET-002 or EFX-NET-003 to an affected player.
  - The start action of EFX-ADD-001, step 4, also runs for an add with the result "not changed",
    unless the kind is refused. Thus a failed `effect give` of `absorption` can refill the
    absorption of a target (EFX-ACT-005).

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic. Confidence: high. Experiment:
CMD-EFF-E2.

### CMD-EFF-007: Feedback of `effect give`

- **Behavior:** the success message has the broadcast flag set (`commands-packet.md`,
  CMDP-EXEC-004).
  - If exactly one target is a changed target: the key is `commands.effect.give.success.single`.
    The arguments are the total, as an int argument, then the display name of that target.
  - Else: the key is `commands.effect.give.success.multiple`. The arguments are the total, then
    the number of changed targets. Both are int arguments.
- **Postconditions:** the choice depends on the changed targets, not on all targets. Thus
  `effect give @a minecraft:haste 1 0` with two players, of which one has a longer `haste`, sends
  `commands.effect.give.success.single` with the name of the other player.

Provenance: `source_suggested_black_box_confirmed`. Kind: wire for the keys and the argument
order, semantic for the choice and the broadcast. Confidence: high. Experiments: CMD-EFF-E2 and
CMD-EFF-E6.

### CMD-EFF-008: Failure of `effect give`

- **Behavior:** when the total is 0, the command fails with an error with no position.
  - If the command has exactly one target: the key is `commands.effect.give.failed.single`. The
    arguments are the number of kinds of the kind list, as an int argument, then the display name
    of the target.
  - Else: the key is `commands.effect.give.failed.multiple`. The arguments are the number of kinds
    of the kind list, then the number of targets. Both are int arguments.
- **Postconditions:** the number of targets includes each target that is not a living entity.

Provenance: `source_suggested_black_box_confirmed`. Kind: wire for the keys and the argument
order, semantic for the choice. Confidence: high. Experiments: CMD-EFF-E2 and CMD-EFF-E6.

### CMD-EFF-009: `effect clear` with no `<effect>`

- **Behavior:**
  1. For each target, in the order of CMD-EFF-002: if the target is a living entity with at least
     one effect, remove each of its effects (`status-effects.md`, EFX-REM-002, the clear of all
     effects).
  2. If no target is a changed target, fail with `commands.effect.clear.everything.failed`, with
     no arguments and no position.
  3. Else send a success message with the broadcast flag set:
     - if exactly one target is a changed target: the key is
       `commands.effect.clear.everything.success.single`, with the display name of that target;
     - else: the key is `commands.effect.clear.everything.success.multiple`, with the number of
       changed targets as an int argument.
  4. The result is the number of changed targets.
- **Postconditions:**
  - The result counts targets, not effects. A target that loses three effects adds 1.
  - The removal also ends each hidden effect (EFX-REM-001). An affected player receives one
    `remove_mob_effect` for each effect that it lost (EFX-NET-004).

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic; the keys and the argument
order are wire. Confidence: high. Experiment: CMD-EFF-E3.

### CMD-EFF-010: `effect clear <targets> <effect>`

- **Behavior:**
  1. If the kind list is empty, fail as CMD-EFF-003 states.
  2. For each target, in the order of CMD-EFF-002, and for each kind of the kind list, in the
     order of the list: if the target is a living entity with an effect of that kind, remove that
     effect (`status-effects.md`, EFX-REM-001). The count of the target is the number of removed
     effects.
  3. If the total is 0, fail with an error with no position:
     - if the command has exactly one target: the key is
       `commands.effect.clear.specific.failed.single`, with the display name of the target;
     - else: the key is `commands.effect.clear.specific.failed.multiple`, with the number of
       targets as an int argument.
  4. Else send a success message with the broadcast flag set:
     - if exactly one target is a changed target: the key is
       `commands.effect.clear.specific.success.single`. The arguments are the total, as an int
       argument, then the display name of that target;
     - else: the key is `commands.effect.clear.specific.success.multiple`. The arguments are the
       total, then the number of changed targets. Both are int arguments.
  5. The result is the total.
- **Postconditions:** the result counts the removed effects. A hidden effect ends with its
  effect and does not count.

Provenance: `source_suggested_black_box_confirmed`. Kind: semantic; the keys and the argument
order are wire. Confidence: high. Experiment: CMD-EFF-E3.

---

## 2. Messages

| Key | Arguments | Rule |
|-----|-----------|------|
| `commands.effect.give.success.single` | total (int), display name | CMD-EFF-007 |
| `commands.effect.give.success.multiple` | total (int), changed targets (int) | CMD-EFF-007 |
| `commands.effect.give.failed.single` | kinds (int), display name | CMD-EFF-008 |
| `commands.effect.give.failed.multiple` | kinds (int), targets (int) | CMD-EFF-008 |
| `commands.effect.clear.everything.success.single` | display name | CMD-EFF-009 |
| `commands.effect.clear.everything.success.multiple` | changed targets (int) | CMD-EFF-009 |
| `commands.effect.clear.everything.failed` | none | CMD-EFF-009 |
| `commands.effect.clear.specific.success.single` | total (int), display name | CMD-EFF-010 |
| `commands.effect.clear.specific.success.multiple` | total (int), changed targets (int) | CMD-EFF-010 |
| `commands.effect.clear.specific.failed.single` | display name | CMD-EFF-010 |
| `commands.effect.clear.specific.failed.multiple` | targets (int) | CMD-EFF-010 |
| `commands.effect.no_effects` | none | CMD-EFF-003 |

- Each success message has the broadcast flag set. `commands-packet.md`, CMDP-EXEC-004, states who
  receives it.
- Each error goes only to the receiver of CMDP-EXEC-004, in red.

## 3. Conformance tests

Each test runs on a vanilla data pack. The operator `A` and the player `B` are online, and neither
has an effect at the start. A `marker` and a `skeleton_horse` with `NoAI:1b` exist. The column
"Last result" gives the result of the last command. The value `failure` means that the last command
fails.

| Id | Commands of `A`, in order | Last reply to `A` | Last result |
|----|---------------------------|-------------------|-------------|
| CMD-EFF-T1 | `effect give @s minecraft:speed` | `commands.effect.give.success.single` (1, `A`) | 1 |
| CMD-EFF-T2 | `effect give @s minecraft:speed`, then `effect give @s minecraft:speed 1` | `commands.effect.give.failed.single` (1, `A`) | failure |
| CMD-EFF-T3 | `effect give @a minecraft:haste 100 0`, then `effect give @a minecraft:haste 1 0` | `commands.effect.give.failed.multiple` (1, 2) | failure |
| CMD-EFF-T4 | `effect give @e[type=minecraft:skeleton_horse] minecraft:poison` | `commands.effect.give.failed.single` (1, the name of the horse) | failure |
| CMD-EFF-T5 | `effect give @e[type=minecraft:marker] minecraft:speed` | `commands.effect.give.failed.single` (1, the name of the marker) | failure |
| CMD-EFF-T6 | `effect give @s minecraft:haste 100 0`, then `effect give @a minecraft:haste 1 0` | `commands.effect.give.success.single` (1, `B`) | 1 |
| CMD-EFF-T7 | `effect give @s minecraft:jump_boost infinite`, then `effect give @s minecraft:jump_boost 1000000` | `commands.effect.give.failed.single` (1, `A`) | failure |
| CMD-EFF-T8 | `effect give @a minecraft:speed`, then `effect clear @a` | `commands.effect.clear.everything.success.multiple` (2) | 2 |
| CMD-EFF-T9 | `effect clear @a` | `commands.effect.clear.everything.failed` | failure |
| CMD-EFF-T10 | `effect give @a minecraft:haste 100 0`, then `effect clear @s minecraft:haste`, then `effect clear @a minecraft:haste` | `commands.effect.clear.specific.success.single` (1, `B`) | 1 |
| CMD-EFF-T11 | `effect clear @a minecraft:speed` | `commands.effect.clear.specific.failed.multiple` (2) | failure |
| CMD-EFF-T12 | `effect give @s minecraft:speed 0` | `argument.integer.low` (1, 0), with a position | failure |

These tests read the effect of `A` with `data get entity @s active_effects` at once after the
command:

| Id | Command of `A` | The entry of the kind |
|----|----------------|-----------------------|
| CMD-EFF-T13 | `effect give @s minecraft:speed 10 2 true` | `duration` at most 200, `amplifier` 2, `show_particles` false, `show_icon` false |
| CMD-EFF-T14 | `effect give @s minecraft:instant_health 1000` | `duration` at most 1000, and more than 900 |
| CMD-EFF-T15 | `effect give @s minecraft:haste infinite 3` | `duration` -1, `amplifier` 3 |

## 4. Intentional deviations

None.

## 5. Known vanilla quirks

None.

## 6. Unresolved

None.

## 7. Experiments

Each experiment runs on the vanilla server of the game version of this document. The operator `A`
and the player `B` join. The console runs `difficulty peaceful`, `kill @e[type=!player]` and
`effect clear @a`. `A` runs each command of the steps, one command in each step. A step takes
about 20 ticks. The probe of `tools/mcrs_minecraft_probe` records the replies. The scenarios are `tools/mcrs_minecraft_probe/scenarios/command_effect.json` and `command_effect_2.json` to `command_effect_5.json`. The traces with the same names are in `tools/mcrs_minecraft_probe/traces/`.

| Id | Steps | Observed result | Rules |
|----|-------|-----------------|-------|
| CMD-EFF-E1 | Run the report generator of the vanilla server. Read the node `effect` in `commands.json`. | The nodes, the parsers, the bounds and the level `gamemasters` agree with the tree. | CMD-EFF-001 |
| CMD-EFF-E2 | Summon a `marker`, and a `skeleton_horse` with `NoAI:1b` and the tag `t`. Run `tag @a add t`. Run `effect give @s minecraft:speed`, then the same with the seconds 1. Run `effect give @a minecraft:speed 1 1`. Run `effect give` of `speed` to the marker, and of `poison` to the horse. Run `effect give @e[tag=t] minecraft:poison 5 0`. Run `effect give @a minecraft:resistance 10 0`, and store the result. Run `effect give @s minecraft:jump_boost infinite`, then the same with the seconds 1000000, then `infinite 0 true`. | The replies are `give.success.single` (1, `A`), `give.failed.single` (1, `A`) and `give.success.multiple` (2, 2). The marker and the horse each give `give.failed.single` (1, the name of the entity). The tag `t` gives `give.success.multiple` (2, 2). The stored result is 2. The three `jump_boost` runs give `give.success.single`, `give.failed.single` and `give.success.single`. | CMD-EFF-002, CMD-EFF-006 to CMD-EFF-008 |
| CMD-EFF-E3 | Give `A` `speed`. Run `effect clear @s minecraft:speed` two times, then `effect clear @a minecraft:speed`. Give `A` and `B` `haste`. Run `effect clear @s minecraft:haste`, then `effect clear @a minecraft:haste`. Run `effect clear` of `speed` on the marker. Give `A` and `B` an effect, run `effect clear @a`, and store the result. Run `effect clear @a` again, and `effect clear`. Give only `B` an effect, and run `effect clear @a`. Run `effect clear` on the marker. From the console, run `effect clear`. | The replies are `clear.specific.success.single` (1, `A`), `clear.specific.failed.single` (`A`) and `clear.specific.failed.multiple` (2). Then `clear.specific.success.single` (1, `A`) and (1, `B`). The marker gives `clear.specific.failed.single` (the name of the marker). The clear of all gives `clear.everything.success.multiple` (2), and the stored result is 2. The next two runs give `clear.everything.failed`. The clear with only `B` affected gives `clear.everything.success.single` (`B`). The marker gives `clear.everything.failed`. The console gets `permissions.requires.entity`. | CMD-EFF-002, CMD-EFF-009, CMD-EFF-010 |
| CMD-EFF-E4 | Run `effect give @s minecraft:speed 10 2 true`, and read `active_effects` of `A` with `data get entity`. Run `effect give @s minecraft:instant_health 1000`, and read again. Clear all effects. Run `effect give @s minecraft:luck`, `effect give @s minecraft:saturation infinite` and `effect give @s minecraft:haste infinite 3`, and read again. Then set `natural_health_regeneration` to false, wait 5 seconds, and run `damage @s 15 minecraft:generic` in survival mode. Run `effect give @s minecraft:instant_health`, then `effect give @s minecraft:instant_health 2`. Read `Health` after each command. | `speed` has the duration 180, the amplifier 2, and `show_particles` and `show_icon` false. `instant_health` has the duration 980. `luck` has the duration 540. `saturation` and `haste` have the duration -1, and `haste` has the amplifier 3. The health is 5, then 9, then 17. | CMD-EFF-004, CMD-EFF-005 |
| CMD-EFF-E5 | Run `effect give @s minecraft:speed` with the seconds 0 and 1000001. Run it with the seconds 10 and the amplifier 256. Run `effect give @s #minecraft:nope` and `effect give @s minecraft:nope`. Run `effect give @a[name=nobodyhere] minecraft:speed`. | The replies are `argument.integer.low` (1, 0), `argument.integer.big` (1000000, 1000001) and `argument.integer.big` (255, 256), each with a position. Then `argument.resource_tag.not_found` and `argument.resource.not_found`, each with `minecraft:nope` and `minecraft:mob_effect`. Then `argument.entity.notfound.entity`. | CMD-EFF-001, CMD-EFF-002 |
| CMD-EFF-E6 | Run `effect give @a minecraft:haste 100 0`, then `effect give @a minecraft:haste 1 0`. Clear all effects. Run `effect give @s minecraft:haste 100 0`, then `effect give @a minecraft:haste 1 0`. | The replies are `give.success.multiple` (2, 2) and `give.failed.multiple` (1, 2). Then `give.success.single` (1, `A`) and `give.success.single` (1, `B`). | CMD-EFF-007, CMD-EFF-008 |
