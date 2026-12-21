# Block support: behavioural specification

| Field | Value |
|-------|-------|
| Version | see `assets/minecraft/version.json` |

Some blocks need support from a neighbour. This document states how the data of a block gives the
positions where the block can stay. It also states what occurs when the block cannot stay after a
neighbour changes. It states only what a player, a client, a data file and a save file can see.

The machinery that delivers a shape update to a block is in `block-simulation.md`, section 4
(SIM-SHP-001 to SIM-SHP-004). The destroy of a block is SIM-SET-004. `block-loot.md` gives the items that a
removed block drops.

Sections 1 to 4 give the model. A supporting state has two properties, and a subject has a survival
rule. The corpus carries the properties and the support predicates (section 3). Section 5 gives the
survival rules of the vanilla blocks that a player meets first.

## 0. Conventions

### 0.1 Terms

- **Shape update**, **shape function**, **set**, **destroy**: as `block-simulation.md`, sections 0.1 and
  4, defines them.
- **Support shape**: the shape of a state that the face tests of section 1 read. SUP-FACE-002 gives it.
- **Directions**: `W`, `E`, `N`, `S`, `D` and `U` are west, east, north, south, down and up, as
  `block-simulation.md`, section 0.3, defines them. P + D is the position below P.
- **Subject**: a block with a survival rule, at the position P.
- **Supporting state**: the state at a supporting position.
- **Survival rule**: the condition on the neighbours of P that lets the subject stay. It is a support
  predicate, or a code rule.
- **Support predicate**: a survival rule in the data form of section 2.
- **Code rule**: a survival rule that the support predicate cannot express. It is a rule of the behaviour
  of the block, not data of the corpus (SUP-CODE-001).
- **Supporting position**: a position that the survival rule of a subject reads.
- **Face area**: the union of the boxes of a shape that touch the plane of one face of the block,
  projected on that plane. A face area is a set of points on a square of 16 × 16 sixteenths.
- **Solid**: a property of a block state, with the value true or false. SUP-SOLID-001 gives it.
- **Tested direction**: a direction from which a shape update runs the survival rule (SUP-PRED-003).
- **Can stay**: the result of the survival rule of a subject for the states of the world at that time.
- **Air**: a block of the tag `#minecraft:air`.
- **Corpus**: the block definition corpus, `assets/mcrs/block_definition/`.
- **Removal for support**: the destroy of a subject that cannot stay (SUP-RUN-001).
- **Ignite odds**, **burn odds**, **flammable**: as `block-simulation.md`, section 0.1, defines them. A
  state is flammable when its ignite odds are above 0. SUP-DATA-006 gives the data of the odds.
- **Vanilla form**: the form of a block predicate that the data pack of the game accepts
  (`minecraft:block_predicate_type`, `registry-fields.md`, REG-FLD-317 to REG-FLD-333).
- **Axis step**: an offset of one step along one axis, for example `[0, -1, 0]`. There are six axis
  steps. Each axis step has the direction of its step.

### 0.2 Provenance

- `black_box_confirmed`: shown by an experiment on a vanilla server. E10 wrote the trace
  `tools/mcrs_minecraft_probe/traces/block_connection_survival.json` with the probe.
- `source_suggested`: the author's knowledge of the game, with no experiment result. Section 8 attaches an
  experiment.
- `design`: a choice of mcrs, for example a data form. No observer of the game decides it. The rule
  states the reason.
- `unresolved`: not decided. Section 7 collects these items.

### 0.3 ID prefix

Rules of this document have the prefix `SUP-`. The topics are these:

- `FACE` and `SOLID`: the properties of a supporting state.
- `PRED` and `DATA`: the support predicate and its data form.
- `CODE`: the subjects with a code rule.
- `RUN`: when the survival rule runs, and what occurs.
- `DEV`: the fields that extend the vanilla form (section 10).
- one topic for each family of section 5.

## 1. Properties of a supporting state

A survival rule reads three properties of a supporting state. These are the face tests of its support
shape, its solid value and its ignite odds (SUP-DATA-006). Each is a property of the state alone. A subject
does not change them. A support predicate reads only the face tests and the solid value. Only the code
rule of fire reads the ignite odds (SUP-FIRE-001).

**SUP-FACE-001** (`black_box_confirmed`, semantic, confidence high). A face of a state passes one of these
tests. The coordinates are in sixteenths on the square of the face.

| Test | The face area covers |
|------|--------------------------|
| full | the full square, from 0 to 16 on both axes |
| center | the square from 7 to 9 on both axes |
| ring | the ring between the full square and the open square from 2 to 14 on both axes |

A shape that does not touch the plane of the face has an empty face area. An empty face area passes no
test. The full test of the top face of the support shape is the "sturdy top" of SIM-FIRE-003. For example, a bottom slab has an empty top
face, and a top slab passes all three tests. A fence or a wall passes the center test and fails the full
test and the ring test. Leaves pass no test, because their support shape is empty.

**SUP-FACE-002** (`source_suggested`, semantic, confidence high). The support shape of a state is the
value of the corpus component `minecraft:support` for that state (SUP-DATA-004). When the state has no
such value, the support shape is the collision shape. For the vanilla blocks, the table of SIM-FIRE-003
gives the states whose support shape is not the collision shape.

**SUP-FACE-003** (`black_box_confirmed`, semantic, confidence high). Each face test of a
survival rule of a vanilla block reads the support shape, unless the rule names another shape. The rules
SUP-SNOW-001, SUP-PICKLE-001 and SUP-CARPET-002 also read the collision shape. No survival rule reads the
outline shape. The center test also reads the support shape, for example in SUP-VEG-003, SUP-TORCH-001 and
SUP-SPORE-001. E11 shows it: the spore blossom goes under `oak_leaves`, although the collision shape of leaves
passes the center test. The fluid surface of `client-fog.md`, CFOG-TYPE-001, step 5, also reads the support shape.
The states of this table show the difference:

| State | Support shape | Collision shape | Outline shape |
|-------|---------------|-----------------|---------------|
| `oak_leaves` | empty | the full block | the full block |
| `snow` with `layers` 8 | the full block | height 14 sixteenths | the full block |
| `soul_sand` | the full block | height 14 sixteenths | the full block |
| `powder_snow` | empty | empty | the full block |

Observed (E11): the full test on the support shape gives the result of `ice_crystal`, `seagrass` and the
block predicate `minecraft:has_sturdy_face` (`worldgen-feature.md`, FEA-SRV-002) for each state of the
table. A test on the collision shape or on the outline shape gives a different result for at least one
state.

**SUP-SOLID-001** (`black_box_confirmed`, semantic, confidence high). The solid value of a state is the
value of the corpus component `mcrs:solid` for that state (SUP-DATA-004). When the state has no such value,
the solid value comes from the bounds of its collision shape. The bounds are the smallest box that holds
all boxes of the shape, in blocks:

1. If the collision shape is empty, the state is not solid.
2. If the mean of the three sizes of the bounds is 0.7291666666666666 or more, the state is solid.
3. If the height of the bounds is 1 or more, the state is solid.
4. If not, the state is not solid.

