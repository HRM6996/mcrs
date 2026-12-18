# RFD 58: The entity physics pass

- Authors: andreypfau
- State: discussion
- Labels: engine, physics, simulation

This RFD gives the shape of the entity physics pass of a dimension world. The pass moves every
server-simulated entity in one tick: collision, gravity and the push between entities. Read this
RFD before you change the pass, the body grid, the components of an entity that moves, or a write
from one entity to another.

The maintainer made the determinations in section "Maintainer determination". The author filled
in the rest. The text marks each detail of the author as a proposal.

## Terms

- **Pass**: the one parallel system that steps each server-simulated entity once in a tick.
- **Body**: an entity that the pass steps or that the pass reads as a neighbour. Mobs, items,
  falling blocks and players are bodies.
- **Body grid**: the spatial index of bodies that the pass reads for the push.
- **Rebuild**: the computation of the whole body grid from the components of the bodies.
- **Outbox**: the per-thread lists that the pass appends to.
- **Write queue**: the one queue of writes to entities: hits and impulses.
- **Apply step**: the one serial system that applies the write queue.

## Problem

1. **One component has many writers.** `MotionState` holds the whole old entity row: key, body,
   the living part, age, rest and the last path. The pass, `apply_entity_writes`, `project_motion`
   and the client receive write it. The grid owner cannot tell a write of the pass from another
   write by change detection. So the pass stamps a tick by hand (`Regrids.stepped`) and pairs
   `bypass_change_detection` with `set_changed`.
2. **The grid has an incremental owner.** `own_body_grid` keeps `BodyGrid` up to date with
   `GridSlot`, `TileEdits`, `SlotChange`, `PartWork`, `TileWork`, `Regrids`, the observer
   `leave_grid` and three `RemovedComponents` readers. It still visits every `GridSlot` in each
   tick. So the upkeep is not proportional to change, and a rebuild costs the same order.
3. **Copies exist only to feed the kernel.** `project_motion` copies ten attribute values into
   `Living.attributes`. `MobIntent` carries the choice of the AI into the pass, which merges it
   into `Living`. Both exist because the kernel takes `&mut EntityState`.
4. **Two step paths.** `drift` steps an entity outside the grid with no AI and no living part.
   `step` with `simulate` steps the rest. Each path repeats the wake, the age, the expiry and the
   test "moved". The tests already differ.
5. **Three write queues.** `PendingHits` with two `ApplyOrder` modes, `EntityWrites` with
   `MobIndex`, and the per-thread lists `CrowdCandidates` and `Expired` carry writes to entities.
   `apply_entity_writes` runs twice in a tick.
6. **Players are not bodies on the server.** No system writes a player row to `BodyGrid`, so mobs
   and players do not push each other on the server.
7. **The design document describes much that is not built.** `docs/physics-architecture.md`
   describes collider and explosion groups, dependency counters, an exact-parity mode and a player
   row table. No crate has `PositionRow`, `PlayerRows`, `ColliderGroup`, `ExplosionGroup` or
   `TickListSeq`. The cells that it describes exist, but a separate change cuts them.

## What is known

Each statement is a read of the code at `origin/main`, commit `d522153dc5`, unless the row says
otherwise.

| Fact | Value | Command |
|---|---|---|
| Writers of `MotionState` on the server | the pass, `apply_entity_writes`, `project_motion`; spawners insert it (`spawn_mob_entities`, `begin_falls`, `spawn_motions`) | `grep -rl MotionState crates --include='*.rs'` |
| The owner visits every slot | `slots.par_iter_mut()` in `own_body_grid` | `sed -n 90,96p crates/engine/entity/mcrs_minecraft_engine_entity_motion/src/body_grid_owner.rs` |
| A rebuild is the test oracle | `the_grid_that_the_pass_keeps_equals_a_rebuild` | `grep -n rebuild crates/engine/entity/mcrs_minecraft_engine_physics/tests/it/pass.rs` |
| Files that the migration deletes whole | 724 lines in 13 files: `body_grid_owner.rs`, `tile_edits.rs`, `regrids.rs`, `crowd_candidates.rs`, `expired.rs`, `grid_slot.rs`, `mob_intent.rs`, `motion_state.rs`, `entity_writes.rs`, `mob_index.rs`, `project_motion.rs`, `collider_ends.rs`, `entity_state.rs` | `wc -l` of these files |
| Unbuilt names of the document | no file in `crates/` has them | `git grep -l -e PositionRow -e PlayerRows -e ColliderGroup -e ExplosionGroup -e TickListSeq -- crates` |
| `ColliderEnds` | used only by a test; `BodyGrid::colliders` returns nothing | `grep -rn ColliderEnds crates` |
| The kernel writes the living part | input, speed and jump delay from `Steering`; never `Orientation` | `grep -n living crates/rules/physics/mcrs_minecraft_entity_tick/src/tick_entity.rs` |
| The pass reads blocks in place | `BlockWorld` over `WorldView`; the kernel appends block writes to `BlockAction`, and the pass clears the list after each step: nothing applies or reads them | `grep -n 'actions.clear' crates/engine/entity/mcrs_minecraft_engine_entity_motion/src/motion_step.rs` |
| Block writes are deferred | `place_blocks`, `begin_falls`, `break_blocks` and `/fill` write `BlockSetRequest`; `run_block_simulation` applies it in `WorldWrite` | `grep -rn BlockSetRequest crates --include='*.rs'` |
| Readers of `StepOutcome` | `decide_falls` and `step_items` read the start position of each body that the pass stepped in this tick; the damage apply reads it for a dead body; replication reads the kernel result. Each tests `is_of(tick)`; the pass writes the component with `set_if_neq` | `grep -rn 'is_of(' crates --include='*.rs'` |
| Hits are a plugin point | `PendingHits` with the sets `DamageSet::PacketFilter` and `DamageSet::Filter`, where a system can remove a hit | `crates/engine/entity/mcrs_minecraft_engine_damage/src/damage_set.rs` |
| Cells exist | `mcrs_minecraft_engine_cells`; `CellEntityIds` in `EntityPhysicsPlugin`; `BlockWorld` maps `Unavailable::Foreign` to unloaded | `ls crates/engine/host` |
| `BlockWorld::section` computes `SectionMasks` from the palette at each lookup | the cause of `SectionCache` | `sed -n 25,45p crates/rules/entity/mcrs_minecraft_collision_table/src/block_world.rs` |
| Baseline tick, current design | 3.64 ms (3.58 to 3.70) for 50,000 walkers, half of them with a `Steering`, and 50,000 items; 16 threads, Apple M4 Max | `CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER= cargo bench -p mcrs_minecraft_engine_physics --bench entity_pass -- --warm-up-time 2 --measurement-time 10` |

No measurement of the grid upkeep alone exists. No measurement of 100,000 mobs exists.

