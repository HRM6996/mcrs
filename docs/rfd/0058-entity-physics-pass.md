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
| Files that the migration deletes whole | 622 lines in 11 files: `body_grid_owner.rs`, `tile_edits.rs`, `regrids.rs`, `crowd_candidates.rs`, `expired.rs`, `grid_slot.rs`, `mob_intent.rs`, `motion_state.rs`, `project_motion.rs`, `collider_ends.rs`, `entity_state.rs`. `mob_index.rs` stays, and `entity_writes.rs` moves | `wc -l` of these files |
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

These are the maintainer's. The maintainer amended determinations 3 and 5 in the review of step
3. The first text said: "`MotionState` is split by writer. Each system writes only its own
components", and "A write to another entity goes through one write queue. One serial system
applies the queue after the pass, in sorted order".

1. Physics runs as one parallel pass. It serves 100,000 mobs in one dimension world.
2. The body grid is rebuilt after each pass. Nothing keeps it up to date incrementally.
3. `MotionState` is split by owner. Each component has one owner: one plugin, with a fixed set
   of systems that write it in a fixed order. No code outside the owner writes it.
4. One step path serves every kind of body.
5. A write to another entity is a request to the owner of the component. The owner applies the
   requests serially, in the order of the game, at fixed points of the tick.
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
| `Body`, `Gait`, `Orientation`, `Age`, `NoGravity`, `Travel` | authoritative | the motion plugin | none |
| `Vitals`: health, absorption and the three counters | authoritative | the damage plugin | `tick_vitals` visits only the entities that count |
| `Steering`: the input of the mob and its wanted rotation | authoritative | the driver of the mob | none |
| crowd hit, removal | temporal facts of one tick | the pass appends to the outbox | capacity is kept between ticks |
| hit, body request, player request | requests to the owner of a component | the lists of the owners | capacity is kept between ticks |
| `Movers` | materialized work queue for replication | the motion plugin | one entry for each body that moved or took a request |

`StepOutcome` stays a component, because its readers read it for each stepped body in each tick.
On the server they are `decide_falls`, `step_items` and `publish_motion`. `apply_hits` reads it
today, and reads the row of the crowd hit after step 3.
A message would carry one entry for each body. It holds the `MovePath` of the step. Its tick stamp
`stepped_at` stays, and the pass is its only writer. Change detection cannot tell "stepped in this
tick": the pass writes the component with `set_if_neq`, and the damage apply runs only when hits
are pending, so it does not run in each tick.

### Tick phases

The phases are those of `TickSet`. The sync points are the ends of the phases.

1. **`DomainInput`**: spawns, commands, block-place wake (`StirredTiles`). A command sends a
   body request, for example for a teleport. `apply_body_requests` runs at the end of the phase.
2. **`ClientInput`**: the player requests and the accepted moves of the players, then the hits
   of the attack packets. The damage plugin applies the hits in the order of the packets
   (ATK-ORD-002), and then `apply_body_requests` applies their knockbacks. These apply points
   stay outside `GameTickSystems`: a packet hit applies also when the tick command freezes the
   tick.
3. **AI**, after `ClientInput` and before `Simulate`: each mob decays and writes its own
   `Steering`. It reads blocks in place, as the pass does.
   The effect tick of a later domain runs before the AI (PHY-ATT-004).
4. **`Simulate`, rebuild**: one system computes `BodyGrid` from every body, players included.
5. **`Simulate`, pass**: `par_iter_mut` over the bodies. Each entity reads the grid and the
   blocks, writes only its own components, and appends to the outbox.
6. **`Simulate`, drain**: one system appends the outbox to the write queue, and despawns the
   removed entities in one batched structural change. It sorts the removals by key first, so
   the entity ids that Bevy gives later do not depend on the count of threads.
7. **`WorldWrite`, block phases**: `BlockSimulationSet`, as today. It runs before the apply step.
   No rule of the specifications needs another order (PHY-BLK-001 only puts block writes after the
   pass).
8. **`WorldWrite`, apply step**: the sets `DamageSet::Collect` to `DamageSet::Apply`. The apply
   step sorts its part of the queue, then applies it. Then `apply_body_requests` applies the
   knockbacks, before `Project`.
9. **`WorldWrite`, merge point**: the grants of the AI proposals (AIT-CPL-002) and the claim
   arbitration (PHY-CMP-017). Grants and claims are not entries of the write queue. This RFD
   does not build them.
10. **`Project` and `Output`**: replication, as RFD 57 states.

The maintainer said "rebuilt after each pass". The author reads it as one rebuild between two
passes, and places the rebuild at the start of `Simulate`: after the pass of the previous tick and
after the inputs of this tick. Three reasons make this place necessary:

- PHY-CMP-021: the pass reads a player after the moves that the server accepted in this tick.
- A spawn or a teleport of this tick is in the grid of this tick.
- The apply step reads the grid that the pass read, as DMG-CRW-002 needs.

The pass reads the block storage in place, and no copy is made. A block write of the tick is a
`BlockSetRequest`, and `run_block_simulation` applies it in `WorldWrite`. So from `DomainInput` to
the end of `Simulate`, the storage holds the blocks at the end of the previous tick. That is the
state that PHY-CMP-009 names. The AI and the pass read the same blocks, as AIT-LAG-013 asks.