The data pack names the same property in the block predicate `minecraft:solid`. The navigation of mobs
also reads it (`pathfinding.md`). For about one hundred vanilla blocks, the solid value is not
the result of steps 1 to 4. Examples are signs, banners and pressure plates (solid), and snow layers,
ladders and candles (not solid). Steps 1 to 4 are `source_suggested`.

## 2. The support predicate and the code rule

**SUP-PRED-001** (`design`, semantic, confidence high). A support predicate is a block predicate
in the vanilla form. Each leaf reads the state at P plus its `offset`. A data pack and the world generation
use the same form, so one evaluator serves the placement, the shape update and the world generation. The
predicate can use only these types:

| Type | The leaf is true when |
|------|-----------------------|
| `matching_blocks` | the block at the offset is in `blocks`, and its state matches `state` |
| `matching_block_tag` | the block at the offset is in `tag` |
| `matching_fluids` | the fluid at the offset is in `fluids`, and its fluid state matches `state` |
| `has_sturdy_face` | the face `direction` of the state at the offset passes the test `face_test` on the shape `shape` |
| `solid` | the state at the offset is solid (SUP-SOLID-001) |
| `replaceable` | the state at the offset is replaceable |
| `not`, `any_of`, `all_of`, `true` | as the data pack defines them |

Each type is in the namespace `minecraft`. The corpus adds no type. A rule that these types cannot express
is a code rule (SUP-CODE-001).

The field `state` of `matching_fluids` is in the vanilla form (`registry-fields.md`, REG-FLD-320). It is a
state properties predicate on the fluid state. The fluids `water` and `lava` have two properties: `source`,
`true` or `false`, and `level`, from 1 to 8. A source has `level` 8. The fluid `empty` has no property.

Three fields extend the vanilla form. Section 10 records each of them. Each field has a default value
that gives the meaning of the vanilla form. Thus each predicate of the data pack that SUP-PRED-002 accepts
has the meaning of the data pack.

| Type | Field | Values | Default | Entry |
|------|-------|--------|---------|-------|
| `has_sturdy_face` | `face_test` | `full`, `center`, `ring` (SUP-FACE-001) | `full` | SUP-DEV-001 |
| `has_sturdy_face` | `shape` | `support` (SUP-FACE-002), `collision` | `support` | SUP-DEV-002 |
| `matching_blocks` | `state` | a state properties predicate, as the field `state` of `matching_fluids` | matches each state | SUP-DEV-003 |

**SUP-PRED-002** (`design`, data, confidence high). A support predicate with a type that is not
in the table of SUP-PRED-001 is an error at load. Examples are `would_survive`, `unobstructed`,
`height_range` and each type in a namespace other than `minecraft`. A value of `face_test` that is not in
the table of SUP-PRED-001, for example `not_empty`, is also an error at load. An offset is a list
`[x, y, z]` of three integers. Each integer must be from −16 to 16, as in the vanilla form. An offset
outside this range is an error at load (`source_suggested`).

A leaf can read a position that is not a neighbour of P, for example P + D + N. A change at such a
position sends no shape update to P. Thus a subject that can no longer stay remains at P until a shape
update from a tested direction reaches P (SUP-RUN-001). SUP-CANE-001 has such leaves.

**SUP-PRED-003** (`black_box_confirmed`, semantic, confidence high). The tested directions of a subject are
the value of the field `tested_directions` of its data (SUP-DATA-001). When the field is absent, the tested
directions are the directions of the offsets of the leaves of the predicate. An axis step gives its
direction. An offset of P itself gives no direction. SUP-PRED-005 gives the directions of each other
offset. A torch has the default, `D`. A plant has the value `"all"`, because it
also tests the directions that its predicate does not read.

**SUP-PRED-004** (`source_suggested`, semantic, confidence high). A leaf with the offset `[0, 0, 0]` reads
the state at P at the time of the test:

- At a shape update, P holds the subject. The leaf reads the subject and its fluid.
- At a placement (SUP-RUN-002), and in a feature (`worldgen-feature.md`, FEA-SRV-001), P holds the state before
  the placement, for example air or water. The leaf reads that state and its fluid.

Thus a leaf at P can change the result of a placement, and have no effect at a shape update. SUP-SPORE-001,
SUP-SEAGRASS-002, SUP-DRIPLEAF-001 and SUP-LILY-001 have such a leaf.

**SUP-PRED-005** (`design`, semantic, confidence high). An offset that is not `[0, 0, 0]` and not an
axis step gives all six directions to the default of SUP-PRED-003. Thus a predicate with such a leaf, and
without the field `tested_directions`, has the tested directions `"all"`. A shape update never comes from
the position of such a leaf, so no single direction belongs to it. Each shape update therefore tests the
predicate again. SUP-CANE-001 is the only vanilla subject with such leaves. Its shape function tests the
predicate for a shape update from each direction (`source_suggested`), so the default gives the result of
the game.

**SUP-CODE-001** (`design`, data, confidence high). The corpus adds no type, no field and no field value
to the form of SUP-PRED-001. Data that has no vanilla form gets no new form in the corpus. Thus a survival
rule that the form of SUP-PRED-001 cannot express is a code rule. A subject with a code rule has these
properties:

- It has no `minecraft:placement_filter` in the corpus. The update tool never writes one for it.
- Its survival rule is a rule of the behaviour of the block. Section 5 states it.
- A shape update (SUP-RUN-001), a placement (SUP-RUN-002) and a feature (`worldgen-feature.md`,
  FEA-SRV-001) test the same survival rule. For the same states at the positions that the rule reads,
  they get the same result.
- The rule of the block states its tested directions.

These vanilla blocks of this document have a code rule:

| Block | Rule | What the vanilla form cannot read |
|-------|------|-----------------------------------|
| `fire` | SUP-FIRE-001 | the ignite odds of a neighbour. No type of the vanilla form reads them. |
| `sea_pickle` | SUP-PICKLE-001 | condition 1, a top face of the collision shape that is not empty. `has_sturdy_face` tests only a full face of the support shape. |

Both blocks have the six directions as their tested directions. Other vanilla blocks also get no component
from SUP-DATA-005 step 4, for example a block whose survival reads the light. This document does not state
their survival rules.

## 3. Data

**SUP-DATA-001** (`design`, data, confidence high). The corpus component
`minecraft:placement_filter` holds the support predicate of a block. It has one of two forms:

- the form of Bedrock, with the field `conditions` (SUP-DATA-002);
- the predicate form, with the field `predicate` that holds a support predicate (SUP-PRED-001).

Both forms can have the field `tested_directions`. Its value is `"all"`, or a list of the direction
names of the data pack (`down`, `up`, `north`, `south`, `west`, `east`). An empty list, or a list with a
direction two times, is an error at load. A
component with both `conditions` and `predicate`, or with neither, is an error at load. A component in
`permutations` gives the predicate of the states that the permutation selects. The predicate of a block
on a wall therefore names its supporting position for each value of `facing`. The predicate form is
necessary because the form of Bedrock cannot read a face test or a solid value (SUP-DATA-002).

