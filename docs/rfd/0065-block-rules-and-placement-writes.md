# RFD 65: Block rules and placement writes

- Authors: andreypfau
- State: discussion
- Labels: block, simulation, ecs, architecture

This RFD records how a placement becomes a block write, the order in which the kernel applies the
block writes of one tick, and the owner of the baked block rules. Read it before you change
`mcrs_minecraft_engine_block`, `mcrs_minecraft_engine_block_update`, `mcrs_minecraft_simulation` or
the placement plugin of the vanilla layer. `docs/spec/block-placing.md` (PLC-TCK-001, PLC-TCK-002,
DEV-6) and `docs/spec/block-connections.md` (CON-RUN-001, CON-RUN-006) state the behaviour. This RFD
holds the reasons.

The maintainer decided these points:

- A placement is its own write kind. The kernel resolves the placed state at write time.
- The kernel runs the checks that read the placed state, and it reports the result of the write.
- The placement plugin runs the other checks when it handles the request.
- The kernel completes the cascade of each write before the next write.
- One overlay of pending writes serves the break systems and the placement systems.
- The engine block simulation plugin owns the bake of the block rules.
- The bake stays per dimension.

## Problem

A break request and a placement request can arrive in the same tick. The game completes each
request with its cascades before the next request starts (DEV-6). mcrs runs the break systems
before the placement systems. Both send their writes to the kernel of the dimension, and the kernel
applies them later in the tick. These defects followed:

- A placement read the world as it was before the breaks of the same tick. It refused a target that
  a break of the same tick makes air, and it read the old neighbours.
- The placement system calculated the placed state, connections included, when it ran. A cascade of
  an earlier break then changed a neighbour, and the placed block kept the old connections. Experiment
  E13 of `block-connections.md` shows the state that the game gives (PLC-TCK-002).
- The kind "placement" was a bit in the update flags. These flags mirror the bits of the game. An extra
  bit changes the meaning of the value for each reader.
- The vanilla layer baked the rules and the drops, and it baked them again when the registry snapshot
  changed. The engine derived the random tick index from the rules only once, so the index did not
  follow a new bake. The bake, the rebuild and the derived tables had two owners in two layers.

## Decisions

### A placement is a write kind

`BlockSetRequest` and the kernel message `Set` carry one `WriteKind`, defined in
`mcrs_minecraft_block_behaviour`. The kinds are `Set`, `Place` and `Adapt`. The kernel resolves the
placed state when it applies the write: it calculates again each property that the neighbours give,
from the world after the cascades of the earlier writes. Then it writes the state. If the support
test of the block fails, the kernel refuses the write: no block changes and no item drops
(PLC-TCK-003). The update flags keep only the bits of the game.

`Adapt { listed }` is a set without `strict` (CON-RUN-001). `listed` is a `PropertySet` of
`mcrs_minecraft_block`: a bitset over the property indices of the block, so it names no wall side.
Each listed property keeps the value of the command. The kernel calculates each other calculated
property from the neighbours. That calculation does not read a listed calculated property, so wall
`up` comes from the calculated sides. It reads the listed properties that are not calculated, such as
`facing` of a gate. A placement is an `Adapt` with an empty set, followed by the support test
(CON-RUN-006).

`BlockBehaviour::resolve_placement` and `BlockBehaviour::adapt_state` are two hooks. The vanilla
implementation calls one function of the connections for both, so a placement and an `Adapt` with an
empty set give the same state. A block rule of another type must keep the two hooks consistent.

The command `/fill` without `strict` produces `Adapt`. It builds `listed` from the properties that
the command text names, through `BlockProperties::index_of`. It sends `Set` for a position that the
mode `hollow` empties. No command with `strict` exists yet. When one exists, it sends `Set`.

After the write, the normal shape updates run. A neighbour that changes sends a shape update back,
and that update calculates the side to P again, also when the command listed that side. A `strict`
set calculates nothing and sends no shape update.

### One placement contract

`BlockBehaviour::resolve_placement` takes the state, the target and a read that returns a `Result`.
It returns `Placement { state, stays }`, or `Unavailable` when a read fails. A caller that gets
`Unavailable` refuses the placement with no effect. Only `Cx::write` calls this hook. The placement
plugin does not calculate the placed state with connections and support.