The pull request of branch `refactor/mob-ai-same-tick` brings AIT-LAG-013 to
`docs/spec/entity-ai-timing.md`. It is not on `main` yet. The rule says: a decision of the AI reads
the blocks that the physics of the same mob reads. A block write of the tick is visible from the
next tick. On that branch the AI runs after `TickSet::ClientInput` and before `TickSet::Simulate`,
reads blocks through `WorldView`, and still writes `MobIntent`.

## Maintainer determination

These are the maintainer's.

1. Physics runs as one parallel pass. It serves 100,000 mobs in one dimension world.
2. The body grid is rebuilt after each pass. Nothing keeps it up to date incrementally.
3. `MotionState` is split by writer. Each system writes only its own components.
4. One step path serves every kind of body.
5. A write to another entity goes through one write queue. One serial system applies the queue
   after the pass, in sorted order.
6. Players are in the body grid like other bodies.
7. A bench at 100,000 mobs proves the budget.
8. Logic without Bevy is a function over borrowed data: references, slices, iterators and small
   read traits. A Bevy query item passes straight in. No table, roster or snapshot copies ECS data
   so that a kernel can avoid a query.
9. An optimization does not make the code or the mental model more complex.
10. A dimension is one world. There are no cells, halos or shards in it. What crosses worlds goes
    through `DimInput` and `DimOutput`.

## Proposal

### State

Each value has one class from the skill `bevy-ecs`. This table is a proposal of the author.

| Value | Class | Owner | Cost |
|---|---|---|---|
| `Body`, `Gait`, `Orientation`, `Age`, `NoGravity`, `Travel` | authoritative | the pass | none |
| `Steering`: the command of the AI | authoritative | the AI | none |
| `AttributeInstances` of a mob and of a player: bases and modifiers | authoritative | `apply_attribute_edits`; the receive system on the client | none |
| `MotionAttributes`: the values of the movement attributes | derived, not stored for a mob | each reader computes it from the instances at its step | see "Attributes and effects" |
| `MotionEffects`: the effects that the motion reads | derived, not stored for a mob | the pass computes it from the active effects of the entity | `O(1)` per stepped body |
| the attribute and effect values in `LocalMotion` of the local player | materialized derived state of `AttributeInstances`, `Sprint` and `Abilities` | `write_motion_inputs`, when one of them changes | the walk step and the prediction log need a value at each input; a log cannot borrow a component |
| `MoveRules` of the local player | authoritative | a system of the host | none |
| the grid row of a body, the living flags | derived, not stored | computed by the rebuild from the components and from the attribute `scale` | `O(1)` per body |
| `BodyGrid` | materialized derived state of the bodies; a `GridRow` copies position, previous position, size and key, because the neighbours write their `Body` in parallel during the pass, so a query cannot read them | the rebuild system | see "Cost of the rebuild" |
| `Rest`: the skip of a fixed point (PHY-SKIP-001) | materialized derived state | the pass | one `Body` per entity; it pays back when a body is at rest |
| `StepOutcome`: start, end and kernel result of the last step | temporal fact of the last step | the pass | two vectors and three flags per entity |
| crowd hit, removal | temporal facts of one tick | the pass appends to the outbox | capacity is kept between ticks |
| hit, body entry | requests to the owner of a component | the write queue | capacity is kept between ticks |
| `Movers` | materialized work queue for replication | the pass | unchanged |

`StepOutcome` stays a component, because its readers read it for each stepped body in each tick.
On the server they are `decide_falls`, `step_items`, `apply_hits` and `publish_motion`.
A message would carry one entry for each body. It holds the `MovePath` of the step. Its tick stamp
`stepped_at` stays, and the pass is its only writer. Change detection cannot tell "stepped in this
tick": the pass writes the component with `set_if_neq`, and the damage apply runs only when hits
are pending, so it does not run in each tick.

### Tick phases

The phases are those of `TickSet`. The sync points are the ends of the phases.

1. **`DomainInput`**: spawns, commands, block-place wake (`StirredTiles`). A command appends a
   body entry to the write queue, for example for a teleport. The pass of this tick applies it.
2. **`ClientInput`**: the accepted moves of the players, then the hits of the attack packets.
   They go into the write queue, and the apply step applies them in the order of the packets
   (ATK-ORD-002). This apply point stays outside `GameTickSystems`: a packet hit applies also when
   the tick command freezes the tick.
3. **AI**, after `ClientInput` and before `Simulate`: each mob writes its own `Steering`. It
   reads blocks in place, as the pass does. The effect tick of a later domain runs before the AI
   (PHY-ATT-004).
4. **`Simulate`, rebuild**: one system computes `BodyGrid` from every body, players included.
5. **`Simulate`, pass**: `par_iter_mut` over the bodies. Each entity applies its own body
   entries of the write queue, reads the grid and the blocks, writes only its own components,
   and appends to the outbox.
6. **`Simulate`, drain**: one system appends the outbox to the write queue, and despawns the
   removed entities in one batched structural change. It does not sort.
7. **`WorldWrite`, block phases**: `BlockSimulationSet`, as today. It runs before the apply step.
   No rule of the specifications needs another order (PHY-BLK-001 only puts block writes after the
   pass).
8. **`WorldWrite`, apply step**: the sets `DamageSet::Collect` to `DamageSet::Apply`. The apply
   step sorts its part of the queue, then applies it.
9. **`WorldWrite`, merge point**: the grants of the AI proposals (AIT-CPL-002) and the claim
   arbitration (PHY-CMP-017). Grants and claims are not entries of the write queue. This RFD
   does not build them.
10. **`Project` and `Output`**: replication, as RFD 57 states.

The maintainer said "rebuilt after each pass". The author reads it as one rebuild between two
passes, and places the rebuild at the start of `Simulate`: after the pass of the previous tick and
after the inputs of this tick. Three reasons make this place necessary:

- PHY-CMP-021: the pass reads a player after the moves that the server accepted in this tick.
- A spawn of this tick is in the grid of this tick. A teleport of a mob is a body entry, so its
  row moves in the next rebuild.
- The apply step reads the grid that the pass read, as DMG-CRW-002 needs.

The pass reads the block storage in place, and no copy is made. A block write of the tick is a
`BlockSetRequest`, and `run_block_simulation` applies it in `WorldWrite`. So from `DomainInput` to
the end of `Simulate`, the storage holds the blocks at the end of the previous tick. That is the
state that PHY-CMP-009 names. The AI and the pass read the same blocks, as AIT-LAG-013 asks.

### Components and writers

This table is a proposal of the author. The types without "new" exist today. A `bevy` feature of
the rules crate derives `Component` on its type, as AGENTS.md permits. No wrapper type exists.

The maintainer ruled that each component has exactly one system that writes it, in every phase.
The spawn of an entity inserts its components; that is creation, not a second writer. A fact with
more than one source uses one of three forms, and no other:

- **Request.** The sources append entries to the write queue, and the one owner applies them in a
  stated order.
- **Command and current value.** The source writes its command in its own component. The owner
  of the current value takes the command and keeps the value.
- **Aspect.** Two facts that had one type get two components.