```json
"minecraft:placement_filter": {
  "predicate": {"type": "minecraft:has_sturdy_face", "offset": [0, -1, 0], "direction": "up", "face_test": "center"}
}
```

**SUP-DATA-002** (`design`, data, confidence high). The form of Bedrock is a short form of a
support predicate. It changes to a predicate as follows:

1. The list `conditions` becomes `any_of`.
2. Each condition becomes `any_of` with one leaf for each pair of a face in `allowed_faces` and an entry
   in `block_filter`.
3. A face `f` gives the offset opposite to `f`. Thus `up` reads P + D, the block that the subject stands
   on. When `allowed_faces` is absent, it holds the six faces.
4. An entry `"<block>"` becomes `matching_blocks`. An entry `"#<tag>"` becomes `matching_block_tag`.

An empty `conditions`, an empty `allowed_faces` or an empty `block_filter` is an error at load. An entry of
another form, for example an object with `states` or `tags`, is also an error at load. The predicate form
gives the same result for these entries. The short form cannot read a face test, a solid value or a fluid.
A block that needs one of them uses the predicate form.

**SUP-DATA-003** (`design`, data, confidence high). A block without `minecraft:placement_filter`
has no support predicate. It can always stay, unless it has a code rule (SUP-CODE-001) or a behaviour
removes it.

**SUP-DATA-004** (`design`, data, confidence high). Two corpus components give the properties
of section 1. Each component is in the components of the block when all states have the same value, and
in `permutations` if not.

- `minecraft:support`: an object with the field `boxes`, a list of boxes in the form of
  `minecraft:selection_box`. The boxes are the support shape. The Bedrock field `shape` (`fence`,
  `stair`) is an error at load.
- `mcrs:solid`: `true` or `false`, the solid value.

The update tool writes `minecraft:support` only for a state whose support shape is not its collision
shape. It writes `mcrs:solid` only for a state whose solid value is not the result of SUP-SOLID-001 steps 1
to 4.

**SUP-DATA-005** (`design`, data, confidence medium). The update tool derives the vanilla values
of this section from the game, and never from a list that a person writes:

1. For each state of a block with a survival test, it puts each state of each block at each candidate
   supporting position. The states that let the subject stay are the accepted set of that state.
2. It tries the candidate predicates of section 5 in the order of that section. It writes the first
   candidate whose result is the accepted set, for each state of the subject.
3. It tests the tested directions as experiment E4 does. It writes `tested_directions` when the result is
   not the default of SUP-PRED-003.
4. A block that no candidate matches gets no component. Its survival is a rule of its behaviour
   (SUP-CODE-001). The candidates are in the vanilla form, so no candidate matches `fire` or `sea_pickle`.
5. For each state, it asks the game for the support shape and the solid value. It writes
   `minecraft:support` and `mcrs:solid` as SUP-DATA-004 states.
6. For each state, it gets the ignite odds and the burn odds, and writes `minecraft:flammable` as
   SUP-DATA-006 states.

A rule of section 5 that reads more than one position other than P, for example SUP-CACTUS-001, can have no
accepted set with air at all other positions. For such a rule, step 1 varies one position at a time. Each
other position holds a state that makes its own leaves true, for example `sand` at P + D of a cactus. A leaf
at P reads the subject, as at a shape update (SUP-PRED-004).

The tag probe of `assets/mcrs/block_definition/README.md`, section "Placement filter", picks the tag of a
candidate that reads a tag.

| Data | Source | Status |
|------|--------|--------|
| `minecraft:placement_filter`, short form with one tag | corpus | exists, without `tested_directions`; the plants need `"all"` |
| `minecraft:placement_filter`, predicate form | corpus | new |
| `minecraft:support` | corpus | new; SIM-FIRE-003 states the vanilla values |
| `mcrs:solid` | corpus | new |
| `minecraft:flammable`, field `lava_flammable` | corpus | exists |
| `minecraft:flammable`, fields `catch_chance_modifier` and `destroy_chance_modifier` | corpus | new; SIM-FIRE-008 states the vanilla values |
| the tags of section 5 | the data pack | exists |

The section "Placement filter" of `assets/mcrs/block_definition/README.md` describes the dump before this
document. The recapture that adds the components of this section also changes that text, and the row of
`minecraft:flammable` in its table of components.

**SUP-DATA-006** (`design`, data, confidence high). The Bedrock corpus component `minecraft:flammable`
gives the ignite odds and the burn odds of a state. The component also holds the flag of fire from lava, so
one object holds three fields:

| Field | Value | When the update tool writes it |
|-------|-------|--------------------------------|
| `catch_chance_modifier` | the ignite odds, an integer from 0 to 2,147,483,647 | in each component |
| `destroy_chance_modifier` | the burn odds, an integer from 0 to 2,147,483,647 | in each component |
| `lava_flammable` | `"always"`: lava can set the state on fire | only when lava can set the state on fire |

The update tool writes the component for a state when one of these conditions is true:

- The ignite odds or the burn odds of the state are above 0.
- Lava can set the state on fire.

It then writes `catch_chance_modifier` and `destroy_chance_modifier` explicitly, also when a value is 0.
Bedrock gives these two fields the defaults 5 and 20. Those defaults never apply to the corpus. A component
without one of the two fields is an error at load. A negative value or a value that is not an integer is
an error at load. A value of the component that is not an object, for example the Bedrock form `true`, is
also an error at load.

Absence has this meaning:

- A state without the component has the ignite odds 0 and the burn odds 0, and lava cannot set it on fire.
- A component without `lava_flammable` means that lava cannot set the state on fire. The odds of the
  component still apply.

This document does not read `lava_flammable`. The component is in the components of the block when all
states have the same value, and in `permutations` if not.

```json
"minecraft:flammable": {"catch_chance_modifier": 5, "destroy_chance_modifier": 20, "lava_flammable": "always"}
```

The component holds the odds of each state, after the rule of `waterlogged` of SIM-FIRE-008. The game gives
the odds 0 and 0 to each state with the property `waterlogged` true. The flag of fire from lava does not
depend on `waterlogged`. For example, `oak_slab` with `waterlogged` false has the value of the example above.
`oak_slab` with `waterlogged` true has `{"catch_chance_modifier": 0, "destroy_chance_modifier": 0,
"lava_flammable": "always"}`. A loader does not apply the rule of `waterlogged` again. The corpus holds the
result.

The update tool derives the values from the game, and never from a list that a person writes:

1. For each block, it reads the ignite odds and the burn odds that the running game holds for that block.
   The game holds them apart from the data pack, so a data pack cannot change them.
2. For each state, it applies the rule of `waterlogged` as the game does.
3. It compares the ignite odds with a probe of the survival of fire. It puts fire at P, air at P + D, and
   each state X at P + U. Fire stays exactly when the ignite odds of X are above 0. The tool stops on a
   difference.

The burn odds have no such probe, because no survival test reads them. The table of SIM-FIRE-008 gives the
values that the corpus must hold for the vanilla blocks.

## 4. When the test runs, and what occurs