### Components and owners

This section is a proposal of the author, on the ruling of the maintainer: authoritative state has
one owner (RFD 2), and the owner is one plugin.

- The owner has a small, fixed set of systems that write the component, in a fixed order.
- No code outside the crate of the owner writes the component. Each other source sends a
  request.
- The stored component is current after each step of the owner. A reader takes it with a plain
  query, and needs no function to see a request.

The compiler holds the rule. The component is a type of the crate of the owner, with a private
field, a public read and a write that is `pub(crate)`:

```rust
pub struct Motion<T>(T);

impl<T> Deref for Motion<T> { type Target = T; }

impl<T> Motion<T> {
    pub(crate) fn write(&mut self) -> &mut T;
}
```

`Query<&mut Motion<Body>>` compiles in each crate, but only the crate of the owner can change the
value. The constructor is `pub(crate)`, and the wrapper is not `Clone`, so no other crate can
assign a new value through the borrow. A spawner calls a function of the owner crate that
returns `impl Bundle`. One path stays open: an `insert` of that bundle on a live entity. It is a
structural change, which AGENTS.md keeps off a hot path, and the compiler does not stop it. A
replace hook cannot report it, because that hook also runs at each removal. Open question 1
lists this gap. The value inside stays the type of the rules layer with public fields, because the
kernels of other crates of that layer work on values. So the rules types need no `Component`
derive, and no rule of the layers changes. The wrapper exists for this guarantee, not for a
lint. `Vital` of the damage plugin and `Attributes` of the attribute plugin have the same shape.
Names can change in review. `Motion<T>` replaces the sentence "No wrapper type exists" of the
first text.

The crates of the owners depend in one direction: the motion plugin reads `Vital` and
`Attributes`, and neither the damage plugin nor the attribute plugin reads a `Motion<T>`. Today
`mcrs_minecraft_engine_entity_motion` names no item of `mcrs_minecraft_engine_damage` in its
sources, and the damage apply reads `MotionState` and `StepOutcome`. After step 3:

- a crowd hit carries the grid row of its body, as `CrowdCandidate` does today, so the damage
  apply reads no component of the motion plugin. The implementer checks the row of a body that
  died from another hit of the same apply (DMG-CRW-002);
- `Knockback` is a value type of the rules crate `mcrs_minecraft_damage`, so a body request can
  hold it. The knockback formula is one function of that crate. Today it is `push` of the attack
  crate. The motion plugin and the player motion plugin both call it;
- the open data stays in `mcrs_minecraft_engine_entity_motion_state`, below the three owners:
  the commands, the body requests, `MotionKind`, `MotionHold` and the system sets.

| Component | Owner plugin (crate) | Its systems that write, in the order of one tick |
|---|---|---|
| `Motion<Body>`, `Motion<Orientation>`, `Motion<NoGravity>`, `Motion<Travel>` | the motion plugin (`mcrs_minecraft_engine_entity_motion`) | `apply_body_requests` after the commands; `apply_body_requests` after the packet phase; the pass; `apply_body_requests` in `WorldWrite` |
| `Motion<Gait>`, `Motion<Age>`, `Motion<Rest>`, `StepOutcome`, `Movers` | the motion plugin | the pass; `apply_body_requests` sets `Rest` to awake and appends its targets to `Movers` |
| `BodyGrid` (resource) | the motion plugin | the rebuild |
| `Vital` (holds `Vitals`) | the damage plugin (`mcrs_minecraft_engine_damage`) | the apply of the packet phase; `tick_vitals` before the pass; the apply of `WorldWrite` (ATK-ORD-002) |
| `Transform`, `Velocity`, `TeleportState` and `PlayerSprinting` of a player | the player motion plugin (`mcrs_minecraft_engine_player`) | `process_movement`, which first applies the player requests in their order and then the accepted moves |
| `Attributes` (holds `AttributeInstances`) | the attribute plugin (`mcrs_minecraft_engine_mob_attributes`) | `apply_attribute_edits`, from `AttributeEdit` messages, on both sides |
| `MotionKind`, `EntityUuid` | none after spawn | |

Three components are commands. A command is a request that stays: its one source writes it, and
the owner of the state reads it. It is open by design, because its source is a plugin point:

| Command | Its one source | Read by |
|---|---|---|
| `Steering` (`engine_entity_motion_state`) | the driver of the mob: `think_mobs<A>` with the AI of the game or of a host | the pass, in each step |
| `OrbTarget` (new, `client_entity`) | the receive system of the client | the pass of the client, which does the interpolation step |
| `MoveRules` (new, `player_motion_state`) | a system of the host | the walk step and the server code that checks a move |

Each writer of today that is not a system of the owner becomes a request:

| Writer of today | Request | Applied by |
|---|---|---|
| `apply_entity_writes`, from `knock_back.rs` for a mob | a body request: knockback | the motion plugin |
| a command that sets the position, the velocity, `NoGravity` or `NoAI` | a body request | the motion plugin |
| the client: `receive.rs:197`, `receive_movement.rs:294` | a body request: position, velocity, rotation | the motion plugin of the client |
| the client: `orb_interpolation.rs:84` | none: `OrbTarget` is the command, and the pass does the step | |
| the AI: `MobIntent` | none: `Steering` is the command | |
| `sprint_attribute_plugin.rs:31`, `creative_range_plugin.rs:51` | an `AttributeEdit` | the attribute plugin |
| `send_own_attributes.rs:21`, `:80`, which take the dirty mask | none: they read the `AttributeChanged` messages, and the mask goes | |
| the client: `receive.rs:270`, `attribute_packets.rs:32`, `:54`, `local_player_plugin.rs:221` | an `AttributeEdit` that replaces an instance | the attribute plugin of the client |
| `respawn_players.rs:35`, for the health | a reset request, which is not a hit | the damage plugin, in the packet phase |
| the client: `health_packets.rs:34`, `:53`, `:84`, `player_killed.rs:22` | a set request of the own vitals | the damage plugin of the client |
| `knock_back.rs:137`, which sends `set_entity_motion` for a player; `knock_back.rs:204`, which slows the attacker and stops its sprint | a player request: knockback, slow, sprint | the player motion plugin |
| `player_order.rs:139` (an exclusive system), `respawn_players.rs:38`, `:39`, `:103`, `pending_spawn_search.rs:41`, `player_sprinting.rs:28` | a player request: placement, sprint | the player motion plugin |

`death_screen_plugin.rs:334` is test code. The author found these writers with a search for a
mutable borrow of each type. The search for `Velocity` of a player gave only `knock_back.rs:43`,
so the implementer confirms the player row.

**The apply of body requests.** `apply_body_requests` is serial. It visits only the targets of
the requests, never each body, so a tick with no request costs one test. It applies a request to
each target that has a body: a body that the pass steps, a body that it holds (`MotionHold`), a
body in a section that is not loaded, and each body in a frozen tick (ATK-KB-005). It sets `Rest`
of the target to awake. So no request waits for a step, and the stored `Body` is current after
each of its three runs. A test of a knockback in a frozen tick is necessary (experiments ATK-E1
to ATK-E6 and ATK-E9 of `player-attack.md`).

- A request whose entity has no body yet, for example an entity of the client in the frame of
  its spawn, waits for the same call point of the next tick and no longer. When the target has no
  body then, the request
  is dropped. So the list has a bound.
- A request whose entity is gone is dropped.
- `apply_body_requests` appends each target that it changed to `Movers`. Today the collection
  after the pass replaces the list. After step 3 the first call point of a tick clears it, each
  later writer appends, and the last call point sorts it and removes the second entry of a
  target. So the replication also
  sends a position from a command, an impulse with no hit, and a change of a held body or of a
  body in a frozen tick.

A later command of one phase must read what an earlier command of that phase set, as in the
game. A stored value is current only after the call point. Open question 2 has the mechanism.

Section "The write queue" states the order of the requests.

**Readers.** The AI, the rebuild, the pass and the replication read the stored components. A
command of this tick and a knockback of the packet phase are in `Body` before the AI runs
(AIT-RFX-006), so no latency exists there. A knockback of the apply in `WorldWrite` is in `Body`
before `Project`. `publish_motion` then sends its velocity in the same tick, through the strikes
of the tick, as it does today (ATK-KB-005). Today `apply_entity_writes` runs at the same two
places.

**A player.** The player motion plugin owns the position, the velocity, the teleport state and
the sprint state of a player. A knockback of a player is a player request. The plugin computes
the new velocity from its stored `Velocity`, and it sends `set_entity_motion` to the own client
of the player. Today the attack crate sends that packet. A placement request sets the
`Transform`, starts the teleport and sends its packet; the source does not read the `Transform`
back. `process_movement` runs in `ClientInput`, after its sources and before the AI. The type
guard for `Transform` comes with step 6, which gives the position its one component: today
`Transform` is a type of `mcrs_minecraft_engine_entity` with public fields. Until then the list
of this section is the guard for the player components.

**`Steering`.** The driver of the mob owns the input. In each tick `think_mobs` does the steps of
PHY-ORD-002 step 4 in the order of the game: it multiplies the sideways and the forward input by
`0.98F`, sets the added velocity to zero, and then runs the AI, which sets values. The pass reads
`Steering` in each step. It keeps no copy, and it uses no change detection for the input.
`think_mobs` already visits each mob with an AI in each tick, in parallel, so the decay adds two
products to a visit that exists. In the bench scenes no AI system runs, and `TestScene::steer`
is the stand-in that decays and sets.

- The operation `wait` sets only the forward input to 0 (PHY-ATT-002). The sideways input and the
  mob speed keep their values, and the sideways input decays on, as in the game.
- The AI does not run for a mob in the dying state or with `Travel` closed, and it does not decay
  the input of such a mob. The pass does not read `Steering` for them (PHY-ORD-016).
- The pass sets the yaw, the pitch and the head yaw of `Orientation` to the wanted values of
  `Steering`. The AI makes the wanted values from the current `Orientation` in each of its steps.
- The flying move control adds a field: set, clear or keep `NoGravity`. The pass applies it. A
  `parrot` that waits commands "clear" in each step, so a flag from a command of this tick is
  clear after the pass of this tick, as in the game (U16).
- The move control of a `ghast` adds a field: the added velocity. The kernel adds it after the
  cutoff of PHY-ORD-002 step 3.