| Component | Crate (layer) | Holds | The one writer |
|---|---|---|---|
| `MotionKind` | `engine_entity_motion_state` (5) | the type data; no step height of a living type | none after spawn |
| `EntityUuid` | `entity_key` (4) | the order key (PHY-CMP-013) | none after spawn |
| `Body` | `motion_state` (4) | position, velocity, flags, support, fall distance, stuck | the pass |
| `Gait` (new) | `motion_state` (4) | the current input, jump input and mob speed; jump delay; the powder snow flag; the stable head yaw and count of the body turn | the pass |
| `Orientation` | `motion_state` (4) | the current yaw, pitch, head yaw and body yaw | the pass |
| `NoGravity` (new) | `motion_state` (4) | the flag of the save | the pass |
| `Travel` | `motion_state` (4) | the travel gate: open, or closed for `NoAI` (PHY-ORD-016) | the pass |
| `Age` (new) | `entity_tick` (4) | age and item phase | the pass |
| `Rest` | `entity_tick` (4) | awake, candidate or at rest, with a body | the pass |
| `StepOutcome` | `engine_entity_motion_state` (5) | start, end and kernel result of the last step | the pass |
| `Steering` | `motion_state` (4) | the command of the AI: input, jump input, mob speed, yaw, pitch and head yaw | the AI system of the mob |
| `AttributeInstances` | `entity_attribute` (4) | the bases of the type and the instances with their modifiers | `apply_attribute_edits`, from `AttributeEdit` messages |
| `Vitals` | `damage` (4) | health and the times of damage and death | the apply step; see below |
| `BodyGrid` (resource) | `body_grid` (4) | the rows of the push | the rebuild |

The pass is thus the one writer of each motion component of a body. Every other system sends a
request or writes its own command:

| Source | Form | Applied |
|---|---|---|
| a knockback, an impulse | a body entry of the write queue | by the pass, at the start of the step of the target, in the order `(writer_key, sequence)` |
| a command that sets the position, the velocity, `NoGravity` or `NoAI` | a body entry | the same |
| the AI: input, jump input, mob speed, rotations | `Steering` | by the pass, in each step after a write of `Steering` |
| the flying move control: set, clear or keep the flag `NoGravity` (PHY-ATT-002) | a field of `Steering` with three values, with that move control | by the pass, after the body entries. This is the order of the game: a command, then the tick of the mob |
| the move control of a `ghast`: the added velocity | a body entry of its own kind, because it is an event and not a state | by the kernel, after the cutoff of PHY-ORD-002 step 3 |

A living body is a body with `Gait`. A mob with an AI also has `Steering`. A host that moves a
mob by its own system removes the AI of that mob, and its system is then the one writer of
`Steering`.

**`Steering` and `Gait`.** The command of the AI and the current input are two facts: the current
input decays, and the command does not. The pass reads `Ref<Steering>`. In a step after a write
of `Steering`, the pass copies the command to `Gait` and `Orientation`. In each step it decays the
sideways input and the forward input of `Gait` at the end, after the travel step (PHY-INP-003).
The order of PHY-ORD-002 is: decay, AI, jump, travel. In mcrs the AI runs before the pass, so the
decay at the end of a step gives the same values:

| Tick | The game | mcrs |
|---|---|---|
| `n`, the AI writes `s` | decay, write `s`, travel with `s` | take `s`, travel with `s`, decay to `0.98 × s` |
| `n + 1`, no write | decay to `0.98 × s`, travel with it | travel with `0.98 × s`, decay |
| `n + 1`, the AI reads the sideways input | `0.98 × s` | `0.98 × s`, from `Gait` |

The AI makes its command from the current values of `Gait`, `Orientation` and `NoGravity`, and
replaces only the values that its operation sets. It writes `Steering` when the command differs
from the current values, not when it differs from its last command. Thus:

- a mob that moves gets a write in each tick, because the forward input decayed;
- the operation `wait` sets only the forward input to 0 (PHY-ATT-002). The sideways input and the
  mob speed keep their current values, and the sideways input decays on, as in the game. After
  one write the command equals the current values, and the AI writes no more;
- a `parrot` that waits commands "clear" for `NoGravity`. When a command set the flag, the
  command of the AI differs from the current flag, so the AI writes and the pass clears the
  flag, as in the game (U16).

When the squared length of the current input is less than `1.0E-7` and the jump input is false,
the pass sets the sideways input and the forward input to 0. The travel step adds nothing for
such an input (PHY-INP-002), so no result changes, and the value is a fixed point. Section "The
state hash" needs this.

**The dying state.** The pass does not read `Steering` for a body in the dying state. It sets the
input, the jump input and the mob speed of `Gait` to 0. Section "The dying state and `NoGravity`"
states the travel step.

**The body turn** (GOAL-CTL-006 of `mob-goals.md`) is a step of the pass, after the kernel. It is
a function of `mcrs_minecraft_mob_control`. It runs for each living body whose type has a head
yaw limit, also in the dying state or with `Travel` closed. The limit is type data of
`MotionKind`. The count stops at 20, where the result does not change. A body is a fixed point
only when the body turn also changed nothing, so a body with a lower count does not come to
rest. The pass thus sees the turn when it decides `Movers`. Today the body turn runs in the next
AI step, and never for a dead mob.

**The removal.** A body whose death time is 20 or more does no step. The pass appends its removal
before the kernel runs (PHY-ORD-019 step 1). Today such a body does one more step.

**`Vitals`.** Today `tick_vitals` counts the times down, and the apply step sets them. The author
proposes the end tick of each time in place of a counter. The hurt time and the death time are
then functions of the tick, the apply step is the one writer, and `tick_vitals` and `VitalsWork`
go. This is a change of the damage domain with its own pull request, after step 3. Until then
`Vitals` has two writers for a mob. For a player, `respawn_players` is one more.

**Wake.** The pass wakes a body at rest when a body entry names it, when `Steering`, `Vitals` or
`AttributeInstances` changed since its last run, when its death time counts, when a push or the
crowd rule moves it before the kernel runs, or when a section of its read zone loads or unloads
(PHY-SKIP-002). No other system writes `Body`, so the pass needs no test of a foreign write. The
stamp `Regrids.stepped` and the pairs of `bypass_change_detection` and `set_changed` on
`MotionState` go. The write of `StepOutcome::stepped_at` through `bypass_change_detection` stays:
it is a write of the pass to its own component.

**Where a request costs time.** The game writes the state of the target at once. A request waits
for the next step of the target:

| Request | The motion | What reads the old value |
|---|---|---|
| a knockback from a packet, before the AI | the pass of the same tick, as in the game (ATK-ORD-002) | the AI of that tick reads the velocity before the knockback. AIT-RFX-006 says that the reflex sees the hit in the same tick. It sees the health and the hurt time, not the velocity |
| a knockback or an impulse from the apply step in `WorldWrite` | the pass of the next tick, as in the first text of this RFD | the velocity packet, a save and `/data get` between the two ticks. The first text wrote `Body.velocity` in `WorldWrite`. A mob with `NoAI` shows its new velocity one tick later (PHY-ORD-016) |
| a command that sets `NoGravity`, `NoAI`, the position or the velocity | the pass of the same tick | a command of the same tick that reads the value after its own write. The AI and the rebuild of that tick read the old position, so the body pushes from its old row for one tick |