- The hook reads every position that it needs, in a set that does not depend on the results
  (PLC-LOD-001). The support evaluator tests each leaf once, with no short-circuit, and returns the
  first error. The shape update path of the kernel short-circuits and treats an unreadable position as
  "keeps".
- The hook reads the target position as the resolved state, in the support test. The test describes
  the block that stands there after the write.
- The connection rules never refuse a placement (CON-RUN-006). A state that the connection table does
  not hold keeps the state of the request. This is a table miss, not an error of a read.
- A refused `Place` counts in `refused_placements`. A refused `Set` or `Adapt` counts in
  `refused_sets`. The kind of the write decides the counter.
- `Cx::write` inside a tile task defers the write to the serial commit, as
  `schedule_tick` does.

The reasons:

- The connections and the support of a placed block depend on the neighbours at write time. Only the
  kernel sees the world after each cascade.
- A placement system that calculates the final state must run the cascades of the earlier writes
  itself. That is a second kernel.
- A bit for a concept of mcrs in a value that mirrors the game makes each reader mask it.

Sets and placements share one queue and one stamp order. The order is the order in which the systems
write the requests: the breaks first, then the placements, each kind in the order of arrival
(PLC-TCK-001). A second queue needs a rule to merge it with the first, and the order of arrival is
that rule already.

### Placement checks and the write outcome

The checks of PLC-ORD-001 have two places (PLC-TCK-001, PLC-TCK-003):

- The plugin `BlockPlacePlugin` of `mcrs_minecraft_vanilla_block_place` runs the checks that do not
  read the placed state: the reach, the cursor, the clicked height, an open teleport, the held item,
  the game mode, the replaceable target through the overlay, the operator blocks and the height of the
  target. These are steps 1 to 11 and step 15.
- The kernel runs steps 12, 13 and 14 at the write: the placed state with its connections, the
  support, and the entities in the way.

`WriteKind::Place { expected }` carries the state of the target that the plugin read through the
overlay. Before step 12, the kernel compares the target with `expected`. When they differ, the kernel
refuses the write with `TargetChanged`. Thus a write of the tick that changes the target after the
checks of the plugin cannot make the kernel replace a block that the checks did not see.

The kernel tests step 14 with the collision shape of the resolved state, through a `BodyView`. The
method `BodyView::occupants` returns the boxes of the blockers that overlap a box. A kernel without
entities takes `NoBodies`. The engine gives a view over the players that are not spectators and the
living entities of `BodyGrid`.

A writer that needs the result of a write puts a `WriteId` in `BlockSetRequest`. The kernel then adds
one `WriteOutcome { id, pos, result }` to `StepOutput::outcomes`. The result is
`Written { state, changed }` or `Refused(reason)`, and the reasons are `Unloaded`, `TargetChanged`,
`Unsupported` and `Obstructed`. A write that a tile task defers reports at the commit. The engine
sends each outcome as the message `BlockWriteOutcome` of `mcrs_minecraft_engine_block_update`. The
sender chooses the id, and the id is not unique between senders. A reader matches the id, the
dimension and the position.

The plugin has two systems in one tick:

1. `TickSet::ClientInput`, after `BlockBreakSet`: the checks of the request. A request that passes
   sends a `Place` write through the overlay and records an answer.
2. `TickSet::WorldWrite`, after `BlockSimulationSet`: the answer. For `Written`, it consumes one item
   when the placer is not in creative mode, and it writes the swing. For a refusal, or when no outcome
   arrives, it sends the message of PLC-HGT-004 when its conditions are true. In each case it then
   sends the refresh, with the states of the world after the write and its cascades (PLC-TCK-005).

A request with no outcome is answered as a refusal. This is true when a dimension has no block rules,
so the kernel does not run. The engine sends the acknowledgement of each request.

The reasons:

- The state that steps 12 to 14 test exists only after the cascades of the earlier writes. Only the
  kernel sees it.
- Steps 1 to 11 and step 15 read only the request and the target. They can run before the write, and
  a refusal there sends no write.
- An outcome keyed by an id of the sender lets another writer, such as a command, read its results
  later, with no new message.

### The cascade of each write completes before the next write

The kernel applies one message with its shape updates and its neighbour updates. Then it applies the
next message. This is the semantics of one set outside a chain in the game (`block-simulation.md`,
SIM-NBR-003). The result of a write then does not depend on the writes after it in the same tick.