**SUP-RUN-001** (`black_box_confirmed`, semantic, confidence high). The shape function of a subject
(SIM-SHP-001 step 3) must give this result:

1. If the shape update does not come from a tested direction (SUP-PRED-003), the result is the state of
   the subject. Nothing changes.
2. If not, and the subject can stay, the result is the state of the subject.
3. If not, the result is air. SIM-SHP-001 step 4 then destroys P.

The destroy is SIM-SET-004 with these results for an observer:

- A subject with a fluid changes to the block of that fluid. Thus a subject with `waterlogged` true,
  `seagrass` and both parts of `tall_seagrass` change to a water source (`source_suggested` for `seagrass`
  and `tall_seagrass`). All other subjects change to air.
- The subject drops the items of its block table, with the context of the second row of LOOT-SRC-002:
  the empty stack as the tool, and no entity. The item entities appear in the same tick. The packet
  order to a player is BRK-DRP-005.
- The destroy is a set with flags 3. Thus it makes neighbour updates and shape updates around P. A
  subject that stands on the removed subject is tested in the same tick, and so on up the chain.

A set with *keep-shape* makes no shape updates (SIM-SHP-001). A player sees a subject that lost its
support through such a set stay in its position. Its removal for support occurs at the next shape update from a tested
direction.

**SUP-RUN-002** (`source_suggested`, semantic, confidence high). The survival rule is also the support
test of PLC-SUP-001. A placement of a subject where the subject cannot stay is refused. The placement
reads the same survival rule and nothing else, so the light does not change the placement of a mushroom. The
results of PLC-PRT-004 for tall grass and the sunflower agree with SUP-VEG-002.

## 5. Survival rules of part 1

Each rule gives the predicate of a family as the update tool writes it (SUP-DATA-005), or the code rule of
the family (SUP-CODE-001). The offsets are
`[x, y, z]`. "Down" is `[0, -1, 0]`. For a block on a wall, `-facing` is the offset opposite to the
`facing` property of the state, and `facing` is the face that the predicate tests.

| Rule | Family | Support predicate | Tested directions |
|------|--------|-------------------|-------------------|
| SUP-VEG-001 | plants on a base | `matching_block_tag` of the tag of the plant, down | all |
| SUP-VEG-003 | mushrooms | `has_sturdy_face` `up`, `center`, down | all |
| SUP-VEG-004 | leaf litter | `has_sturdy_face` `up`, down | all |
| SUP-TORCH-001 | torches on a floor | `has_sturdy_face` `up`, `center`, down | default: `D` |
| SUP-TORCH-002 | torches on a wall | `has_sturdy_face` `facing`, at `-facing` | default: the attached side |
| SUP-SNOW-001 | snow layer | see the rule | all |
| SUP-CARPET-001 | carpets | `not` `matching_block_tag` `#minecraft:air`, down | all |
| SUP-PLATE-001 | pressure plates | `any_of` `has_sturdy_face` `up` `ring` and `center`, down | default: `D` |
| SUP-SIGN-001 | signs on a floor | `solid`, down | default: `D` |
| SUP-SIGN-002 | signs on a wall | `solid`, at `-facing` | default: the attached side |
| SUP-CACTUS-001 | cactus | see the rule | all |

SUP-VEG-002 (tall plants) is a behaviour, not a predicate.

### 5.1 Plants on a base

**SUP-VEG-001** (`black_box_confirmed`, semantic, confidence high). A plant of this family can stay when
the block at P + D is in the block tag of the plant. The corpus has this predicate already, in the short
form. This table gives the plants of part 1.

| Tag | Plants |
|-----|--------|
| `#minecraft:supports_vegetation` | `short_grass`, `fern`, `bush`, `firefly_bush`, `red_shrub`, `dandelion`, `golden_dandelion`, `poppy`, `blue_orchid`, `allium`, `azure_bluet`, `red_tulip`, `orange_tulip`, `white_tulip`, `pink_tulip`, `oxeye_daisy`, `cornflower`, `lily_of_the_valley`, `torchflower`, `open_eyeblossom`, `closed_eyeblossom`, `pink_petals`, `wildflowers`, `oak_sapling`, `spruce_sapling`, `birch_sapling`, `jungle_sapling`, `acacia_sapling`, `dark_oak_sapling`, `pale_oak_sapling`, `cherry_sapling`, `poplar_sapling` |
| `#minecraft:supports_wither_rose` | `wither_rose` |

The data pack gives the members of each tag. A data pack that changes a tag changes where the plant can
stay.

**SUP-VEG-002** (`black_box_confirmed`, semantic, confidence high). A tall plant has two parts, with the
property `half`. The parts are at P (`lower`) and P + U (`upper`). These blocks are tall plants of part 1:
`tall_grass`, `large_fern`, `sunflower`, `lilac`, `rose_bush`, `peony` and `pitcher_plant`.
`tall_seagrass` (SUP-SEAGRASS-002) and `small_dripleaf` (SUP-DRIPLEAF-001) are also tall plants. The shape
function of a tall plant runs for a shape update from each direction:

| Part | Shape update from | The removal for support of the part occurs when |
|------|-------------------|--------------------|
| `lower` | each direction | the `minecraft:placement_filter` of the block is false at P |
| `lower` | `U` | also when P + U does not hold the `upper` part of the same block |
| `upper` | each direction | P + D does not hold the `lower` part of the same block |

The tested directions are `source_suggested`. A shape update from a side changes the result only after a
set with *keep-shape* (SUP-RUN-001). A tall plant is not a subject with a predicate, because the
removal of one part is the cause of the removal of the other part. The removal of one part removes the
other part in the same tick, through the chain of SUP-RUN-001 Each removed part drops the items of
its own block table. LOOT-SRC-006 states the tables. For `sunflower`, one item drops when the base is removed and
when the upper part is removed first. Nothing drops when the lower part is set to air directly. The tables
of `tall_grass` and `large_fern` give `wheat_seeds` by chance, or nothing.

**SUP-VEG-003** (`black_box_confirmed`, semantic, confidence high). `brown_mushroom` and `red_mushroom`
can stay when the top face of the support shape at P + D passes the center test. The light at P does not
change the result (SUP-RUN-002). The tag `#minecraft:overrides_mushroom_light_requirement` does not
change the result. Its members pass the center test, and it is a rule of the spread of mushrooms.

**SUP-VEG-004** (`black_box_confirmed`, semantic, confidence high). `leaf_litter` can stay when the top
face of the support shape at P + D passes the full test.

### 5.2 Torches

**SUP-TORCH-001** (`black_box_confirmed`, semantic, confidence high). A torch on a floor can stay when the
top face of the support shape at P + D passes the center test. These blocks are torches on a floor:
`torch`, `soul_torch`, `copper_torch` and `redstone_torch`. This rule states only the support of
`redstone_torch`, not its signal. The other three use the same
predicate (`source_suggested`).

**SUP-TORCH-002** (`black_box_confirmed`, semantic, confidence high). A torch on a wall can stay when the
face `facing` of the support shape at P minus the `facing` vector passes the full test. These blocks are
torches on a wall: `wall_torch`, `soul_wall_torch`, `copper_wall_torch` and `redstone_wall_torch`. A torch
on a wall drops the item of the torch on a floor, for example `torch` for `wall_torch`. The other three use the same predicate (`source_suggested`).