The rows of the last column are results that differ from the game. They go to the maintainer as
open question 1.

The client runs the same pass for the entities that it simulates (`simulated_step`). Today its
receive systems and `orb_interpolation` also write `MotionState`. After step 3 they append body
entries: the position, the velocity and the rotation of a packet. The pass of the client is then
the one writer there too, and a packet acts in the next step of the client.

A player is a body with its own components: `Transform` and the player state. The pass does not
step a player. The rebuild reads the player components and writes a player row. The server does
not push a player: the pass queues a push only for a mob, and a player row exists so that the
player pushes mobs. One position component for every entity is its own change, step 6 of the
migration.

### The dying state and `NoGravity`

The maintainer ruled on U15 and U16 of `docs/spec/entity-physics.md`.

- **U16, as the game.** `NoGravity` is one flag. A command, the save and the flying move control
  set it, and the last request wins. A `parrot` from a summon with `NoGravity` true falls after
  its first step that is not a move. A save and `/data get` show the value of the game.
- **U15, a deviation: a dead body falls.** A living body in the dying state does the travel step
  of a walker, with the gravity of its attribute and with no input. It does not read `NoGravity`,
  and it does not use the travel step of the flier category. The flag keeps its value for the
  save.

So one rule covers each type. A dead `bee`, `parrot` or `wither` falls, and so does a dead
`allay`, `ghast`, `phantom` or `happy_ghast`. In the game the first three float and drift with
their last vertical input for 20 ticks, and the flier category does not fall (PHY-ORD-019). Two
more results follow from the one rule:

- a dead mob that a command gave `NoGravity` also falls. In the game it floats;
- a dead mob with `NoAI` does not fall, as in the game, because its travel gate is closed.

The rule costs one test of the dying state in the kernel, where the gravity and the travel step
are selected. It needs no field and no rule for the save.

### Attributes and effects

This section is a proposal of the author.

A mob and a player read a movement attribute by the same rule: the value of the instance at the
time of the read, with no cache (PHY-ATT-001). So the model is one: the attribute instances are
the truth, and `MotionAttributes` is the value that a kernel takes.

```rust
impl MotionAttributes {
    pub fn of(instances: &AttributeInstances) -> Self;
}
```

- The component is one: `AttributeInstances` of `mcrs_minecraft_entity_attribute`. A player has
  it on both sides, and a mob has it on the client. On the server a mob has `MobAttributes`,
  which is the same instances without the bases. Step 3 gives a server mob `AttributeInstances`
  and deletes `MobAttributes`, with the second branch of `apply_attribute_edits`. Ten files name
  `MobAttributes`. The cost is about 40 bytes for each mob. The pass then reads a type of layer 4,
  and the bases come with the component.
- `MotionAttributes` stays a plain `Copy` value of `mcrs_minecraft_motion_state`. `travel`,
  `tick_entity`, `tick_player` and the prediction log already take it.
- The pass calls `MotionAttributes::of` for each living body that it steps. The value lives on the
  stack of that step. No attribute writer runs inside the pass, so one read for one step equals a
  read at each use. The modifier of the frozen ticks of a later domain changes after the pass,
  and it acts in the next tick (PHY-ATT-003).
- A living body with no `AttributeInstances` reads the attribute defaults. That is a body of a
  host with no entity type. Spawn gives each mob the component with the bases of its type
  (ATR-BASE-003), so no mob reads a default in place of a base. 19 types have another base of
  `step_height`, and 7 types have another base of `jump_strength`. `MotionRow::step_height` goes
  for a living type.
- The player kernel takes the same value. `movement_speed` and `sneaking_speed` have no reader
  in the mob kernel: the AI reads the first, and only a player has the second. They leave
  `MotionAttributes` and become fields of `PlayerState`, beside `sprint_speed`. So the function
  builds only what each kernel reads: `gravity`, `step_height`, `jump_strength`, `scale`,
  `movement_efficiency`, `bounciness`, `friction_modifier` and `air_drag_modifier`.
- On the client, `write_motion_inputs` stays the one owner of the values in `LocalMotion`. It
  calls the same function when `AttributeInstances` changes. The function replaces
  `motion_attributes` of `mcrs_minecraft_client_player`. This is a materialized value with one
  owner, not a second truth: the prediction log needs the value at each input.
- The AI reads `step_height`, `movement_speed` and `flying_speed` from `AttributeInstances` at its
  own step, not from a copy. The rebuild reads `scale` the same way, for each living body.
- A field has a reader in the kernel. `flying_speed`, `safe_fall_distance` and
  `fall_damage_multiplier` come with their first reader.

The cost is not measured. One call is 8 reads of a value. Each read is a mask test, a linear
find in the static slice of the type, and a find in the sorted instances of the entity. An
instance with modifiers is folded in three passes over its modifiers, one for each operation. A
mob with no modifier touches no heap. There is no `HashMap` and no string. The rebuild adds one
read of `scale` for each living body.

The measurement comes first. The bench scenes put their modifiers on `gravity`, `scale` and
`step_height`, which the mob kernel reads. A modifier of `movement_speed` costs the pass nothing.
The pull request states the tick with and without modifiers. If the tick misses the budget, the
result goes to the maintainer with the numbers. This RFD does not choose a cache before that.

Options not chosen:

- **A copy in a component** (`Living.attributes` with `project_motion`). It is a materialized
  projection with a second owner, and it was the source of the wrong bases.
- **The kernel borrows the instances.** The player kernel cannot use it, because the prediction
  log needs a value. So mobs and players would have two kernel inputs for one rule.
- **`MobAttributes` stays, and the pass takes the bases from the entity type.** The pass then
  depends on the mob crates for a read, and a host learns two components for one fact.
- **A read trait with two hosts.** It adds a generic parameter to each kernel function, where
  people build. One value type gives the same result.

The effects follow the same rule. The set of active effects of an entity (EFX-INS-001 of
`status-effects.md`) is the truth. No crate has it yet. `MotionEffects` is the value that the
kernel takes: `slow_falling`, `levitation`, `jump_boost`, `weaving` and `blindness`.

- The pass passes `MotionEffects::default()` for a mob until the effect domain exists. Then the
  pass computes the value from the active effects of the entity at each step, as it does for the
  attributes. No `MotionEffects` component exists on a mob.
- `speed`, `slowness` and the frozen ticks are modifiers of `movement_speed` (EFX-ATT-002). They
  are not fields of `MotionEffects`.
- The client keeps `MotionEffects` in `PlayerState`, for the reason of the attributes.
- The system set `MotionEffects` of `engine_entity_motion_state` is not this value. Step 5 gives
  the set another name, when the drain replaces its systems.

Options not chosen: a field of `Gait`, which gives the component a second writer; a part of
`MotionAttributes`, which mixes two sources with different packets; a `MotionEffects` component,
which is `project_motion` again.