**The body turn** (GOAL-CTL-006 of `mob-goals.md`) is a step of the pass, after the kernel. It is
a function of `mcrs_minecraft_mob_control`. It runs for each living body whose type has a head
yaw limit, also in the dying state or with `Travel` closed. The limit is type data of
`MotionKind`. The count stops at 20, where the result does not change. Today the body turn runs
in the next AI step, and never for a dead mob.

**`Vital`.** `Vitals` keeps its counters, and `tick_vitals` stays: under one owner it is the
third system of the damage plugin. Its queue `VitalsWork` is already in proportion to the
entities that count. So `Changed<Vitals>` still tells `hide_dead_players`, `publish_pose`,
`send_health` and the health display about each count, and `Vitals` keeps its 16 bytes.

- `tick_vitals` skips an entity that does not tick: a held body (`MotionHold`) and an entity
  whose chunk does not tick entities (PHY-ORD-011). Today it counts for them. It is in
  `GameTickSystems`, so it does not run in a frozen tick.
- The four readers of `Changed<Vitals>` have a query of players only, so no reader visits the
  mobs.
- The author expects that the two apply points give the count of the game, and no rule of the
  specification states it. The spec author confirms it. The hit of a packet comes before
  `tick_vitals` of this tick, as the hit comes before the tick of the entity in the game. The
  hit of `WorldWrite` comes after the step of the target, so its first count is in the next
  tick.
- A respawn sends a reset request, and the client sends a set request for its own vitals. They
  are not hits.
- The removal is a test of the pass: a body with a death time of 20 or more does no step, and
  the pass appends its removal before the kernel runs (PHY-ORD-019 step 1). Today such a body
  does one more step.

The second text of this amendment stored end ticks, so that no system counted down. That form
has no reason under one owner, and section "Options not chosen" lists it.

**Rest.** A body is at rest only at a fixed point of each value that the pass writes, the body
turn included. The pass tests in each step, from values that it reads: the input of `Steering`
adds nothing (PHY-INP-002) and its jump input is false, the wanted rotation equals
`Orientation`, and no other wake cause of PHY-SKIP-002 occurs. `apply_body_requests` wakes its
targets. The pass does not write `Steering`, so the decay goes on while the body is at rest, as
in the game. Thus `Rest` changes no value. The stamp `Regrids.stepped` and the pairs of
`bypass_change_detection` and `set_changed` on `MotionState` go. The write of
`StepOutcome::stepped_at` through `bypass_change_detection` stays inside the owner.

**The client.** The client adds the same motion plugin for the entities that it steps
(`simulated_step`), and its receive systems send body requests. `OrbTarget` holds the target and
the step count of the last position packet. The receive system writes it once for each packet,
and the pass moves the body one step to it in each tick, so no request is made for each orb in
each tick. Today an orb of the client has two ages: `step_orb_interpolations` reads the `Age` of
`mcrs_minecraft_entity_visual` beside the age in `MotionState`. After step 3 the type is one,
`Age` of `mcrs_minecraft_motion_state`. For an entity with a body it is `Motion<Age>` of the
motion plugin, and the visual tick reads it. The visual plugin keeps its own age component only
for a client entity with no body.

A player is a body with its own components. The pass does not step a player. The rebuild reads
the player components and writes a player row. The server does not push a player: the pass
queues a push only for a mob, and a player row exists so that the player pushes mobs. One
position component for every entity is its own change, step 6 of the migration.

### The dying state and `NoGravity`

The maintainer ruled on U15 and U16 of `docs/spec/entity-physics.md`.

- **U16, as the game.** `NoGravity` is one flag. A command, the save and the flying move control
  set it, and the last request wins. A `parrot` from a summon with `NoGravity` true falls after
  its first step that is not a move. A save and `/data get` show the value of the game.
- **U15, a deviation: each dead body falls.** A living body in the dying state does the travel
  step of a walker, with the gravity of its attribute and with no input. It does not read
  `NoGravity`, `Travel` or `Steering`, and it does not use the travel step of the flier
  category. The flag and the gate keep their values for the save.

The rule has no exception. A dead `bee`, `parrot` or `wither` falls, and so does a dead `allay`,
`ghast`, `phantom` or `happy_ghast`, a dead mob with `NoAI`, and a dead mob that a command gave
`NoGravity`. In the game the first three float and drift with their last vertical input for 20
ticks, and the others do not fall (PHY-ORD-016, PHY-ORD-019).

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

- The component is one: `Attributes` of the attribute plugin, which holds `AttributeInstances`
  of `mcrs_minecraft_entity_attribute`. The text below names the value. A player has
  it on both sides, and a mob has it on the client. On the server a mob has `MobAttributes`,
  which is the same instances without the bases. Step 3 gives a server mob `AttributeInstances`
  and deletes `MobAttributes`, with the second branch of `apply_attribute_edits`. 13 files name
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
| the move of a mob | its own AI type in `think_mobs<A>` writes `Steering` |
| no gravity, no travel, an impulse, a position | a body request |

This RFD decides issue #1295, the levers of the local player. They are one component, `MoveRules`
(new), a value type of `mcrs_minecraft_player_motion_state`:

```rust
pub struct MoveRules {
    pub speed_factor: f32,
    pub sprint: Lever,
    pub jump: Lever,
    pub pose: Option<Pose>,
}

pub enum Lever {
    Free,
    Forced,
    Blocked,
}
```

- The default is `1.0`, `Free`, `Free` and `None`, which is the game.
- `speed_factor` is from 0 to 1, and the kernel clamps it. It multiplies the sideways and the
  forward input, where the item multiplier of PHY-INP-001 does. The length of the input has a
  limit of 1 (PHY-INP-001 step 6), so a factor above 1 has no meaning there. A higher speed is an
  attribute modifier of the server.
- `sprint`: with `Blocked`, the start conditions of PHY-INP-008 are false and the sprint state
  stops (PHY-INP-009). With `Forced`, the sprint state is on in each tick, and the conditions do
  not stop it.
- `jump`: with `Blocked`, the jump input of the step is false. With `Forced`, it is true.
- A `pose` replaces the pose that PHY-BOX-006 selects.
- `MoveRules` is a command: its one source is a system of the host, and the component is on the
  player entity.
- `MoveRules` is a field of `PlayerInput`. The walk step copies the component into the input of
  the tick. The prediction log holds the inputs (`ClientTick::input`), so a replay uses the rules
  of each past tick.
- It is not a part of `AttributeInstances`. `update_attributes` replaces the modifiers of an
  instance on the client, so a modifier that only the client adds does not last. A
  `jump_strength` of 0 does not stop a jump with `jump_boost` (PHY-INP-005).

The server has the same type on its player entity, and server code that checks or replays a move
reads it there. The game has no packet for these rules. So the value of the server comes only
from a channel of the host: the host sets the component on the server, sends it to its own
client, and its system on the client writes the component. For a vanilla client there is no
source. The server then keeps the default and uses the levers of the game (PHY-INP-025): an
attribute, an effect, the food level.

A bot on a vanilla server sets the component only on its side. Each rule gives an input that a
vanilla client can also give, except a pose that the server does not select. The server accepts
a sprint state with no test (PHY-INP-025). So the bot gains no new motion: it gets one place for
these rules, and its prediction uses them.

Issues #1293 and #1294 touch no component of this RFD.

### Kernel outline

The outline is a proposal of the author. Names can change in review.

```rust
pub struct Moving<'a> {
    pub key: EntityUuid,
    pub kind: &'a MotionRow,
    pub body: &'a mut Body,
    pub age: Age,
    pub rest: &'a mut Rest,
    pub no_gravity: bool,
    pub living: Option<LivingMoving<'a>>,
}

pub struct LivingMoving<'a> {
    pub steering: Option<&'a Steering>,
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
- `steering` is `None` for a body with no AI, in the dying state or with `Travel` closed.
- `walks_on_powder_snow` has no writer today. It is an input that the pass passes as false, until
  the equipment domain computes it from the boots.
- `BodyView`, `CollisionWorld` and `push_entity` stay as they are. The pass gives `BodyGrid` to
  every body. A body outside the grid, such as an item, has no own row and gets no push.
- `EntityState` and `Living` go. `MotionAttributes` and `MotionEffects` stay as values.

### The write queue

This section is a proposal of the author.

A request to an entity goes to the owner of the component. There are three lists, one for each
owner:

- **Hits.** `PendingHits` becomes this list; its name can change in review. The damage plugin
  applies it.
- **Body requests.** `EntityWrites` becomes this list, and it moves to
  `mcrs_minecraft_engine_entity_motion_state`. The motion plugin applies it.
- **Player requests.** A message of `mcrs_minecraft_engine_player`: a placement, a knockback, a
  slow and a sprint. `process_movement` applies it.

```rust
pub struct HitEntry {
    pub target: Entity,
    pub target_key: EntityUuid,
    pub order: RequestOrder,
    pub sequence: u32,
    pub hit: Hit,
    pub crowd: Option<CrowdCount>,
    pub knockback: Option<Knockback>,
}

pub struct BodyRequest {
    pub target: Entity,
    pub target_key: EntityUuid,
    pub order: RequestOrder,
    pub sequence: u32,
    pub write: BodyWrite,
}

pub enum RequestOrder {
    Arrival(u32),
    Writer(WriterKey),
}