### 5.3 Thin blocks on a floor

**SUP-SNOW-001** (`black_box_confirmed`, semantic, confidence high). `snow` (the snow layer) has this
predicate. All offsets are down.

```json
{"type": "minecraft:all_of", "predicates": [
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:cannot_support_snow_layer"}},
  {"type": "minecraft:any_of", "predicates": [
    {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:support_override_snow_layer"},
    {"type": "minecraft:has_sturdy_face", "offset": [0, -1, 0], "direction": "up", "shape": "collision"},
    {"type": "minecraft:matching_blocks", "offset": [0, -1, 0], "blocks": "minecraft:snow", "state": {"layers": "8"}}
  ]}
]}
```

The face test reads the collision shape, not the support shape. Thus leaves hold a snow layer, although
their support shape is empty. A snow layer with less than 8 layers does not hold a snow layer. With the
empty stack as the tool, a snow layer drops nothing, for each number of layers.

Observed (E10): a `/setblock` of `snow[layers=8]` with air at P + D, and with no block next to P, keeps the
snow layer, because the command keeps the original state when the shape functions give air. The snow
layer stays until a shape update from a tested direction reaches it. With `oak_fence` at P + W, the set of
the snow layer connects the fence. The change of the fence sends a shape update to the snow layer, so the
snow layer changes to air and the fence disconnects again. The order of the two sets does not change this
result. `snow[layers=7]` does not connect the fence, so it stays in the same test. With stone at P + D, the
snow layer stays and the fence stays connected.

**SUP-CARPET-001** (`black_box_confirmed`, semantic, confidence high). A carpet can stay when the block at
P + D is not air. These blocks are carpets: each block of `#minecraft:wool_carpets`, and `moss_carpet`. A
carpet on a carpet is a chain: the removal for support of the lower carpet removes the upper carpet in the
same tick.

**SUP-PLATE-001** (`black_box_confirmed`, semantic, confidence high). A pressure plate can stay when the
top face of the support shape at P + D passes the ring test or the center test. These blocks are pressure
plates: each block of `#minecraft:pressure_plates`. The
other plates use the same predicate (`source_suggested`).

### 5.4 Signs

**SUP-SIGN-001** (`black_box_confirmed`, semantic, confidence high). A sign on a floor can stay when the
state at P + D is solid. These blocks are signs on a floor: each block of `#minecraft:standing_signs`.

**SUP-SIGN-002** (`black_box_confirmed`, semantic, confidence high). A sign on a wall can stay when the
state at P minus the `facing` vector is solid. These blocks are signs on a wall: each block of
`#minecraft:wall_signs`. The states that hold a sign on a wall are the states that hold a sign on a floor.

### 5.5 Cactus

**SUP-CACTUS-001** (`black_box_confirmed`, semantic, confidence high). A cactus can stay when all of these
conditions are true:

1. No state at P + N, P + E, P + S and P + W is solid (SUP-SOLID-001).
2. No fluid at P + N, P + E, P + S and P + W is lava.
3. The block at P + D is `cactus`, or it is in the block tag `#minecraft:supports_cactus`.
4. The block at P + U is not `water`, `lava` or `bubble_column`. A waterlogged block at P + U does not
   stop the cactus.

Conditions 2 to 4 are `source_suggested`. Condition 1 reads the solid value, not a face test. Thus a fence
stops the cactus, although its collision shape is not the full block. Condition 2 reads the fluid tag
`#minecraft:lava`. These three blocks of condition 4 are the liquid blocks of the game.

This predicate gives the four conditions. The tested directions are `"all"`.

```json
{"type": "minecraft:all_of", "predicates": [
  {"type": "minecraft:not", "predicate": {"type": "minecraft:solid", "offset": [0, 0, -1]}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:solid", "offset": [1, 0, 0]}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:solid", "offset": [0, 0, 1]}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:solid", "offset": [-1, 0, 0]}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_fluids", "offset": [0, 0, -1], "fluids": "#minecraft:lava"}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_fluids", "offset": [1, 0, 0], "fluids": "#minecraft:lava"}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_fluids", "offset": [0, 0, 1], "fluids": "#minecraft:lava"}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_fluids", "offset": [-1, 0, 0], "fluids": "#minecraft:lava"}},
  {"type": "minecraft:any_of", "predicates": [
    {"type": "minecraft:matching_blocks", "offset": [0, -1, 0], "blocks": "minecraft:cactus"},
    {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:supports_cactus"}
  ]},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_blocks", "offset": [0, 1, 0], "blocks": ["minecraft:water", "minecraft:lava", "minecraft:bubble_column"]}}
]}
```

The removal of a cactus is not SUP-RUN-001. The shape function of a cactus always gives the state of the
cactus. When a shape update from any direction reaches a cactus that cannot stay, the server schedules a
block tick at P with a delay of 1 (SIM-SCH-003). When the tick runs (SIM-SCH-007) and the cactus cannot
stay, the server destroys P as SIM-SET-004 gives it. The cactus drops one `cactus` item in that tick. If
the cactus can stay when the tick runs, nothing changes.

A `/setblock` that is not strict runs the shape functions of the new state (`block-simulation.md`, note
"Block changes by commands"). Thus a cactus that a command sets next to a solid block breaks one game tick
later. A cactus that is set before the solid block breaks one game tick after the set of the solid block,
because that set sends a shape update to the cactus.

Observed (E10): in a frozen game, put sand at P + D and a cactus at P. A fence, a pane, bars or a wall at
P + W, set before or after the cactus, stops the cactus. After zero ticks the cactus is at P. After one tick,
P holds air, and one `cactus` item is at P. With air at P + W, the cactus stays for 20 ticks. The subjects
were `oak_fence`, `nether_brick_fence`, `glass_pane`, `iron_bars` and `cobblestone_wall`. Each of their
states in the test is solid by step 3 of SUP-SOLID-001.

### 5.6 Summary

| Rule | Drop with the empty stack |
|------|---------------------------|
| SUP-VEG-001 | its item (`oak_sapling`, `poppy`, `pink_petals`); `short_grass` and `fern`: `wheat_seeds` by chance, or nothing |
| SUP-VEG-002 | its block tables: `sunflower` one item; `tall_grass` and `large_fern` `wheat_seeds` by chance, or nothing |
| SUP-VEG-003 | its item |
| SUP-VEG-004 | its item, one for each segment |
| SUP-TORCH-001 | its item |
| SUP-TORCH-002 | the torch item |
| SUP-SNOW-001 | nothing |
| SUP-CARPET-001 | its item |
| SUP-PLATE-001 | its item |
| SUP-SIGN-001 | the sign item |
| SUP-SIGN-002 | the sign item |
| SUP-CACTUS-001 | one `cactus` item |

### 5.7 Blocks that features place

The rules of this part state only the survival test. Their drops are not in this document. A feature
uses the same test (`worldgen-feature.md`, FEA-SRV-001).