### Levers of a host

A host changes the motion of a mob through the data of the game, not through a parallel
mechanism:

| Lever | How |
|---|---|
| speed, step height, gravity, scale, jump strength | an `AttributeEdit` for a modifier or a base |
| the move of a mob | its own system writes `Steering`, in place of the AI |
| no gravity, no travel, an impulse | a body entry of the write queue |

This RFD decides issue #1295, the levers of the local player. They are one component, `MoveRules`
(new), a value type of `mcrs_minecraft_player_motion_state`:

```rust
pub struct MoveRules {
    pub speed_factor: f32,
    pub may_sprint: bool,
    pub may_jump: bool,
    pub pose: Option<Pose>,
}
```

- The default is `1.0`, true, true and `None`, which is the game.
- `speed_factor` multiplies the sideways and the forward input, where the item multiplier of
  PHY-INP-001 does. With `may_sprint` false, the start conditions of PHY-INP-008 are false and
  the sprint state stops (PHY-INP-009). With `may_jump` false, the jump input of the step is
  false. A `pose` replaces the pose that PHY-BOX-006 selects.
- The one writer is a system of the host. The component is on the player entity.
- `MoveRules` is a field of `PlayerInput`. The walk step copies the component into the input of
  the tick. The prediction log holds the inputs, so a replay uses the rules of each past tick.
- It is not a part of `AttributeInstances`. `update_attributes` replaces the modifiers of an
  instance on the client, so a modifier that only the client adds does not last. A
  `jump_strength` of 0 does not stop a jump with `jump_boost` (PHY-INP-005).

The server has the same component on its player entity, and the server code that checks or
replays a move of the player reads it there. No second type exists. The game has no packet for
it. So a host that sets it on the server also sends it to its own client, through a channel of
the host, and the host system of the client writes the component. For a vanilla client, the
server keeps the default and uses the levers of the game (PHY-INP-025): an attribute, an effect,
the food level.

A bot on a vanilla server sets the component only on its side. A rule that restricts is a legal
input for that server: no sprint, no jump, a `speed_factor` below 1. A `speed_factor` above 1, or
a pose that the server does not select, can fail the move checks of the server.

A forced jump is an input, and belongs to #1294. Issues #1293 and #1294 touch no component of
this RFD.

### Kernel outline

The outline is a proposal of the author. Names can change in review.

```rust
pub struct Moving<'a> {
    pub key: EntityUuid,
    pub kind: &'a MotionRow,
    pub body: &'a mut Body,
    pub age: &'a mut Age,
    pub rest: &'a mut Rest,
    pub no_gravity: bool,
    pub living: Option<LivingMoving<'a>>,
}

pub struct LivingMoving<'a> {
    pub command: Option<&'a Steering>,
    pub gait: &'a mut Gait,
    pub orientation: &'a mut Orientation,
    pub attributes: MotionAttributes,
    pub effects: MotionEffects,
    pub travel: Travel,
    pub walks_on_powder_snow: bool,
    pub alive: bool,
}

pub fn tick_entity<W: CollisionWorld, B: BodyView>(
    view: View<'_, W, B>,
    side: Side,
    moving: Moving<'_>,
    wake: Wake,
    actions: &mut Vec<BlockAction>,
    scratch: &mut Scratch,
) -> TickOutcome;

pub fn push_entity<B: BodyView>(
    bodies: &B,
    of: &GridRow,
    rules: &PushRules,
    stream: &KeyedStream,
    velocity: &mut DVec3,
    scratch: &mut Scratch,
) -> PushOutcome;
```

- `Moving` holds borrows of one query item. It copies no component. `attributes` and `effects` are
  values that the pass computes for this step; no component holds them.
- `command` is the `Steering` of the mob in a step after a write of it, else `None`.
- The pass applies the body entries of the target before it calls the kernel.
- `walks_on_powder_snow` has no writer today. It is an input that the pass passes as false, until
  the equipment domain computes it from the boots.
- `BodyView`, `CollisionWorld` and `push_entity` stay as they are. The pass gives `BodyGrid` to
  every body. A body outside the grid, such as an item, has no own row and gets no push.
- `EntityState` and `Living` go. `MotionAttributes` and `MotionEffects` stay as values.

### The write queue

This section is a proposal of the author.

The write queue is the one place of requests to an entity. It has two lists, one for each owner
that applies them:

- **Hits.** `PendingHits` becomes this list; its name can change in review. The apply step
  applies it, and is the writer of `Vitals`.
- **Body entries.** `EntityWrites` becomes this list. The pass applies it, and is the writer of
  the motion components.

```rust
pub struct EntityWriteEntry<W> {
    pub target: Entity,
    pub target_key: EntityUuid,
    pub writer_key: WriterKey,
    pub sequence: u32,
    pub write: W,
}

pub struct HitWrite {
    pub hit: Hit,
    pub crowd: Option<CrowdCount>,
    pub knockback: Option<Knockback>,
}

pub enum BodyWrite {
    Impulse(DVec3),
    Knockback(Knockback),
}
```

The rest of this section, up to the body entries, is about the hits.

One apply function serves both apply points, and it has no order mode. It applies the entries in
the order of the queue. A sort system in `WorldWrite` replaces `ApplyOrder`:

1. The packet systems append in the order of the packets. The apply step runs once after them,
   before the AI and the pass (ATK-ORD-002, AIT-RFX-006). It does not sort.
2. The drain and the writers in `DamageSet::Collect` append. The apply step in `WorldWrite`
   sorts this part by `(target_key, writer_key, sequence)` first (PHY-CMP-015). The
   write tick is the same for each entry, so it is not a part of the key.

The sets `DamageSet::PacketFilter` and `DamageSet::Filter` stay. A plugin removes an entry there,
before each apply. This is the plugin point that AGENTS.md asks for.

For each entry the apply step does this:

- A hit applies through the one damage function of `mcrs_minecraft_engine_damage`. A crowd hit
  first subtracts the bodies that died earlier in the same crowd (DMG-CRW-002). The row of a dead
  body comes from `BodyGrid` at the start position of its `StepOutcome`. The grid is still the one
  that the pass read. A player has no `StepOutcome`, because the pass does not step it. Nothing
  moves a player between the rebuild and the apply step, so the row of a dead player comes from
  `BodyGrid` at the current position of the player.
- The knockback of a hit is computed when the hit applies, from the result of the hit. A
  rejected hit gives no knockback, a `NO_KNOCKBACK` damage type removes the direction, and a
  knockback builds on the earlier knockbacks of the same batch. So a knockback is a field of the
  hit entry, not an impulse that is queued before the hit applies. `Knockback` is a value type of
  `mcrs_minecraft_engine_damage`: the strength and the yaw of the attack, and the position of the
  attacker. The default knockback moves the target away from that position (DMG-KB-001 step 2).
  The extra knockback uses the strength and the yaw (ATK-KB-002). The vanilla attack crate fills it.