pub enum BodyWrite {
    Impulse(DVec3),
    Knockback(Knockback),
    Position(DVec3),
    Velocity(DVec3),
    Rotation { yaw: f32, pitch: f32 },
    NoGravity(bool),
    Travel(Travel),
}
```

The text up to the body requests is about the hits.

One apply function serves both apply points, and it has no order mode. It applies the entries in
the order of the queue. A sort system in `WorldWrite` replaces `ApplyOrder`:

1. The packet systems append in the order of the packets, and each hit has the arrival index of
   its packet in `order`. The apply step runs once after them, before the AI and the pass
   (ATK-ORD-002, AIT-RFX-006). It does not sort. The knockback request of a hit takes the
   `order` of the hit.
2. The drain and the writers in `DamageSet::Collect` append. The apply step in `WorldWrite`
   sorts this part by `(target_key, order, sequence)` first (PHY-CMP-015). Each hit of
   this part has the tick of this apply step, so the tick is not a part of its key.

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
- An accepted hit with a knockback sends a body request for a mob, or a player request for a
  player. The damage plugin does not write `Body`.

A body request is a request to the motion plugin: an impulse, a knockback, or a value that a
command or a packet of the client sets. A kind comes with its first source.

`apply_body_requests` applies the requests of one run in the order of the game:

1. The requests of the commands of `DomainInput` apply in the order of the list. Two command
   sources apply in the order in which they ran.
2. Nothing gives a packet an arrival index today: the sequence of an attack is its place in the
   list of the attacks. Commit 7 adds one count for each tick in the packet phase, and each
   source of that phase takes its index from it. Open question 6 has the case where the sources
   run as separate systems. Each request of the packet phase has the arrival index of its packet. A
   hit keeps the index
   of its attack packet, and the knockback request of that hit takes it. A command of a client
   packet has the index of its packet. The system sorts this run by `(arrival, sequence)`, so an
   attack and a command apply in the order of their packets (ATK-ORD-004). The knockback of
   DMG-KB-001 step 3 halves the velocity, so two attackers must apply in the order of their
   packets, not in the order of their keys.
3. The requests of `WorldWrite` come from writers with no order. The system sorts them by
   `(target_key, order, sequence)` before it applies them (PHY-CMP-015).

The system computes a knockback against the velocity at that time, so a knockback builds on the
earlier knockbacks of the same run (DMG-KB-001). The list is empty after each run, except for a
request that waits one run for the body of its entity.

The plugin sets `DamageSet::PacketFilter` and `DamageSet::Filter` see only hits. A reset of the
vitals for a respawn is its own request of the damage plugin, and no filter sees it.

So `ApplyOrder` and `apply_entity_writes` go. `EntityWrites` becomes the list of body requests.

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
hash of step 3 has only the truth. The bodies are in the order of `EntityUuid`. Each `f32` and
`f64` goes in as its bits. The fields:

- `EntityUuid`;
- `Body`: position, velocity, each flag, the supporting block, the fall distance, the stuck
  multiplier;
- the input, the jump input and the mob speed. They are fields of `Living` at commit 1 and of
  `Steering` after commit 3. The wanted rotations are not in the hash: the AI makes them again in
  each step;
- `Gait`: the jump delay and the powder snow flag. The fields of the body turn come with the
  commit of the body turn;
- `Orientation`: yaw, pitch, head yaw, body yaw;
- `NoGravity`, `Travel`, `Age`;
- `Vitals`: each field, when the body has one.

`Rest`, `StepOutcome` and the attribute values are not in the hash. They are derived, or facts of
one step.

A commit of the kind `refactor` leaves each golden as it is. A commit that adds a field to the
hash, or that changes the type of one, is not a `refactor`; section "Migration" names each such
commit and its reason.

`Rest` changes no field of the hash: the pass writes no field of a body at rest, the rest test
has the fixed point of each field that the pass writes, and the AI decays `Steering` with or
without `Rest`. Thus step 8 deletes `Rest` with the goldens unchanged, and a golden that moves
there shows a defect of `Rest`.

Step 2 of the migration needs no change for the new rules. Step 1 needs two: the hash, and the
modifiers of the scenes. The `scale` modifier makes the body smaller, because a pig in a pen has
0.1 blocks of room. The baseline "Upkeep alone" of criterion 2 was measured on the old scene, and
step 2 deleted the upkeep. So the author measures it again at the commit of step 1 with the new
scene, and the pull request body has both numbers.

### Crates

This RFD adds no crate. The layers are those of AGENTS.md.

| Crate | Layer | Change |
|---|---|---|
| `mcrs_minecraft_motion_state` | 4 rules | `Gait`, `NoGravity`, `Age`, `MotionAttributes::of`; `Steering` gets the rotations; the `bevy` feature derives `Component` only on the commands `Steering` and `MoveRules`; `Living` and `MotionRow::step_height` of a living type go. It depends on `mcrs_minecraft_entity_attribute` |
| `mcrs_minecraft_entity_tick` | 4 rules | `Moving`, `Age`; the new `tick_entity`; `EntityState` goes |
| `mcrs_minecraft_body_grid` | 4 rules | the rebuild function; `ColliderEnds` goes |
| `mcrs_minecraft_engine_entity_motion_state` | 5 engine | `MotionState`, `MobIntent`, `GridSlot` go; it keeps the open data: `Steering`, `MotionKind`, the body requests, the system sets |
| `mcrs_minecraft_engine_entity_motion` | 5 engine | the motion plugin: `Motion<T>`, `StepOutcome`, `apply_body_requests`, the rebuild system, the pass with the body turn, the outbox, the drain; the upkeep goes. It depends on `mcrs_minecraft_mob_control` |
| `mcrs_minecraft_engine_physics` | 5 engine | the plugins, the bench |
| `mcrs_minecraft_engine_damage` | 5 engine | the write queue and the apply step; `ApplyOrder` goes |
| `mcrs_minecraft_engine_mob` | 5 engine | `apply_entity_writes` goes; `EntityWrites` moves out; `MobIndex` stays |
| `mcrs_minecraft_damage`, `mcrs_minecraft_engine_damage` | 4, 5 | `Knockback` and the knockback function move to the rules crate; the damage plugin owns `Vital` and the reset and set requests; `tick_vitals` skips an entity that does not tick |
| `mcrs_minecraft_engine_player`, `_engine_player_state`, `_engine_player_vitals`, `_engine_player_flow`, `mcrs_minecraft_vanilla_respawn` | 5, 6 | the player motion plugin owns the position, the velocity, the teleport state and the sprint state; the other crates send player requests |
| `mcrs_minecraft_player_motion_state`, `mcrs_minecraft_player_tick` | 4 rules | `MoveRules`, a field of `PlayerInput`; `movement_speed` and `sneaking_speed` are fields of `PlayerState` |
| `mcrs_minecraft_client_local_player` | 5 engine | the walk step copies `MoveRules` into the input |
| `mcrs_minecraft_engine_mob_ai` | 5 engine | writes `Steering`; reads `AttributeInstances`; its body turn goes to the pass |
| `mcrs_minecraft_engine_mob_attributes` | 5 engine | the attribute plugin owns `Attributes`; `MobAttributes`, `project_motion` and `motion_field` go |
| `mcrs_minecraft_entity_visual`, `mcrs_minecraft_engine_entity_visual` | 4, 5 | `Age` moves to `mcrs_minecraft_motion_state`; the visual tick reads the age of a body |
| `mcrs_minecraft_client_player`, `mcrs_minecraft_client_world` | 5 engine | `motion_attributes` goes; they send set requests of the own vitals |
| `mcrs_minecraft_engine_entity_motion_replication` | 5 engine | reads the split components |
| `mcrs_minecraft_client_entity` | 5 engine | its receive systems send body requests and write `OrbTarget` |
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
3. **Split `MotionState` by owner.** This step comes after the same-tick AI change merges. Steps
   1 to 3 are one pull request, as the maintainer ruled. The commits of step 3 are in this order.
   Each one builds and passes its tests. A commit that changes a result or the hash is a `fix`,
   and its message names the rule. The file counts are estimates.

   | # | Kind | Change | Files | Goldens |
   |---|---|---|---|---|
   | 1 | `test` | the hash of section "The state hash"; the scenes put their modifiers on `gravity`, `scale` and `step_height` | 3 | new: hash function and scene |
   | 2 | `fix` | spawn gives each movement attribute the base of the entity type; a table test for the types of PHY-STP-001 and the `jump_strength` row of PHY-ATT-001 | 3 | the same: the scenes have only pigs, whose bases are the defaults |
   | 3 | `fix` | the driver owns `Steering`: it decays, then sets (PHY-ORD-002 step 4). The pass reads it and keeps no copy. `Living.input`, `Living.steering` and the steering of `MobIntent` go | 12 | the same: `TestScene::steer` sets the input in each tick, as the pass did |
   | 4 | `fix` | the dying state: no input, the travel step of a walker with gravity, no step at a death time of 20; the removals are sorted by key (PHY-DEV-016, PHY-ORD-019 step 1) | 5 | new for the pens scene, which has deaths |
   | 5 | `fix` | the damage plugin owns `Vital`: the reset and set requests; `tick_vitals` skips an entity that does not tick; a crowd hit carries its row | 16 | the same: no held body in the scenes |
   | 6 | `fix` | the player motion plugin owns the position, the velocity, the teleport state and the sprint state of a player; player requests for a placement, a knockback, a slow and a sprint | 14 | the same |
   | 7 | `fix` | body requests: `EntityWrites` moves to `mcrs_minecraft_engine_entity_motion_state`; `apply_body_requests` at its three places. Deletes `apply_entity_writes`. A test of a knockback in a frozen tick | 12 | the same: the scenes have no request |
   | 8 | `refactor` | the attribute plugin owns `Attributes` on both sides, and a server mob holds it; each other source sends an `AttributeEdit`. Deletes `MobAttributes`, the second branch of `apply_attribute_edits` and the dirty mask | 26 | the same |
   | 9 | `refactor` | the kernel takes borrows: `Gait`, `Moving`, the new `tick_entity`, `MotionAttributes::of`. `EntityState` holds the new parts as fields. Deletes `Living`, the attribute copy, `project_motion`, `motion_field`, `motion_attributes` of the client and `MotionRow::step_height` of a living type | 45 | the same |
   | 10 | `refactor` | each part of `EntityState` becomes a `Motion<T>` of the motion plugin. Deletes `MotionState`, `EntityState`, `MobIntent`, `apply_intent` and `steer`, with each `bypass_change_detection` and `set_changed` pair on `MotionState`. The receive systems of the client send body requests and write `OrbTarget` | 70 | the same |
   | 11 | `fix` | the body turn is a step of the pass (GOAL-CTL-006) | 6 | new: two fields of `Gait` join the hash |
   | 12 | `feat` | `MoveRules` of a player, with a test in a crate outside its owner (#1295) | 8 | the same |

   Commit 10 is not a `refactor` for the client when a packet then acts at another time than
   today. The implementer checks it, and cuts the client part into a `fix` commit if it does.
   `LocalMotion` is not in this pull request: the motion of a body does not read it, and one
   owner for it is a change of the client prediction. The author proposes an issue for it. The pull
   request body has the bench of the split. The review bot skips a pull
   request of more than 100 files. The merge of this one thus needs the word of the maintainer.
4. **One step path.** Deletes `Drifting` and `drift`.
5. **One write queue.** Add the outbox, the drain and the knockback field of the hit entry. The
   body requests of step 3 stay as they are. Deletes `CrowdCandidates`,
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
| 6 Data layout, 6.9 a kind from a plugin | replaced by sections "State" and "Components and owners" |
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
- PHY-CMP-015 loses the text about cells and late writes from another cell. The write tick goes
  from the sort key of the hits of one apply step. The body requests of the packet phase apply
  in the order of arrival (ATK-ORD-004).
- `entity-damage.md` states that the counts of the vitals stop for an entity that does not tick.
- PHY-CMP-021 loses the text about the copy of each cell and the alternative that reads each
  player in each cell.
- The author of the specification closes U15 and U16. U16: as the game. U15: a new deviation,
  PHY-DEV-016, "A dead body falls": a living entity in the dying state does the travel step of a
  walker with gravity and no input, and reads neither `NoGravity` nor `NoAI`. The game keeps the
  vertical input, the mob speed, the flag, the closed travel gate and the travel step of the
  category. PHY-ORD-016, PHY-ORD-019, PHY-ATT-002 and DMG-DTH-004 name the deviation, and the
  postcondition of a dead `allay` changes.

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
- **The pass keeps a copy of the input and takes the command after a write.** It needs change
  detection as a signal and a rule that sets a small input to 0, so that `Rest` changes no
  result. The AI as the owner of the input needs neither.
- **Exactly one system writes each component.** The second text had it. A request then waits for
  the pass, and either a reader sees an old value, or each reader calls a function that applies
  the waiting requests. With that function a plain `Query<&Body>` is wrong with no error, and
  the replication and the knockback of a player were wrong in that text. The maintainer ruled
  for one owner with a fixed set of systems.
- **The times of the vitals as end ticks or as start ages.** No system then counts down. But each
  reader of a threshold loses `Changed<Vitals>` and needs a queue of deadlines, the damage plugin
  must read the age of the motion plugin, which makes a cycle of crates, and a player needs a
  tick count of its own. With one owner, `tick_vitals` is a system of that owner, and the form
  has no reason.
- **Movement levers of the player as attribute modifiers** (#1295). `update_attributes` removes a
  modifier that only the client adds, and `jump_strength` 0 does not stop a jump with
  `jump_boost`.
- **Packet hits after the pass.** A hit from a packet then applies one tick of motion later than
  ATK-ORD-002 states.

## Risks

- The split adds query columns to the pass. More columns can cost cache misses. The bench of step
  3 shows it.
- `apply_body_requests` is serial. A tick with many requests, for example a large explosion,
  pays for each request on one thread.
- A command is not guarded by type. Two systems that write `Steering` of one mob compile.
- The bucket index costs `O(t × 1025)`. A spread of few bodies over many tiles makes the index
  larger than the rows.

## Open questions

1. **The type guard has gaps.** The author asks the maintainer to accept each one:
   - `Transform` of a player gets its guard in step 6;
   - a command (`Steering`, `OrbTarget`, `MoveRules`) has no guard, because its source is a
     plugin point above the owner in the layers;
   - an `insert` of the bundle of an owner on a live entity compiles, and nothing reports it.
2. **Two commands in one phase.** A later command must read what an earlier one set. Two
   mechanisms exist: the executor runs `apply_body_requests` after each command, or a command
   reads the pending request of its target before the stored value. The author did not read the
   command executor, so this text does not choose.
3. **`Vitals` keeps its counters.** An earlier ruling asked for end ticks with a queue of
   deadlines. The author kept `tick_vitals` as a system of the owner, for the reasons of section
   "Options not chosen". The maintainer can reverse it.
4. **`LocalMotion`.** 9 places write it. The author proposes an issue outside this pull request.
5. **The size of the pull request.** About 220 files in the physics, damage, attribute, player
   and client domains. AGENTS.md asks for a split above about 3,000 added lines or more than one
   crate group. The maintainer ruled for one pull request; this text records it as an exception
   of the maintainer.

6. **The arrival index across systems.** An attack and a command of a client packet come from
   two systems. One order needs an index that the ingest gives each play packet. The author did
   not read the ingest. The fallback applies the commands of packets after the attacks of the
   tick, which is a deviation from ATK-ORD-004.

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
   ATK-ORD-002 requires. With `tick_vitals` they are the three systems of the damage plugin that
   write `Vital`.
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
falls, exactly one writer for each component, `MoveRules` for #1295 and one pull request. A
second pass read that text. The maintainer ruled again: one writer also for `Vitals` and the
`Transform` of a player, no exception for a dead body, and no latency of a request. A third pass
showed that one writing system, a stored `Body` that is always current and no latency do not go
together. The maintainer ruled for one owner plugin with a fixed set of systems, and amended
determinations 3 and 5. This text applies that ruling. No review pass read it yet. Its open
questions wait for the maintainer.

## References

- RFD 1: Requests for Discussion.
- RFD 2: Mission, principles and values.
- RFD 27: Cut the physics kernel into eight crates.
- RFD 57: Entity replication inside the dimension world.
- `docs/spec/entity-physics.md`, `docs/spec/entity-damage.md`, `docs/spec/entity-ai-timing.md`,
  `docs/spec/player-attack.md`.