**SUP-CRYSTAL-001** (`black_box_confirmed`, semantic, confidence high). `ice_crystal`
can stay when the face `facing` of the support shape at P minus the `facing` vector passes the full test.

Observed (E11): with `facing` `up`, the crystal stays on `snow` with `layers` 8, `soul_sand` and
`cobblestone`. It goes on `oak_leaves` and `powder_snow`.

**SUP-PICKLE-001** (`black_box_confirmed`, semantic, confidence high). `sea_pickle` can
stay when one of these conditions is true:

1. The top face of the collision shape at P + D is not empty. The face area can be any part of the
   square.
2. The top face of the support shape at P + D passes the full test.

Observed (E11): the sea pickle stays on `oak_leaves` by condition 1, and on `snow` with `layers` 8 by
condition 2. It goes on `snow` with `layers` 7, because the collision shape of that state ends at 12
sixteenths and its support shape ends at 14 sixteenths. It goes on `powder_snow`.

The survival rule of `sea_pickle` is a code rule (SUP-CODE-001). Condition 2 is a `has_sturdy_face` leaf of
the vanilla form. Condition 1 has no leaf in the vanilla form, so the corpus cannot hold the `any_of` of
the two conditions. `sea_pickle` has no `minecraft:placement_filter`. Each shape update tests the rule, so
the tested directions are the six directions (`source_suggested`). Each state that passes the full test,
the center test or the ring test on its collision shape also passes condition 1.

**SUP-SEAGRASS-001** (`black_box_confirmed`, semantic, confidence high). `seagrass` can
stay when the top face of the support shape at P + D passes the full test, and the block at P + D is not
in the block tag `#minecraft:cannot_support_seagrass`. The tested directions are `"all"`
(`source_suggested`). This predicate gives the rule:

```json
{"type": "minecraft:all_of", "predicates": [
  {"type": "minecraft:has_sturdy_face", "offset": [0, -1, 0], "direction": "up"},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:cannot_support_seagrass"}}
]}
```

Observed (E11): `seagrass` stays on `soul_sand` and goes on `oak_leaves`.

**SUP-SEAGRASS-002** (`source_suggested`, semantic, confidence high). `tall_seagrass` is a tall plant
(SUP-VEG-002). Its `lower` part can stay when both of these conditions are true:

1. The conditions of SUP-SEAGRASS-001 are true.
2. The fluid at P is water with the level 8. A water source and falling water have the level 8.

The predicate of the `lower` part is the predicate of SUP-SEAGRASS-001 with one more leaf in `all_of`:

```json
{"type": "minecraft:matching_fluids", "offset": [0, 0, 0], "fluids": "#minecraft:water", "state": {"level": "8"}}
```

The field `state` of `matching_fluids` is in the vanilla form (SUP-PRED-001). Thus this rule is a support
predicate, not a code rule. At a shape update, P holds the subject, and the fluid of each part is a water
source (SUP-PRED-004). Thus condition 2 changes only the result of a placement and of a feature.

**SUP-SPORE-001** (`black_box_confirmed`, semantic, confidence high). `spore_blossom` can
stay when all of these conditions are true:

1. The bottom face of the support shape at P + U passes the center test.
2. The block at P + U is not in the block tag `#minecraft:unstable_bottom_center`.
3. The fluid at P is not in the fluid tag `#minecraft:water` (`source_suggested`).

The tested directions are the default of SUP-PRED-003, `U`. This predicate gives the rule:

```json
{"type": "minecraft:all_of", "predicates": [
  {"type": "minecraft:has_sturdy_face", "offset": [0, 1, 0], "direction": "down", "face_test": "center"},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_block_tag", "offset": [0, 1, 0], "tag": "minecraft:unstable_bottom_center"}},
  {"type": "minecraft:not", "predicate": {"type": "minecraft:matching_fluids", "offset": [0, 0, 0], "fluids": "#minecraft:water"}}
]}
```

The vanilla members of `#minecraft:unstable_bottom_center` are the fence gates. Their support shape has an
empty bottom face, so they fail condition 1 also. Condition 2 changes the result only for a data pack that
adds a block to the tag. A spore blossom holds no fluid. Thus condition 3 changes only the result of a
placement and of a feature (SUP-PRED-004).

Observed (E11): the spore blossom stays under `soul_sand` and `cobblestone`. It goes under `oak_leaves`.

**SUP-CARPET-002** (`black_box_confirmed`, semantic, confidence high). A side of
`pale_moss_carpet` attaches to its neighbour in that direction when the face of the neighbour toward P
passes the full test on the support shape or on the collision shape. A side with no such neighbour has the
value `none`. A carpet with `bottom` true sets each side that attaches to `low` or `tall` at a shape
update.

Observed (E11): a carpet with `bottom` true gets the west side `low` next to `oak_leaves` (by the
collision shape), `snow` with `layers` 8 (by the support shape) and `cobblestone`. The west side stays
`none` next to `powder_snow`.

**SUP-CARPET-003** (`source_suggested`, semantic, confidence high). `pale_moss_carpet` can stay
in these conditions:

- With `bottom` true: the block at P + D is not air. This is the predicate of SUP-CARPET-001.
- With `bottom` false: the block at P + D is `pale_moss_carpet` with `bottom` true.

The tested directions are `"all"`. This predicate gives the rule for `bottom` false:

```json
{"type": "minecraft:matching_blocks", "offset": [0, -1, 0], "blocks": "minecraft:pale_moss_carpet", "state": {"bottom": "true"}}
```

A carpet with `bottom` false and the value `none` on each of its four sides changes to air at each shape
update. This removal is a behaviour, not a predicate.

**SUP-CANE-001** (`source_suggested`, semantic, confidence high). `sugar_cane` can stay when one
of these conditions is true:

1. The block at P + D is `sugar_cane`.
2. The block at P + D is in the block tag `#minecraft:supports_sugar_cane`, and one of the four positions
   P + D + N, P + D + E, P + D + S and P + D + W passes the adjacent test.

A position passes the adjacent test when its block is in the block tag
`#minecraft:supports_sugar_cane_adjacently`, or when its fluid is in the fluid tag
`#minecraft:supports_sugar_cane_adjacently`. A waterlogged block holds water, so it passes the test.

This predicate gives the rule. Condition 2 reads the four offsets `[0, -1, -1]`, `[1, -1, 0]`,
`[0, -1, 1]` and `[-1, -1, 0]`. They are not axis steps, so the tested directions are `"all"` by the
default (SUP-PRED-005).