- An accepted hit with a knockback appends a body entry for the target. The apply step does not
  write `Body`.

A body entry is a request to the pass: an impulse, a knockback, or a value that a command sets.
A kind comes with its first source. Step 3 has the impulse of `EntityWrites`, and step 5 adds the
knockback. One
system sorts the body entries by `(target_key, writer_key, sequence)` before the pass. The pass
is parallel, so each body finds its own entries by its key in the sorted list, and applies them
in that order before its step. An empty list costs one test for each body. The drain clears the
list. The pass computes a knockback against the velocity at that time, so a knockback builds on
the earlier knockbacks of the same batch (DMG-KB-001).

So `ApplyOrder` and `apply_entity_writes` go. `EntityWrites` becomes the list of body entries.

The outbox is one `Parallel<Vec<PassEntry>>`. A `PassEntry` is a crowd hit, an own hit of
DMG-ORD-002 (step, inside, fall, freezing), or a removal. It replaces `CrowdCandidates` and
`Expired`. Today the kernel records the step, inside and fall actions as `BlockAction`, and the
pass drops them, so only the crowd hit applies. The new variant carries these hits.

Today no entry of the pass targets another entity: a crowd hit targets its own writer. A row names
its entity through its key: the drain or the apply step looks up the `Entity` in `MobIndex`. Thus
`BodyGrid` has no type parameter.

### Cost of the rebuild

Let `n` be the count of bodies and `t` the count of occupied tiles of 32 by 32 blocks.

1. The rebuild visits each body in parallel and appends one `GridRow` to a per-thread list: `O(n)`.
   A row is under 100 bytes, so 100,000 rows write under 10 MB.
2. It sorts the rows by tile and key: `O(n log n)`.
3. It writes the bucket index of each occupied tile: `O(t × 1025)`, as `TileBodies::fill` does
   today with buckets of one block.
4. It sets the reach to the largest half width of this tick. Today the reach only grows.

The rows, the index and the map keep their capacity between ticks. `BodyGrid::swap` inserts a tile
with `entry().or_default()`, so a new occupied tile allocates. The proposal of the author: the
rebuild keeps a tile that becomes empty, and removes it after 600 ticks (30 seconds) with no body.
Memory is then bounded by the tiles of the last 30 seconds. A steady tick allocates nothing. The
pass already visits every body, so the rebuild does not change the order of the tick cost. The
upkeep of today also visits every slot. The bench decides whether step 3 needs a coarser bucket.
That change is a constant, not a new mechanism.

### Bench and pass criteria

The bench extends `TestScene` of `mcrs_minecraft_engine_physics_fixtures` and the benches of
`mcrs_minecraft_engine_physics`. The scenes and the numbers are proposals of the author.

- **Spread**: 100,000 mobs on a flat floor, half of them with a `Steering`, and 100 player rows.
- **Pens**: 100,000 mobs in pens of 30 on 2 by 2 blocks. The crowd rule is active.
- **Rebuild alone**: the rebuild of 100,000 rows, as a separate bench function.
- **Upkeep alone**: `own_body_grid` of today on the spread scene. It is the baseline of criterion 2.

Each mob has real attribute instances with modifiers of `gravity`, `scale` and `step_height`, so
the bench pays the cost of the attribute read. Today
`TestScene` builds `Living::of` with default values. The measured tick is the rebuild, the pass,
the drain and the apply step. It excludes the AI, which has its own bench. The reference machine
is the machine of the baseline row: Apple M4 Max. Each run reports 8 and 16 threads.

The criteria:

1. The median tick of each scene is at most 10 ms on 8 threads. A tick is 50 ms. The maintainer
   set this budget (resolved question 8).
2. On the spread scene, the rebuild costs no more than the upkeep that it replaces. The baseline
   is the bench "Upkeep alone" of step 1 of the migration.
3. A test with a counting allocator shows zero allocations in a steady tick of 10,000 mobs. A
   steady tick has the same set of occupied tiles as the tick before it.
4. After 200 ticks, the state of each scene is the same bit for bit on 1 thread and on 8 threads
   (RFD 2: the result does not depend on the count of threads).

### The state hash

The thread-count tests of step 1 hash the debug text of `MotionState`. That text has the
attribute copy, `Rest` and the last path, which the split removes or which are not truth. The
hash of step 3 has only the truth, so it is the same before and after the split. The bodies are
in the order of `EntityUuid`. Each `f32` and `f64` goes in as its bits. The fields:

- `EntityUuid`;
- `Body`: position, velocity, each flag, the supporting block, the fall distance, the stuck
  multiplier;
- `Gait`: the current input, jump input and mob speed, the jump delay, the powder snow flag. The
  fields of the body turn come with the commit of the body turn;
- `Steering`, when the body has one;
- `Orientation`: yaw, pitch, head yaw, body yaw;
- `NoGravity`, `Travel`;
- `Age`: age and item phase;
- `Vitals`: each field, when the body has one.

`Rest`, `StepOutcome` and the attribute values are not in the hash. They are derived, or facts of
one step.

`Rest` must not change a field of the hash. A body at rest does no step, so its input does not
decay. Without the rule of the fixed point in section "Components and writers", an input below
the threshold decays on in a run without `Rest` and stops in a run with it, and step 8 moves the
goldens for no visible reason. With that rule the input at rest is 0 in both runs. Thus step 8
deletes `Rest` with the goldens unchanged, and a golden that moves there shows a defect of
`Rest`. The fields of the body turn follow the same rule: a body with a count below 20 is not at
rest.

Step 2 of the migration needs no change for the new rules. Step 1 needs two: the hash, and the
modifiers of the scenes. The `scale` modifier makes the body smaller, because a pig in a pen has
0.1 blocks of room. The baseline "Upkeep alone" of criterion 2 was measured on the old scene, and
step 2 deleted the upkeep. So the author measures it again at the commit of step 1 with the new
scene, and the pull request body has both numbers.

### Crates

This RFD adds no crate. The layers are those of AGENTS.md.