### One overlay of pending writes

`PendingWrites` in `mcrs_minecraft_engine_block` holds the direct writes of the tick. `BlockWrites`
is its one public handle. A break and a placement record each write that they request, and a placement reads through the overlay. These are
the properties of the overlay:

- It holds only the direct writes, never a cascade. The kernel calculates the cascades later, and the
  kernel resolves the placed state at write time. The checks of the plugin do not read the cascades
  (PLC-TCK-001).
- It holds the requested state of a placement, so a later request of the tick reads that state at
  the target.
- It holds only loaded positions. A write never makes an unloaded position readable (PLC-LOD-001).
- A command such as `/fill` does not record its writes. The order of a command and a placement in one
  tick is open (`block-placing.md`, U15).
- `BlockBreakPlugin` owns it and clears it after the block simulation of the tick. After the block
  simulation, the world holds each write.

Without the overlay, the placement reads the world before the breaks of the same tick. A copy of the
world for each placement costs more and gives the same reads.

### The engine owns the bake

`BlockSimulationPlugin` holds two `fn` pointers and inserts them as the `BlockBake` resource: one
bakes the rules and one bakes the drops. The
plugin bakes the rules and the drops. It bakes the rules again when the blocks or the registries
change. It bakes the drops again when these change or when the item table changes, and then it derives the tick tables, for example the random tick index, again. The
vanilla layer names its rule type once.

The bake, the rebuild and the derived tables are one materialization, so they get one owner. A stored
callback is a `fn` pointer, as the rules of `CLAUDE.md` ask.

### The bake stays per dimension

Each dimension sub-app bakes its own rules. The baked rules are derived state with one owner in each
world, as `FallingBlockRules` already are. `DimInput` stays without a type parameter.

The facts:

- The registry snapshot reaches a dimension as `DimInput.registries` in each tick. It also reaches
  the dimension at build, through `extract_registries` and `copy_host_resources`.
- A bake in the main app can use only the copy of the build time. That copy is stale after a later
  snapshot. The other way is a new field of `DimInput`. A field cannot name the rule type of a plugin
  without a generic parameter or an erased value, and the library rules forbid `dyn` and `Any`.
- `Versioned` already shares its snapshot through an `Arc`. A shared pointer for the baked rules
  would add a second owner of shared data, and the rule "no shared ownership" forbids it.
- A copy of the rules costs about 1 to 2 MB. The bake runs at the build of a dimension and at each
  change of the snapshot. The rebuilds of dimensions run in parallel, each in its own sub-app.

Tens of dimensions and a runtime `/reload` are expected. The cost of the per-dimension bake then
grows with the count of dimensions, and a reload bakes in each dimension at the same time.

The next step is a general mechanism for derived plugin data that crosses into dimensions. The main
app bakes the data off the tick, and a dimension applies it at the start of a tick. The mechanism
also covers the falling-block rules, the loot and the heightmap predicates. It is a separate design.
The bake in each dimension stays until that design lands.

The bake does not fail. Without registries, the bake of the rules returns tables in which every state
is inert. A rebuild inserts the rules only when they differ from the stored rules, so
`Changed<BlockRules<B>>` fires on a real change. The bake functions are a `BlockBake` resource that
`BlockSimulationPlugin` inserts.

## Rejected options

- A placement bit in the update flags. The flags mirror the game; see "A placement is a write kind".
- The placement system calculates the final state and sends a plain set. The state misses the cascades
  of the earlier writes (PLC-TCK-002).
- The overlay holds the cascades too. The overlay then runs the kernel a second time, outside the
  kernel.
- A second queue for placements that the kernel applies after all sets. It needs its own order rule.
- The kernel applies all writes first and all cascades after them. The game completes each request
  with its cascades. Two writes with a common neighbour then give a different end state.
- One bake in the main app that the dimensions share: through a generic `DimInput`, through type
  erasure, or through a shared pointer. See "The bake stays per dimension".

## What would reopen this

- A measurement of the bake on the vanilla data, for each dimension of a large server, that shows a
  delay that a player sees at a registry reload or at the start of a dimension. The measurement names
  its command and its numbers.
- A decision on U15 that commands record their writes in the overlay.
- A behaviour that needs the placed state before the kernel applies the write.