```json
{"type": "minecraft:any_of", "predicates": [
  {"type": "minecraft:matching_blocks", "offset": [0, -1, 0], "blocks": "minecraft:sugar_cane"},
  {"type": "minecraft:all_of", "predicates": [
    {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:supports_sugar_cane"},
    {"type": "minecraft:any_of", "predicates": [
      {"type": "minecraft:any_of", "predicates": [
        {"type": "minecraft:matching_block_tag", "offset": [0, -1, -1], "tag": "minecraft:supports_sugar_cane_adjacently"},
        {"type": "minecraft:matching_fluids", "offset": [0, -1, -1], "fluids": "#minecraft:supports_sugar_cane_adjacently"}
      ]},
      {"type": "minecraft:any_of", "predicates": [
        {"type": "minecraft:matching_block_tag", "offset": [1, -1, 0], "tag": "minecraft:supports_sugar_cane_adjacently"},
        {"type": "minecraft:matching_fluids", "offset": [1, -1, 0], "fluids": "#minecraft:supports_sugar_cane_adjacently"}
      ]},
      {"type": "minecraft:any_of", "predicates": [
        {"type": "minecraft:matching_block_tag", "offset": [0, -1, 1], "tag": "minecraft:supports_sugar_cane_adjacently"},
        {"type": "minecraft:matching_fluids", "offset": [0, -1, 1], "fluids": "#minecraft:supports_sugar_cane_adjacently"}
      ]},
      {"type": "minecraft:any_of", "predicates": [
        {"type": "minecraft:matching_block_tag", "offset": [-1, -1, 0], "tag": "minecraft:supports_sugar_cane_adjacently"},
        {"type": "minecraft:matching_fluids", "offset": [-1, -1, 0], "fluids": "#minecraft:supports_sugar_cane_adjacently"}
      ]}
    ]}
  ]}
]}
```

The removal of sugar cane is the removal of SUP-CACTUS-001. A shape update from each direction schedules a
block tick with the delay 1 when the cane cannot stay. The tick destroys P when the cane still cannot stay.
The four positions of condition 2 are not neighbours of P. A change at one of them sends no shape update to
the cane, so the cane stays until a shape update reaches P (SUP-PRED-002).

**SUP-LILY-001** (`source_suggested`, semantic, confidence high). `lily_pad` can stay when both of
these conditions are true:

1. At P + D, the fluid is a source of a fluid in the fluid tag `#minecraft:supports_lily_pad`, or the block
   is in the block tag `#minecraft:supports_lily_pad`. A waterlogged block holds a water source, so it
   passes this condition.
2. P holds no fluid.

The tested directions are `"all"`. This predicate gives the rule:

```json
{"type": "minecraft:all_of", "predicates": [
  {"type": "minecraft:any_of", "predicates": [
    {"type": "minecraft:matching_fluids", "offset": [0, -1, 0], "fluids": "#minecraft:supports_lily_pad", "state": {"source": "true"}},
    {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:supports_lily_pad"}
  ]},
  {"type": "minecraft:matching_fluids", "offset": [0, 0, 0], "fluids": "minecraft:empty"}
]}
```

Each leaf is in the vanilla form. The field `state` of `matching_fluids` reads the fluid property `source`
(SUP-PRED-001). The fluid `minecraft:empty` is the fluid of a state with no fluid. A lily pad holds no
fluid. Thus condition 2 changes only the result of a placement and of a feature (SUP-PRED-004).

**SUP-DRIPLEAF-001** (`source_suggested`, semantic, confidence high). `small_dripleaf` is a tall
plant (SUP-VEG-002). Its `lower` part can stay when one of these conditions is true:

1. The block at P + D is in the block tag `#minecraft:supports_small_dripleaf`.
2. The fluid at P is a water source, and the block at P + D is in the block tag
   `#minecraft:supports_vegetation`.

This predicate gives the rule for each `lower` state:

```json
{"type": "minecraft:any_of", "predicates": [
  {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:supports_small_dripleaf"},
  {"type": "minecraft:all_of", "predicates": [
    {"type": "minecraft:matching_fluids", "offset": [0, 0, 0], "fluids": "minecraft:water", "state": {"source": "true"}},
    {"type": "minecraft:matching_block_tag", "offset": [0, -1, 0], "tag": "minecraft:supports_vegetation"}
  ]}
]}
```

Each leaf is in the vanilla form, as for SUP-LILY-001. At a shape update, P holds the subject
(SUP-PRED-004). Thus a `lower` part with `waterlogged` true can stay
on a block of either tag. A `lower` part with `waterlogged` false can stay only on a block of
`#minecraft:supports_small_dripleaf`.

**SUP-FIRE-001** (`source_suggested`, semantic, confidence high). `fire` is a subject with a code rule
(SUP-CODE-001). It can stay when one of these conditions is true:

1. The top face of the support shape at P + D passes the full test.
2. A state at one of the six neighbours of P is flammable. P + D is one of the six.

Condition 2 reads the ignite odds of each neighbour from the field `catch_chance_modifier` of its
`minecraft:flammable` (SUP-DATA-006). A neighbour without the component is not flammable. The rule does
not read the burn odds or `lava_flammable`. No type of the vanilla form reads the ignite odds, so `fire` has
no `minecraft:placement_filter`. The tested directions are the six directions.

This is the survival of fire of `block-simulation.md`, SIM-FIRE-003. Each test of the survival of fire reads
this rule: the shape function of fire, the fire tick (SIM-FIRE-001, step 3), the placement side effect
(SIM-FIRE-009, step 1.2) and a feature (`worldgen-feature.md`, FEA-SRV-001).

The shape function of fire differs from SUP-RUN-001 only in step 2. A shape update from each direction
gives this result:

1. If fire cannot stay, the result is air. SIM-SHP-001 step 4 then destroys P, as SUP-RUN-001 states.
2. If fire can stay, the result is the fire placement state at P with the age of the current state
   (SIM-FIRE-003). This state can have other side properties than the current state, or it can be soul
   fire.

Thus the survival rule decides the removal, and the fire placement state decides only the new state. Some
examples:

- Fire above air has oak planks at P + N and at P + E, so `north` and `east` are true. A player removes the
  planks at P + E. Fire stays, because the planks at P + N are flammable. The new state has `east` false.
- A player then removes the planks at P + N. Fire changes to air.
- Fire on stone gets `soul_soil` at P + D. `soul_soil` passes the full test, so fire stays. The new state is
  soul fire (SIM-FIRE-003, edge cases).

### 5.8 Summary of the blocks that features place

"Data form" names the form of the rule in the corpus. "Code rule" means that the corpus holds no form of
the rule (SUP-CODE-001). The shape of each face test is the support shape, unless the column names another
shape.