| Crate | Layer | Change |
|---|---|---|
| `mcrs_minecraft_motion_state` | 4 rules | `Gait`, `NoGravity`, `MotionAttributes::of`; `Steering` gets the rotations; `bevy` derives; `Living` and `MotionRow::step_height` of a living type go. It depends on `mcrs_minecraft_entity_attribute` |
| `mcrs_minecraft_entity_tick` | 4 rules | `Moving`, `Age`; the new `tick_entity`; `EntityState` goes |
| `mcrs_minecraft_body_grid` | 4 rules | the rebuild function; `ColliderEnds` goes |
| `mcrs_minecraft_engine_entity_motion_state` | 5 engine | `MotionState`, `MobIntent`, `GridSlot` go |
| `mcrs_minecraft_engine_entity_motion` | 5 engine | the rebuild system, the pass with the body turn, the outbox, the drain; the upkeep goes. It depends on `mcrs_minecraft_mob_control` |
| `mcrs_minecraft_engine_physics` | 5 engine | the plugins, the bench |
| `mcrs_minecraft_engine_damage` | 5 engine | the write queue and the apply step; `ApplyOrder` goes |
| `mcrs_minecraft_engine_mob` | 5 engine | `apply_entity_writes` goes; `EntityWrites` holds the body entries; `MobIndex` stays |
| `mcrs_minecraft_player_motion_state`, `mcrs_minecraft_player_tick` | 4 rules | `MoveRules`, a field of `PlayerInput`; `movement_speed` and `sneaking_speed` are fields of `PlayerState` |
| `mcrs_minecraft_client_local_player` | 5 engine | the walk step copies `MoveRules` into the input |
| `mcrs_minecraft_engine_mob_ai` | 5 engine | writes `Steering`; reads `AttributeInstances`; its body turn goes to the pass |
| `mcrs_minecraft_engine_mob_attributes` | 5 engine | `MobAttributes`, `project_motion` and `motion_field` go |
| `mcrs_minecraft_client_player` | 5 engine | `motion_attributes` goes; it calls `MotionAttributes::of` |
| `mcrs_minecraft_engine_entity_motion_replication` | 5 engine | reads the split components |
| `mcrs_minecraft_client_entity` | 5 engine | writes the split components from packets |
| `mcrs_minecraft_vanilla_falling_block`, `_item_entity`, `_player_attack`, `_command_set` | 6 vanilla | read the split components; knockback is a field of the hit entry |

## Migration

The migration starts after the cut of the cells merges. Each step is one commit that builds and
passes its tests. A step deletes the types it names.

1. **Baseline.** Add the four bench scenes, the allocation test and the thread-count test to
   today's code. Record the numbers in the pull request body. Deletes nothing.
2. **Rebuild the grid.** Add the rebuild system at the start of `Simulate`. Deletes
   `own_body_grid`, `GridOwner`, `PartWork`, `TileWork`, `TileEdits`, `TileBatch`, `Departure`,
   `Arrival`, `SlotChange`, `Regrids`, `stepped_since`, `leave_grid`, `GridSlot` and
   `ColliderEnds`. `movers_pending` and `step_effects_pending` test only their queues. The dead row
   of the damage apply comes from the grid. Today `GridSlot` selects `drift`. A body with no
   living part has no row, so after this step the pass selects `drift` when the body has no
   living part and no `MobIntent`. After step 3, the test is only the living part.
