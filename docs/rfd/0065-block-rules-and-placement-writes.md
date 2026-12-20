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
test of the block fails, the kernel breaks the block with its drop (PLC-TCK-001). The update flags
keep only the bits of the game.

`Adapt { given }` is a set without `strict` (CON-RUN-001). `given` lists the sides and the `up`
property that the command gives. They keep their values, and the neighbours give the rest. A placement is an `Adapt` with no given side, followed by
the support test (CON-RUN-006). Both kinds call the same function of the block behaviour.

### One placement contract

`BlockBehaviour::resolve_placement` takes the state, the target and a read that returns a `Result`.
It returns `Placement { state, stays }`, or `Unavailable` when a read fails. A caller that gets
`Unavailable` refuses the placement with no effect. `Cx::place` and the placement plugin call this
one hook with the same read rule.

- The hook reads every position that it needs, in a set that does not depend on the results
  (PLC-LOD-001). The support evaluator tests each leaf once, with no short-circuit, and returns the
  first error. The shape update path of the kernel short-circuits and treats an unreadable position as
  "keeps".
- The hook reads the target position as the resolved state, in the support test. The test describes
  the block that stands there after the write, so both callers see the same test.
- A state that the connection table does not hold keeps the state of the request. The evaluator
  names this case `NoEntry`, so it is not an error of a read.
- A refusal counts in `refused_placements`, not in `refused_sets`.
- `Cx::place` inside a tile task defers the write to the serial commit, as `schedule_tick` does.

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

### The cascade of each write completes before the next write

The kernel applies one message with its shape updates and its neighbour updates. Then it applies the
next message. This is the semantics of one set outside a chain in the game (`block-simulation.md`,
SIM-NBR-003). The result of a write then does not depend on the writes after it in the same tick.

### One overlay of pending writes

`PendingWrites` in `mcrs_minecraft_engine_block` holds the direct writes of the tick. `BlockWrites`
is its one public handle. A break and a placement record each write that they request, and a placement reads through the overlay. These are
the properties of the overlay:

- It holds only the direct writes, never a cascade. The kernel calculates the cascades later, and the
  placement resolves its state again at write time. PLC-TCK-001 states that the placement does not
  read the cascades.
- It holds only loaded positions. A write never makes an unloaded position readable (PLC-LOD-001).
- A command such as `/fill` does not record its writes. The order of a command and a placement in one
  tick is open (`block-placing.md`, U15).
- `BlockBreakPlugin` owns it and clears it after the block simulation of the tick. After the block
  simulation, the world holds each write.

Without the overlay, the placement reads the world before the breaks of the same tick. A copy of the
world for each placement costs more and gives the same reads.

### The engine owns the bake

`BlockSimulationPlugin` holds two `fn` pointers: one bakes the rules and one bakes the drops. The
plugin bakes the rules and the drops. It bakes the rules again when the blocks or the registries
change. It bakes the drops again when these change or when the item table changes, and then it derives the tick tables, for example the random tick index, again. The
vanilla layer names its rule type once.

The bake, the rebuild and the derived tables are one materialization, so they get one owner. A stored
callback is a `fn` pointer, as the rules of `CLAUDE.md` ask.

### The bake stays per dimension

Each dimension sub-app bakes its own rules. The baked rules are derived state with one owner in each
world, as `FallingBlockRules` already are. `DimInput` stays without a type parameter.

The reasons:

- The only path from the main app to a dimension is a field of `DimInput`. A field for the rules makes
  `DimInput` generic over the rule type, and each engine crate that names `DimInput` then names the
  vanilla rules.
- Type erasure would remove the type parameter. It needs `dyn` or `Any`, which the library rules forbid.
- A shared pointer would let the dimensions share one bake. The rule "no shared ownership" forbids a
  second shared pointer.
- A bake for each dimension runs once at the start of the dimension and once for each change of the
  registry snapshot. No measurement shows that this cost matters.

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
  erasure, or through a second shared pointer. See "The bake stays per dimension".

## What would reopen this

- A measurement of the bake on the vanilla data, for each dimension of a large server, that shows a
  delay that a player sees at a registry reload or at the start of a dimension. The measurement names
  its command and its numbers.
- A decision on U15 that commands record their writes in the overlay.
- A behaviour that needs the placed state before the kernel applies the write.