| Block | Rule | Face test | Other conditions | Tested directions | Data form |
|-------|------|-----------|------------------|-------------------|-----------|
| `sea_pickle` | SUP-PICKLE-001 | P + D top: not empty on the collision shape, or full | none | all | code rule |
| `spore_blossom` | SUP-SPORE-001 | P + U bottom: center | not `#unstable_bottom_center` at P + U; no water at P | `U` | predicate |
| `cactus` | SUP-CACTUS-001 | none | no solid state and no lava at the four sides; `cactus` or `#supports_cactus` at P + D; no liquid block at P + U | all, through a block tick | predicate |
| `sugar_cane` | SUP-CANE-001 | none | `sugar_cane` at P + D, or `#supports_sugar_cane` at P + D with the adjacent test at one side of P + D | all, through a block tick | predicate |
| `snow` | SUP-SNOW-001 | P + D top: full on the collision shape | not `#cannot_support_snow_layer`; or `#support_override_snow_layer`; or `snow` with `layers` 8 | all | predicate |
| `small_dripleaf` | SUP-DRIPLEAF-001 | none | `#supports_small_dripleaf` at P + D; or a water source at P and `#supports_vegetation` at P + D | all | predicate, and SUP-VEG-002 |
| `lily_pad` | SUP-LILY-001 | none | a source of `#supports_lily_pad` fluid or a `#supports_lily_pad` block at P + D; no fluid at P | all | predicate |
| `seagrass` | SUP-SEAGRASS-001 | P + D top: full | not `#cannot_support_seagrass` at P + D | all | predicate |
| `tall_seagrass` | SUP-SEAGRASS-002 | P + D top: full | as `seagrass`; water with the level 8 at P | all | predicate, and SUP-VEG-002 |
| `brown_mushroom`, `red_mushroom` | SUP-VEG-003 | P + D top: center | none | all | predicate |
| `ice_crystal` | SUP-CRYSTAL-001 | `facing` face at P minus `facing`: full | none | the attached side | predicate |
| `fire` | SUP-FIRE-001 | P + D top: full | or a flammable state at one of the six neighbours (`catch_chance_modifier` of `minecraft:flammable` above 0) | all | code rule; the new state is the fire placement state of SIM-FIRE-003 |
| `leaf_litter` | SUP-VEG-004 | P + D top: full | none | all | predicate |
| `moss_carpet` | SUP-CARPET-001 | none | P + D is not air | all | predicate |
| `pale_moss_carpet` | SUP-CARPET-003 | none | `bottom` true: P + D is not air; `bottom` false: `pale_moss_carpet` with `bottom` true at P + D | all | predicate |

The tags in the table are in the namespace `minecraft`.

## 7. Unresolved

Each item names the experiment that decides it.

- **U3**: the placement test of the subjects other than the mushrooms (SUP-RUN-002). Experiment E9.

## 8. Experiments

Use a vanilla server of the game version of `assets/minecraft/version.json`, with
`online-mode=false`, `level-type=minecraft:flat` and `pause-when-empty-seconds=-1`. The experiments send
commands to the console only. No client is necessary. Force-load the columns of each experiment with
`forceload`.

Put each case of E1 to E4 in its own column, 3 blocks from the next case. Run all commands of one family
from one function, so that one dimension tick runs them. A command of the form
`execute if block <P> <subject> run data modify storage ...` records each result. Use the nether, above
its bedrock roof (`y` 200): the light there is 0 at each position.

| Experiment | Steps |
|------------|-------|
| E1 | For each family of section 5, take one subject and a base that holds it. For each state X of the survey: set the base at the supporting position, set the subject at P, set X at the supporting position, and record if P still holds the subject. |
| E3 | Do E1 with `oak_sign` and with `oak_wall_sign[facing=east]`. For each X that removes itself (rails, redstone wire, fire, soul fire), do the step again with a block under X. |
| E4 | Put the subject on its base. Set the base to air with `setblock ... strict`. Set `cave_air` at one of the six neighbours of P, or at no neighbour. Record if P still holds the subject. |
| E5 | In the overworld, in one function: a carpet on a carpet on stone, with a snow layer on top, then remove the stone. A sunflower on dirt, then remove the dirt. A torch on stone, then remove the stone, and test for an item entity near P. A sign and a wall sign with `waterlogged=true`, then remove the support. |
| E6 | For each subject, remove the supporting block with `setblock`. Wait one second. List the item entities with `execute as @e[type=item] run data get entity @s Item`. |
| E7 | In the overworld under the open sky, put `brown_mushroom` on stone, and change a neighbour. In the nether, put `glowstone` next to P, wait 3 seconds, put `brown_mushroom` on stone at P, and change a neighbour. |
| E9 | With a client, place one subject of each family of section 5 on a base that holds it, and on a base that does not hold it. |
| E10 | Freeze the game with `tick freeze`. Keep one client in spectator mode near P, so that the column ticks. Put P one block above the floor. For each subject of `oak_fence`, `nether_brick_fence`, `glass_pane`, `iron_bars`, `cobblestone_wall` and air: set sand at P + D and a cactus at P, and set the subject at P + W before or after them. Record P after 0, 1 and 20 ticks, and the `cactus` items at P after 1 tick. Then, with `oak_fence` at P + W, set `snow[layers=8]` at P with air or stone at P + D, and `snow[layers=7]` with air at P + D. Also set `snow[layers=8]` alone, and before the fence. Record P and the fence. |
| E11 | Put the pack of `tools/vanilla-server/experiments/sturdy-faces/make_pack.py` in a new flat world. Send the lines of `tools/vanilla-server/experiments/sturdy-faces/queries.commands` to the console. Each case puts a subject on stone, then sets the base under it or next to it, and records if the subject stays. Each seagrass case is 20 blocks from the other cases. |

## 10. Intentional deviations

No behaviour of this document differs from the game. The entries of this section record the three fields
of the corpus that extend the vanilla form (SUP-PRED-001). Each field has a default that gives the meaning
of the vanilla form.

The fields are valid only in the corpus. In a block predicate of a data pack, each of them is an unknown
field. The decode ignores it, as `registry.md`, REG-ENTRY-003, states, and the predicate has the meaning of
the vanilla form.

### SUP-DEV-001: The field `face_test` of `has_sturdy_face`

- **Rule:** SUP-PRED-001, with SUP-FACE-001.
- **Reference:** the vanilla form of `has_sturdy_face` has only the fields `offset` and `direction`
  (`registry-fields.md`, REG-FLD-322). It tests only the full test on the support shape.
- **Reason:** the center test and the ring test have no leaf in the vanilla form. Torches, mushrooms,
  pressure plates, hanging signs, lanterns, the bell and the spore blossom need them.
- **Visible to the client:** no.
- **Bug reference:** none.
- **Test:** a differential test compares the result of the survival rule, not the data form.

### SUP-DEV-002: The field `shape` of `has_sturdy_face`

- **Rule:** SUP-PRED-001, with SUP-FACE-002 and SUP-FACE-003.
- **Reference:** the vanilla form of `has_sturdy_face` reads only the support shape.
- **Reason:** the snow layer reads the full test on the collision shape (SUP-SNOW-001). The vanilla form
  has no leaf for it.
- **Visible to the client:** no.
- **Bug reference:** none.
- **Test:** as SUP-DEV-001.

### SUP-DEV-003: The field `state` of `matching_blocks`

- **Rule:** SUP-PRED-001.
- **Reference:** the vanilla form of `matching_blocks` has only the fields `offset` and `blocks`
  (`registry-fields.md`, REG-FLD-318). It does not read the properties of the block state. The field
  `state` of `matching_fluids` is in the vanilla form.
- **Reason:** the snow layer reads `snow` with `layers` 8 (SUP-SNOW-001). The pale moss carpet reads
  `pale_moss_carpet` with `bottom` true (SUP-CARPET-003).
- **Visible to the client:** no.
- **Bug reference:** none.
- **Test:** as SUP-DEV-001.