3. **Split `MotionState` by writer; the AI writes its own command.** This step comes after the
   same-tick AI change merges. Steps 1 to 3 are one pull request, as the maintainer ruled. The
   commits of step 3 are in this order. Each one builds. A `refactor` commit changes no golden,
   and a commit that changes a golden names its rule in its message.
   1. `test`: the thread-count tests hash the fields of section "The state hash". The bench
      scenes put their modifiers on `gravity`, `scale` and `step_height`. The goldens and the
      baseline numbers change once, for the reason "hash and scene".
   2. `fix`: spawn gives each movement attribute the base of the entity type. A table test covers
      the types of PHY-STP-001 and the `jump_strength` row of PHY-ATT-001. The scenes have only
      pigs, whose bases are the defaults, so no golden changes.
   3. `fix`: the pass takes the command of the AI only after a write, decays at the end of the
      step and sets an input below the threshold to 0.
   4. `fix`: the dying state: no input, the travel step of a walker with gravity, and no step at
      a death time of 20. The pens scene has deaths.
   5. `fix`: the pass applies the entries of `EntityWrites` to its own bodies. Deletes
      `apply_entity_writes`. An impulse of `WorldWrite` then shows in `Body.velocity` one tick
      later.
   6. `refactor`: a server mob holds `AttributeInstances`. Deletes `MobAttributes` and the second
      branch of `apply_attribute_edits`.
   7. `refactor`: the kernel takes borrows. Add `Gait`, `Age`, `Moving`, the new `tick_entity`
      and `MotionAttributes::of`. `EntityState` holds the new parts as fields. Deletes `Living`,
      the attribute copy, `project_motion`, `motion_field`, `motion_attributes` of the client and
      `MotionRow::step_height` of a living type.
   8. `refactor`: each part of `EntityState` becomes the component of section "Components and
      writers". The AI writes `Steering`. The receive systems of the client append body entries.
      Deletes `MotionState`, `EntityState`, `MobIntent`, `apply_intent` and `steer`, with each
      `bypass_change_detection` and `set_changed` pair on `MotionState`.
      `StepOutcome::stepped_at` stays.
   9. `fix`: the body turn is a step of the pass.

   The pull request body has the bench of the split. The review bot skips a pull request of more
   than 100 files. The merge of this one thus needs the word of the maintainer.

   `MoveRules` (#1295) is its own pull request after this one, and it closes that issue.
4. **One step path.** Deletes `Drifting` and `drift`.
5. **One write queue.** Add the outbox, the drain and the knockback field of the hit entry. The
   body entries of step 3 become a part of the queue. Deletes `CrowdCandidates`,
   `CrowdCandidate`, `Expired`, `Expiry`, `collect_step_effects` and `ApplyOrder`.
   `MoverQueues`, `collect_movers` and `MobIndex` stay.
6. **One position component.** One position for every entity, players included, as its own
   change.
7. **Players in the grid.** The rebuild writes a row for each player. Deletes nothing. A test
   shows that a player pushes a mob on the server.
8. **The section cache and `Rest`.** Run the bench without `SectionCache`. If the criteria hold,
   delete `SectionCache` and `CachedSection`. Run the spread bench without `Rest`. Unless `Rest`
   gives a gain above the noise, delete it. If they do not hold, the result goes to the maintainer.
9. **The document.** Delete `docs/physics-architecture.md` and fix the 19 tracked files that link
   to it. Open one issue for each open item of its section 15 that is still open, and one issue
   for each of sections 7.4, 7.5 and 8, and one for the colliders of the follow-up work. Move this RFD to committed, and update the site page of the
   parallel tick.

Step 1 comes first, and step 9 comes last.

Follow-up work, not part of this RFD: the collision of boat, minecart and shulker colliders
against entities. These colliders do not collide with entities today. Step 9 opens a separate
issue for them.

### What this RFD replaces in `docs/physics-architecture.md`

| Section | Fate |
|---|---|
| 0 Decisions, 1 Load model | replaced by this RFD |
| 2 Policies | the rows of the pass are replaced by this RFD; the rows of claims, explosions, block work and raids go with 7.4 and 7.5 |
| 3.1 to 3.4, 3.7, 3.9 The hot loop | replaced by sections "Tick phases", "The write queue" and "Cost of the rebuild" |
| 3.5 Sequential groups, 3.8 Exact-parity mode, the dependency counters of 3.9 | dropped: no code exists |
| 3.6 Mount trees | dropped: no code exists; a mount RFD states it when mounts are built |
| 4 Keys | replaced by PHY-CMP-013 and section "The write queue"; the id ranges go with RFD 57 |
| 5 AI | replaced by `docs/spec/entity-ai-timing.md` after the same-tick AI change |
| 6 Data layout, 6.9 a kind from a plugin | replaced by sections "State" and "Components and writers" |
| 7.1 to 7.3 Partitioning | dropped with the cells |
| 7.4, 7.5 Block shards | not replaced here; step 9 files an issue |
| 8 Players and the movement checks | not replaced here; step 9 files an issue |
| 9 Kernel API | replaced by section "Kernel outline" |
| 10 Verification | replaced by section "Bench and pass criteria" |
| 15 Open questions | each open item becomes an issue in step 9 |

### Edits to the specifications

- PHY-CMP-018 loses its pre-pass of collider groups.
- PHY-CMP-019 and PHY-DEV-008 lose the push cap. The game has no such cap.
- PHY-ORD-010 and AIT-LAG-013 lose the exact-parity mode.
- PHY-CMP-015 loses the text about cells and late writes from another cell, and the write tick
  goes from its sort key: each write of the queue has the tick of the apply step.
- PHY-CMP-021 loses the text about the copy of each cell and the alternative that reads each
  player in each cell.
- The author of the specification closes U15 and U16. U16: as the game. U15: a new deviation,
  PHY-DEV-016, "A dead body falls": a living entity in the dying state does the travel step of a
  walker with gravity and no input, and does not read `NoGravity`. The game keeps the vertical
  input, the mob speed, the flag and the travel step of the category. PHY-ORD-019, PHY-ATT-002
  and DMG-DTH-004 name the deviation, and the postcondition of a dead `allay` changes.
- PHY-SKIP-002 gets the fixed point of an input below the threshold of PHY-INP-002.
- AIT-RFX-006 says which values of a hit the reflex sees in the same tick, after the ruling on
  open question 1.

## Options not chosen

- **Keep the incremental upkeep.** It visits every slot in each tick, so it gives no gain in order
  over a rebuild, and it adds five concepts.
- **A sequential pass in key order.** It removes the staggered push of PHY-CMP-027 and the dead
  list of DMG-CRW-002. Determination 1 rejects it.
- **A table of rows that the kernel reads.** It was the old design. Determination 8 rejects it.
  `BodyGrid` is not such a table: it holds only the neighbour data of the push, which a query
  cannot read while the neighbours write their `Body` in parallel.
- **Messages from inside the pass.** A Bevy `MessageWriter` cannot be shared by `par_iter_mut`.
  The outbox is the plain form.
- **`StepOutcome` as a message.** Its readers need it for each stepped body in each tick, so a
  message would carry 100,000 entries in each tick.
- **A `hover` output of the flying move control, apart from `NoGravity`.** A flag of a command
  then lasts on a `parrot`. But a save and `/data get` differ from the game, a world of the game
  loads with a wrong flag for a `parrot` saved in flight, and a dead body of the flier category
  still does not fall. The maintainer ruled for the one flag of the game.
- **A dead body as in the game.** It needs no deviation. The maintainer ruled that a dead body
  falls.
- **One writer in each phase.** The first text of this amendment let two systems write `Body`,
  `Steering`, `Orientation` and `NoGravity` in different phases. The maintainer rejected it: the
  owner of a value is then a fact of the schedule, not of the type.
- **Movement levers of the player as attribute modifiers** (#1295). `update_attributes` removes a
  modifier that only the client adds, and `jump_strength` 0 does not stop a jump with
  `jump_boost`.
- **Packet hits after the pass.** A hit from a packet then applies one tick of motion later than
  ATK-ORD-002 states.

## Risks

- The split adds query columns to the pass. More columns can cost cache misses. The bench of step
  3 shows it.
- A body entry costs each body one test when the list is not empty, and a search when it is. A
  tick with many entries, for example a large explosion, pays a search for each body.
- A request shows its result one step later to a reader that is not the pass. Open question 1
  lists the cases.
- The bucket index costs `O(t × 1025)`. A spread of few bodies over many tiles makes the index
  larger than the rows.

## Open questions

1. **The cost of one writer.** The table "Where a request costs time" has three results that
   differ from the game or from the first text. The author asks the maintainer to accept each
   row, or to name the row that needs the value in the same tick.
2. **Determination 5.** It says that one serial system applies the write queue after the pass.
   With one writer of `Body`, the pass applies the body entries, each body its own, in sorted
   order. The apply step keeps the hits. The author asks the maintainer to amend the
   determination.
3. **`Vitals`.** The end ticks of section "Components and writers", as a pull request of the
   damage domain after step 3. Until it merges, `Vitals` has two writers.
4. **A dead mob with `NoGravity` from a command falls.** It follows from the one rule of the
   dying state. The alternative reads the flag in the dying state, and then a dead `bee` floats
   again, because the flag is one.

## Resolved questions

1. **Place of the rebuild.** At the start of `Simulate`. Only there it meets PHY-CMP-021 and
   DMG-CRW-002.
2. **Exact-parity mode.** Dropped. No code exists, and it would be a second model of the order.
3. **Rows and entities.** A row names its entity through `MobIndex`; `BodyGrid` has no type
   parameter.
4. **Other parts of the old document.** No RFD is needed for sections 7.4, 7.5 and 8. Step 9 files
   them as issues.
5. **One position.** It is its own change, step 6, after the merged step 3.
6. **`Rest`.** Delete it, unless the spread bench shows a gain above the noise.
7. **Two apply points.** Accepted: one apply function at two places in the schedule, as
   ATK-ORD-002 requires. With the amendment of step 3 this is the apply function of the hits.
8. **Budget.** 100,000 mobs run in 10 ms of the 50 ms tick on 8 threads, in the spread scene and
   in the pens scene. This is a pass criterion of the bench.
9. **Players and the push.** The server does not push a player. Only the own client of the player
   pushes it (PHY-CMP-012). The pass queues pushes only for mobs. A player row in the grid exists
   so that the player pushes mobs.
10. **Push cap.** Dropped from PHY-CMP-019 and PHY-DEV-008, because the game has no such cap. The
    edit is in the list of edits to the specifications.

## What would reopen this

- A bench where the rebuild costs more than the incremental upkeep and the tick misses the budget.
- A bench where the split components make the pass miss the budget at 100,000 mobs.
- A split of one dimension into shards. Then the seam is designed once, from the gameplay that
  exists at that time.

## Objections

The pass of a second agent ran on the first text. That text applies its verified findings, and
the maintainer answered its open questions. A review pass of the skill `the-fool` read the first
amendment of step 3. The maintainer ruled on its findings: one flag `NoGravity`, a dead body that
falls, exactly one writer for each component, `MoveRules` for #1295 and one pull request. This
text applies those rulings. Its open questions wait for the maintainer.

## References

- RFD 1: Requests for Discussion.
- RFD 2: Mission, principles and values.
- RFD 27: Cut the physics kernel into eight crates.
- RFD 57: Entity replication inside the dimension world.
- `docs/spec/entity-physics.md`, `docs/spec/entity-damage.md`, `docs/spec/entity-ai-timing.md`,
  `docs/spec/player-attack.md`.
