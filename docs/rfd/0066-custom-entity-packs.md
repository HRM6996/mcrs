# RFD 66: Custom entity packs, resource-pack loading and `data`/`rules` CPU pose

- Authors: HRM6996
- State: prediscussion
- Labels: render, entity, client

This RFD proposes how `mcrs` opens its Bedrock entity and Molang pipeline to external clients and
servers without adding a second loader, a second variable model or a parallel renderer. It answers
the seven points raised when issue #1403 was accepted as RFD 66.

Layer names in this RFD follow the directories under `crates/` and the ranks of
`xtask/src/layer_dependencies.rs` (`base` = 0, `wire` = 1, `network` = 2, `data` = 3, `rules` = 4,
`engine` and `render` = 5, `vanilla` = 6, `app` = 7). In #1403, "layer 4" refers to the
`data`/`rules` layer below `engine` and `render`.

Where a sentence records guidance already stated by the maintainer on #1403, the text marks it
**Settled in #1403**. Every other design choice is **Proposed** for determination before this RFD
moves to `published`.

Related work: #1403 (this RFD), #1109 (render boundary and WGSL-derived layout refactor), #1234
(llvmpipe 128 MiB storage-buffer limit), #1296 (per-entity hide and player skin pixels), #1300
(overlay resource packs), `docs/molang.md`, `docs/entity-render.md`, `docs/entity-render-budget.md`,
and RFD 51 (`docs/rfd/0051-crate-boundaries.md`).

## Problem

`mcrs` already compiles Bedrock `.geo.json`, `.animation.json`, `.entity.json` and
`render_controllers` into a GPU compute pose, cull, expand and draw pipeline. Today, four walls
prevent external clients and servers from using it:

1. **Closed pack loading.** `EntityAssets::build` hardcodes `EntityPack::repository()`, which embeds
   `assets/mcrs/entity/` via `build.rs` and `include_str!`. External hosts must either bypass the
   entity pipeline or maintain their own `std::fs` loader and renderer.
2. **Vanilla-only definition key.** `EntityAssets.kinds` maps only `EntityType -> usize`, so custom
   entity models with non-vanilla identifiers have no key in the renderer.
3. **Render-only CPU geometry, animation and locators.** `mcrs_minecraft_entity_model`,
   `mcrs_minecraft_entity_geometry` and `mcrs_minecraft_entity_animation` sit under
   `crates/render/entity/`, even though they depend on neither Bevy nor `wgpu`. Servers cannot link
   them to compute posed bone transforms or Bedrock `locators` for ballistics, seats or hit
   detection.
4. **GPU table, cap and boundary walls.** Static `models`, `bones` and `variants` tables sit in
   64 KiB `var<uniform>` bindings; `cutout` allocates dense
   `textures * (cuboids + 2 * explicit_faces)` bytes; `fitting_capacities` scales `bone_matrices`
   and `faces` by global maxima across all definitions; and `EntityRenderState` / raw `EntityGpu`
   buffers are `pub(crate)`, leaving external passes with no way to draw posed entities.

Separately, `pose_program.rs` still rejects `PureInput::Variable`, aborts the whole definition on
any `ChannelClass::State` channel, and rejects non-zero `start_delay` / `loop_delay`. That defect
is already covered by the published design of `docs/molang.md` (§5.1, §10.1) and
`docs/entity-render.md` (§4.5); per #1403 it needs no new determination and moves in parallel as a
separate pull request (Track A.1).

## What is known

All `mcrs` source facts and `cargo tree` results were checked at commit `7d28aa00ce` (`origin/main`).
Each group states whether it is **read from source**, **measured from an external corpus**, or
**calculated (not yet measured on GPU)**.

### Current `mcrs` crates and loading paths (read from source)

| Fact | Source |
|---|---|
| `EntityPack::repository()` embeds **12** JSON files (3 each in `entity/`, `animations/`, `geometry/`, `render_controllers/`); `build.rs` uses non-recursive `read_dir` and skips `geometry/block/` (20 files), matching `entity_pack.rs:51` | `crates/render/entity/mcrs_minecraft_entity_library/build.rs:23-32`, `src/entity_pack.rs:51` |
| `assets/mcrs/entity` is already bundled into `web_assets.bin` for `wasm32` builds, and `ResourceSet::load` already reads `mcrs/entity/geometry` from `AssetSourceId::Default` for `BlockEntityModels` | `crates/app/mcrs_minecraft_client/build.rs:16`, `crates/render/model/mcrs_minecraft_resource_set/src/block_entity_model.rs:19` |
| `ResourceSet::load` reads `"vanilla"` (`AssetSourceId::from("vanilla")`) through `mcrs_minecraft_client_jar::is_resource` (8 folders: `equipment`, `blockstates`, `models`, `textures`, `items`, `atlases`, `font`, `lang`), and separately reads only the 3-entry `BLOCK_ENTITY_DIRECTORIES` list from `AssetSourceId::Default` | `crates/render/model/mcrs_minecraft_resource_set/src/resource_set.rs:18,67-84`, `crates/data/registry/mcrs_minecraft_client_jar/src/resource.rs:1-41` |
| `PackLayers` lives in `crates/engine/core/mcrs_minecraft_assets/` (`Layer::Engine`) and passes `read_directory` and `is_directory` straight through to `self.inner` without merging overlay directories | `crates/engine/core/mcrs_minecraft_assets/src/packs.rs:227-236` |
| `PackFiles::add_file` rejects duplicate paths with `Err(PackError::Duplicate)` | `crates/data/registry/mcrs_minecraft_resource_pack/src/pack_files.rs:11-19` |
| `EntityAssets.kinds` is `HashMap<EntityType, usize>`, `EntityPack::repository()` is called at line 118, and `pub(crate) fn add_pack` is at line 142; `EntityAssets.variants` and `box_size` also still consult `EntityType` | `crates/render/entity/mcrs_minecraft_entity_view/src/entity_assets.rs:31-32,58,118,142`, `entity_library.rs:334-350` |
| `SKIN_SLOTS = 256` 64×64 skin slots are appended after pack textures; `texture_identifier` maps bare paths to `minecraft:`; `EntityLibrary::build` silently drops definitions past `MAX_DEFINITIONS = 16` and textures past `MAX_ARRAYS = 8` with only a diagnostic warning | `entity_assets.rs:22,83-89,148`, `entity_library.rs:118-134,285-298` |
| `VariableLayout` (`layout.rs:31-36`, `impl` 43–104) and `Variables` (`subject.rs:7-71`) implement the dense `f32`/`bits` column with an `is_set` flag per slot and **no dirty tracking**; `lowering.rs:1196` auto-declares read-only `variable.*` references seen during `Rig::compile` (not variables used only in render controllers); `EntityAnimation::variables()` returns `&Variables` only | `crates/base/math/mcrs_molang/src/layout.rs:31-104`, `lowering.rs:1196`, `crates/base/math/mcrs_molang_vm/src/subject.rs:7-71`, `entity_animation.rs:69,85,103-106`, `rig.rs:62,156` |
| `records.rs:68,92` defines `INPUT_VALUES = 32` and `InputRecord = 160 B`, whereas `docs/molang.md:356` and `docs/entity-render.md:216,220` still document 16 slots and 96 B | `crates/render/entity/mcrs_minecraft_entity_library/src/records.rs:68,92` |
| Bedrock `locators` are already parsed and baked into `BakedLocator { name, bone, position, rotation, ignore_inherited_scale }`; `PoseBinding::model_transforms` computes CPU model-space bone `Affine3A` transforms | `crates/render/entity/mcrs_minecraft_entity_geometry/src/geometry.rs:118,132-134,141,299-323`, `crates/render/entity/mcrs_minecraft_entity_animation/src/pose_binding.rs:50-76` |
| `EntityPack::load` (in `mcrs_minecraft_entity_library/src/entity_pack.rs`) compiles `RenderControllers` from `mcrs_minecraft_render_controller` (`crates/render/world/`, `Layer::Render`), which depends on `mcrs_minecraft_entity_animation`, `pack_file`, `molang`, `molang_vm` (zero GPU/Bevy deps) | `crates/render/world/mcrs_minecraft_render_controller/Cargo.toml` |
| `crates/base/`, `crates/data/`, and `crates/rules/` have **zero** normal dependencies on `bytemuck` (`mcrs_molang_gpu` uses `bytemuck` only under `[dev-dependencies]`) | `git grep -n bytemuck crates/base crates/data crates/rules` |
| `xtask/src/layer_dependencies.rs:46-53` forbids any layer except `Render` and `App` from depending on `Render`, and forbids `Render` from depending on `Network` or `Engine`; `xtask/src/checks.rs:97-100` lists `entity_animation`, `entity_geometry`, `entity_gpu`, `entity_model` in `NO_BEVY_OUTSIDE_LAYERS` | `xtask/src/layer_dependencies.rs:46-53`, `xtask/src/checks.rs:97-100` |

### Crate entry counts and normal dependencies (read from source and `cargo tree`)

Reverse dependencies come from `cargo tree --workspace -i <crate> -e normal --prefix none`. Direct
dependencies come from each crate's `Cargo.toml`. None of these three crates depend on Bevy,
`wgpu`, `tokio`, or any client/server crate.

| Crate | Current path | `src/` entries | Normal dependencies | Direct workspace consumers (normal) |
|---|---|---:|---|---|
| `mcrs_minecraft_entity_model` | `crates/render/entity/` | 6 | `bytemuck`, `glam` | `entity_geometry`, `entity_animation`, `entity_library`, `entity_gpu`, `resource_set` |
| `mcrs_minecraft_entity_geometry` | `crates/render/entity/` | 10 | `glam`, `entity_model`, `mcrs_minecraft_pack_file` (`crates/data/registry/`) | `entity_library`, `resource_set` |
| `mcrs_minecraft_entity_animation` | `crates/render/entity/` | 10 | `glam`, `entity_model`, `mcrs_minecraft_pack_file`, `mcrs_molang`, `mcrs_molang_vm` (`crates/base/math/`) | `entity_library`, `entity_view`, `render_controller` (`entity_gpu` is dev-only) |
| `mcrs_minecraft_entity_library` | `crates/render/entity/` | 13 | adds `half`, `entity`, `entity_geometry`, `entity_visual*`, `render_controller`, `resource_pack`, `molang_gpu`, etc. | `entity_gpu`, `entity_view`, `entity_render` |

Moving `entity_model` and `entity_geometry` into `crates/data/entity/` (rank 3) and
`entity_animation` into `crates/rules/entity/` (rank 4) keeps every edge pointing downward in
`xtask/src/layer_dependencies.rs`.

### External client and server workload (measured from an external corpus)

Static inspection (file/JSON/PNG inventory over `assets/` and `crates/`) of one external
tactical-combat client and server built on `mcrs` supplies a concrete non-vanilla Bedrock corpus
and a real server-side pose consumer:

| Metric | Measured value | Current `mcrs` limit |
|---|---:|---:|
| `.geo.json` models | 151 (24.0 MiB raw JSON) | `MAX_DEFINITIONS = 16` |
| `.animation.json` files / clips | 56 files, 991 clips (5.0 MiB raw JSON) | — |
| `.png` textures (all non-UI) | 188 (5.75 MiB), 18 distinct `(w, h)` sizes | `MAX_ARRAYS = 8` |
| Distinct `max(w, h)` array sides | 7 (`16, 32, 64, 128, 256, 512, 1024`) | `MAX_ARRAYS = 8` (combined with vanilla + skins) |
| Total bones across all models | 1,713 (max 53 in one vehicle, max depth 6) | 1,365 in 64 KiB `var<uniform>` |
| Total cubes across all models | 11,148 (max 992 in one vehicle) | — |
| Max hideable parts on one vehicle | 68 (61 destructible deco cubes + 6 ERA plates + rupture tip) | `HIDEABLE_ENTRIES = 16` |
| Scalar inputs on one vehicle | 20 floats (turret, RCWS, deploy, steer, 14 wheel offsets) | `INPUT_VALUES = 32` |
| Concurrent clips on one weapon | 1 active clip (max 54 clips defined in one file) | `CLIP_SLOTS = 4` |
| Bedrock `"locators"` entries | 0 / 151 (custom parser omitted `locators`; sockets are named bones like `muzzle_point`, `eject_port`, `slot_optic`, `barrel`, `gun_mantlet`) | already parsed by `mcrs_minecraft_entity_geometry` |
| Molang expressions in `.animation.json` | 0 / 56 (analytic posing runs in ~1,000 lines of custom CPU code instead) | — |

**Server-side consumers of CPU bone poses and sockets (RFD 51 evidence):** pure-CPU server and
shared crates (`glam`, `serde`, no Bevy render, no `wgpu`) evaluate posed bones on vehicles for:
- main cannon, RCWS and MLRS (4×10, 2×3) muzzle origins and firing directions for ballistics;
- barrel-to-world obstacle collision sweeps and RCWS self-obstruction raycasts against own
  `.geo.json` cubes;
- passenger seat and optic anchor world positions;
- multi-part armor-layer raycasts and destructible deco-cube hit detection (including detached
  turret subtree removal).

**Resource-pack workaround today:** the external client wraps
`AssetSourceBuilders::get_mut("vanilla")` with a custom `ErasedAssetReader` to mount its custom
namespace (`items/`, `models/item/`, `textures/item/`, merged `lang/`), while reading Bedrock
`.geo.json`, `.animation.json` and textures directly from disk via `std::fs`.

### GPU table and binding-budget walls (calculated from struct layouts, not measured on GPU)

`gpu_record.rs:52-55` asserts `ModelRecord` = 64 B, `BoneRecord` = 48 B, `CuboidRecord` = 32 B and
`ExplicitFaceRecord` = 64 B at compile time. `VariantRecord` (`entity_library.rs:41-45`) holds
`u32 + [f32; 2] + u32` = 16 B (no compile-time `assert!`).

| Resource / check | Calculation | Result |
|---|---|---|
| `bones` (`var<uniform>`, 64 KiB WebGPU cap) | `floor(65,536 / 48)` = 1,365 bones max; external corpus = `1,713 × 48` | **82,224 B (80.3 KiB)** — overflows `tables_fit()` by 16,688 B (348 bones) before adding vanilla |
| `models` (`var<uniform>`, 64 KiB cap) | `floor(65,536 / 64)` = 1,024 models max | fits 151 models (9.4 KiB) |
| `variants` (`var<uniform>`, 64 KiB cap) | `floor(65,536 / 16)` = 4,096 variants max | fits 464 variants (`7,424 B = 7.25 KiB`) |
| `cutout` (dense `textures × slots`) | `slots = cuboids.len() / 32 = cuboids + 2 * explicit_faces` (`entity_library.rs:277`, `cuboid_records.rs:30-32`). Lower bound (0 explicit faces): `(188 + 256) × 11,148` | **>= 4,949,712 B (4.72 MiB)** before vanilla; rotated / per-face-UV cubes emit up to 13 slots per 6-face cube, leaving unused padding bytes permanently zero |
| `faces` binding 14 in `fitting_capacities` (128 MiB limit, #1234) | `arrays × max_lanes × 3 × 8`; `max_lanes` sums the top `MAX_LAYERS = 4` geometries (`entity_library.rs:210-213`). Single 992-cube layer × 7 arrays = `166,656 B/rig` (vs frog `2 × 16 × 24 = 768 B/rig`) | `full_rigs` drops from **75,000** to **805** (`93×` loss) for 1 layer (or **704** at `MAX_ARRAYS = 8`); 4 active high-cube layers divide that further |
| `bone_matrices` per rig | `max_bones × 48` (sums top 4 layers). Single layer: pig (6) = 288 B; frog (16) = 768 B; tank (53) = **2,544 B** | `8.8×` vs pig, `3.3×` vs frog for 1 layer |
| Stage storage-buffer slots (`gpu_layouts.rs:43-92`) | `POSE` (43–55): **8 storage + 3 uniform**; `EXPAND` (56–69): **8 storage + 4 uniform**; `DRAW` (82–92): **6 storage + 3 uniform** | Merging `models`/`bones`/`variants`/`cuboids`/`cutout` into one storage buffer shrinks `EXPAND` (8→7), keeps `DRAW` at 6 (6→6, 3→1 uniform), and grows `POSE` (8→9, requiring one consolidated binding) |

Gaps against `docs/entity-render-budget.md`: no GPU frame-time or bandwidth numbers exist yet for
large custom rigs or packed storage tables on tiers `M`, `D`, or `W`, and the `Compatibility`
(`rgba32float` bone texture) and `Minimal` (WebGL2 CPU batch VM) paths of `docs/entity-render.md`
§6 are not yet sized for custom rigs.

## Proposal

Keep one pipeline for vanilla and custom entities: vanilla is the default pack, shading stays on the
single deferred path of `docs/entity-render.md` §5.5 (including its reserved emissive channel), and
no mode-toggle flag or parallel entity renderer is added.

### 1. One resource-pack layer for all pack files

**Settled in #1403:** no `add_entity_pack` API. Entity packs load through the same resource-pack
layer as vanilla assets, item models, block models and `lang/*.json`.

**Proposed:**
- Wire one ordered resource-pack stack in `crates/app/` (avoiding any `Render -> Engine` edge
  forbidden by `xtask/src/layer_dependencies.rs:50`): Minecraft vanilla jar → built-in `mcrs` pack
  (`assets/mcrs/...`, native disk or `web_assets.bin`) → host/user overlay packs.
- Resolve file overrides inside the `ErasedAssetReader` layer **before** populating `PackFiles`,
  because `PackFiles::add_file` rejects duplicate paths.
- Extend the reader layering (aligning with #1300 / `PackLayers`) to merge `read_directory` and
  `is_directory` across overlay packs so `ResourceSet::load`'s `read_tree` discovers new custom
  `.geo.json`, `.animation.json`, `.entity.json`, and texture files.
- Extend `ResourceSet::load` to collect entity pack directories from `AssetSourceId::Default` (and
  overlays) into `ResourceSet::files()`. Keep `mcrs_minecraft_client_jar::is_resource` narrow for
  vanilla jar resolution so `web_rule()` / `is_web_resource()` do not unexpectedly change which jar
  folders ship in web builds, and preserve the `!path.starts_with("geometry/block/")` filter so the
  20 block-entity geometries do not enter entity packs.
- Remove `EntityPack::repository()` and `mcrs_minecraft_entity_library/build.rs`'s `include_str!`
  embed from production loading (which also removes an out-of-folder `include_str!` blocker to
  publishing crates). Vanilla mobs (`pig`, `frog`, `player`) load through the exact same loader as
  any custom pack, and future `animation_controllers/` reuse the same folder scan.
- On a headless server (no Bevy, no `ResourceSet`), the same pure loader reads from any
  `(&str, &[u8])` / `PackFiles` source.
- Custom pack texture references must carry an explicit namespace (`yourmod:...`), because
  `texture_identifier` defaults bare paths to `minecraft:`.

### 2. Client entity identifier as the definition key

**Settled in #1403:** replace `HashMap<EntityType, usize>` with lookup by client entity identifier
(`minecraft:pig`, `yourmod:turret`). Vanilla maps `EntityType` to its canonical identifier. The
protocol does not change.

**Proposed:**
- Key `EntityAssets` and `assign_slots` (`main_world.rs:88`) by client entity identifier through one
  uniform lookup path (no `if vanilla else custom` branch).
- Vanilla entities resolve via `EntityType -> identifier`; host entities attach their client entity
  identifier component directly (how the host chooses or replicates that identifier stays outside
  `mcrs` and leaves the Minecraft protocol unchanged).
- Migrate or scope `EntityAssets.variants` and `box_size` (`entity_library.rs:334-350`) so custom
  identifiers work cleanly without requiring an `EntityType` entry (baked rest bounds already serve
  as `box_size`'s fallback).
- Define explicit behavior when a requested identifier is missing or truncated by
  `MAX_DEFINITIONS`: log once and skip slot assignment (never silently substitute another model).

### 3. `VariableLayout` column, not a map

**Settled in #1403:** do not add a per-entity map (`EntityMolangVars::from([(name, value)])`). Use
the dense `VariableLayout` column of `docs/molang.md` §5.1.

**Proposed:**
- At asset load, the host resolves variable names to `VariableSlot` once via `rig.layout().slot(name)`.
- Add mutable slot access and per-entity dirty tracking on top of `Variables` / `EntityAnimation`
  (today `EntityAnimation::variables()` is `&Variables` only and `Variables` stores no dirty bits),
  so writing a slot whose value changed marks only that entity's `InputRecord` dirty for upload and
  makes host-vs-`pre_animation` write precedence explicit.
- Reconcile the `InputRecord` size drift in `docs/molang.md:356` and `docs/entity-render.md:216,220`
  (16 slots / 96 B vs actual `INPUT_VALUES = 32` / 160 B in `records.rs:68,92`) as part of Track A.1,
  and verify total slot headroom across `State` channels + `cpu_queries` + scalar variables.
- Note that `lowering.rs:1196` declares read-only `variable.*` slots only for expressions seen in
  `Rig::compile`; variables read exclusively by render controllers need a shared layout if hosts
  write them too (see **Open questions**).

### 4. Layer 4 (`data`/`rules`) CPU pose and Bedrock `locators` (RFD 51 justification)

**Settled in #1403:** gameplay attachment queries ask for Bedrock `locators` (not bones), because
`mcrs_minecraft_entity_geometry` already reads them, and a renderer-only query is not acceptable
because servers need muzzle and attachment positions too.

**Proposed (zero new crates):**
- Move three pure-CPU crates out of `crates/render/entity/` to `crates/data/` and `crates/rules/`
  (RFD 51 reasons: *"A user takes a capability without the rest"* — backed by the external server's
  ballistics, barrel sweep, seat and armor-raycast consumer — and *"The cut keeps the direction of
  the layers"*):
  - `mcrs_minecraft_entity_model` → `crates/data/entity/` (6 files; see Open question 2 regarding
    `bytemuck` and GPU records);
  - `mcrs_minecraft_entity_geometry` → `crates/data/entity/` (10 files; depends only on `glam`,
    `entity_model` and `mcrs_minecraft_pack_file` in `crates/data/registry/`);
  - `mcrs_minecraft_entity_animation` → `crates/rules/entity/` (10 files; depends only on `glam`,
    `entity_model`, `mcrs_minecraft_pack_file`, `mcrs_molang` and `mcrs_molang_vm`).
- Remove `mcrs_minecraft_entity_animation`, `mcrs_minecraft_entity_geometry`, and
  `mcrs_minecraft_entity_model` from `NO_BEVY_OUTSIDE_LAYERS` in `xtask/src/checks.rs:97-100` once
  they sit inside `NO_BEVY_LAYER_DIRS`.
- Add a locator evaluation helper in `mcrs_minecraft_entity_animation` on top of
  `PoseBinding::model_transforms` and `BakedGeometry.locators`, honoring
  `BakedLocator::ignore_inherited_scale`. Keep `model_transforms` and `BakedGeometry.cubes`
  accessible so servers can evaluate multi-part raycasts against the same posed transforms.
- Reuse the existing `"kernel-caller"` profile in `crates/profiles.json` (do not invent a new
  profile; RFD 51 restricts adding profiles to the maintainer) to guard `mcrs_minecraft_entity_animation`
  against pulling in `bevy*`, `wgpu`, or `tokio`.
- Moving `Clip` into `crates/rules/` also creates the natural place for future CPU/server keyframe
  events (`sound_effects`, `particle_effects`, `timeline`) without another crate move (those events
  are out of scope here).

### 5. External render passes via extra views (Track B, after #1109)

**Settled in #1403:** `EntityRenderState` and raw `EntityGpu` buffers stay private (`pub(crate)`).

**Proposed:**
- External passes (custom shadows, thermal overlays, outlines, decals) read posed entities through
  the extra-view path planned in `docs/entity-render.md` §10: reuse `bone_matrices` and rerun only
  `cull` and `expand` for the requested view.
- Expose that boundary only through the `ToRender` / `FromRender` types and WGSL-derived layouts of
  #1109 Steps 3 and 6.

### 6. Track B limits and mandatory measurements (after #1109)

**Settled in #1403:** moving tables out of `var<uniform>` competes with WebGPU's 8-storage-buffer
stage budget and #1234. Per `docs/entity-render.md` §11, no size or path change merges without
measurements in the format of `docs/entity-render-budget.md`, including the web path.

Before Track B alters any buffer layout or cap, record before/after numbers on tiers `M`, `D`, and
`W` (covering `Full`, `Compatibility` `rgba32float` bone texture, and `Minimal` CPU batch VM, plus
a 128 MiB storage-binding adapter matching #1234 and `passes_fit` on `wasm32`) using a custom-rig
benchmark scene alongside vanilla S1:

1. **Packed static storage buffer + `POSE` binding consolidation** for `models`, `bones`,
   `variants`, `cuboids` and `cutout`: keeps `EXPAND` at 7 storage buffers, `DRAW` at 6 (3→1
   uniform), and needs one binding consolidated in `POSE` (8→9 before consolidation) to stay `<= 8`
   per stage.
2. **Sparse `(model, texture)` cutout indexing**, replacing the dense
   `textures × (cuboids + 2 * explicit_faces)` table (at least 4.72 MiB before vanilla, larger with
   explicit cuboids).
3. **Per-definition arena sizing** for `faces` and `bone_matrices`, replacing
   `full_rigs × arrays × max_lanes × 3 × 8` and `full_rigs × global_max_bones` (removing the `93×`+
   cap collapse when high-cube vehicles join vanilla mobs, and easing #1234).
4. **Lifting caps** justified by measurements: `MAX_DEFINITIONS = 16`, widening hideable masks
   beyond `HIDEABLE_ENTRIES = 16` (external vehicles need up to 68), and revisiting `MAX_ARRAYS = 8`
   alongside `SKIN_SLOTS = 256` on WebGL2 (`max_texture_array_layers = 256`, where adding any custom
   64×64 texture splits skins across two arrays and consumes 2 of 8 array slots). Replace silent
   truncation with explicit load diagnostics or errors. `CLIP_SLOTS = 4` and `INPUT_VALUES = 32` stay
   unchanged until a real pack overflows them.

### 7. Order and vanilla invariance

**Settled in #1403:** vanilla mobs must not change. Each code step includes before/after client
screenshots of vanilla mobs (`pig`, `frog`, `player`).

1. **Track A.1 (parallel now, no RFD gate, approved in #1403):** `PureInput::Variable`, per-channel
   `ChannelClass::State` fallback in `InputRecord`, `start_delay` / `loop_delay` support, and
   reconciling the `INPUT_VALUES` doc drift (16 vs 32). Does not touch `gpu_layouts.rs`,
   `counts_readback.rs`, or the upload path.
2. **Step 1 (after RFD 66 is `published`):** move `entity_model`, `entity_geometry` and
   `entity_animation` to `crates/data/` and `crates/rules/`, update `NO_BEVY_OUTSIDE_LAYERS`, add
   locator evaluation, add the `"kernel-caller"` row in `crates/profiles.json`, and separate
   server-usable pack loading from `render_controllers` per Open question 3.
3. **Step 2 (after Step 1 and directory-merging overlay reader):** unify resource-pack loading for
   entity packs, remove `EntityPack::repository()` / `build.rs` embed, key `EntityAssets` by client
   entity identifier, and wire mutable dirty-column writes from `Variables`.
4. **Step 3 (after #1109 Steps 3 & 6 + budget measurements):** Track B static-table packing, sparse
   cutout, per-definition sizing (#1234), lifted caps, and the extra-view API.

## Options

- **Keep external models in a separate client/server stack (status quo).** Rejected: forces every
  host to duplicate Bedrock parsing, animation evaluation, culling, and G-buffer packing while
  forfeiting GPU posing and indirect batching.
- **Add `app.add_entity_pack`, a per-entity variable map, and a renderer-only bone query (original
  #1403 draft).** Rejected in #1403: creates a second pack loader, adds map lookups on every
  entity, hides socket queries from the server, and breaks encapsulation of `EntityRenderState`.
- **Duplicate a minimal CPU pose parser inside external servers.** Rejected: two parsers drift on
  rotation signs, `ignore_inherited_scale`, and parent inheritance.
- **Wait for all of #1109 before Track A.** Rejected: Track A.1 and the `data`/`rules`, pack, and
  identifier work do not touch `gpu_layouts.rs`, `counts_readback.rs`, or the upload path.
- **One resource-pack layer, `VariableLayout` column, identifier key, `data`/`rules` CPU pose +
  locators, and measured Track B after #1109 (this RFD).** Chosen direction.

## Open questions

1. **Pack path layout:** should entity packs inside a resource-pack namespace live under
   `<namespace>/entity/{entity,animations,geometry,render_controllers}/` (matching `assets/mcrs/entity/`
   and `block_entity_model.rs`'s `GEOMETRY_DIRECTORY = "mcrs/entity/geometry"`, keeping the
   `geometry/block/` exclusion), or directly under
   `<namespace>/{entity,animations,geometry,render_controllers}/`?
   *Recommendation:* keep `<namespace>/entity/...` so existing `mcrs/entity` assets and block entity
   models need no path churn.
2. **Placement of GPU record structs (`gpu_record.rs`, `cuboid_records.rs`) and `bytemuck`:**
   - *Option 4A:* keep them in `mcrs_minecraft_entity_model` (6 files). Adds `bytemuck` as a **new
     normal dependency** under `crates/data/` (today `mcrs_molang_gpu` uses `bytemuck` only in
     `[dev-dependencies]`).
   - *Option 4B:* move `gpu_record.rs` and `cuboid_records.rs` into `mcrs_minecraft_entity_library`
     so `crates/data/` holds zero GPU record formats and zero `bytemuck` dependency, leaving
     `entity_library/src` at 15/15 entries (no headroom for Track B files without redesign).
   *Recommendation:* maintainer ruling between keeping `bytemuck` out of `crates/data/` (4B) and
   keeping `entity_library` below 15 entries (4A).
3. **Server pack loader vs `mcrs_minecraft_render_controller`:** `EntityPack::load` compiles
   `render_controllers` (currently in `crates/render/world/`, though it has zero GPU/Bevy deps).
   Should a CPU-only loader (`.entity.json`, `.geo.json`, `.animation.json`) live in
   `mcrs_minecraft_entity_animation` (adding a normal dep on `entity_geometry`), or should
   `mcrs_minecraft_render_controller` also move down below `render`?
   *Recommendation:* keep a small CPU pack loader in `mcrs_minecraft_entity_animation` (servers do
   not need render controllers) and compose render controllers inside `entity_library`.
4. **Render-controller-only Molang variables:** should `Rig.layout` stay scoped to animation
   scripts/clips, or share one `VariableLayout` with `RenderControllers` so hosts can drive
   render-controller variables (e.g., visibility toggles) through the same column?
   *Recommendation:* share one `VariableLayout` if Track A.2 exposes host variable writes; otherwise
   hosts still need a second variable path for render controllers.

## What would reopen this

- GPU measurements for Track B showing that packing static tables into storage and consolidating
  `POSE` bindings regresses frame time on tier `M` or `W`, or fails `passes_fit` on WebGPU.
- A host requirement that `EntityLibrary` must stream or mutate definitions dynamically per frame
  rather than rebuilding on resource-pack reload.
- Proof that `EntityType` → identifier lookup introduces measurable cost on `assign_slots` (entity
  spawn) or reload paths.

## Not in scope

- #1296 (hiding an entity model in the world view and reading player skin pixels).
- #1298 (scene depth view after `WorldPass::Entities` and per-pass GPU timestamps).
- Client host overrides (#1293 camera, #1294 input suppression/remapping, #1295 movement
  modifiers) — to be proposed in a separate RFD per #1403.
- Non-entity holders (`GeoBlockRenderer`, `GeoItemRenderer`, attached child-model hierarchy).
- `animation_controllers/` state machines and keyframe events (`sound_effects`,
  `particle_effects`, `timeline`).
- Bedrock `poly_mesh` import and new PBR G-buffer formats.
- Any game-specific vehicle, weapon, or gameplay logic in `mcrs`.

## Objections

These objections come from an independent review pass against commit `7d28aa00ce`.

1. **Moving `entity_model` drags `bytemuck` and GPU record layouts into `crates/data/`.**
   `crates/{base,data,rules}` have zero normal dependencies on `bytemuck` today (`mcrs_molang_gpu`
   uses it only in `[dev-dependencies]`). Option 4A adds both `bytemuck` and GPU record layouts to
   `crates/data/`; Option 4B fills `mcrs_minecraft_entity_library/src` to 15/15 entries with zero
   headroom for Track B. *It stands as Open question 2 for the maintainer.*
2. **Requiring Bedrock `locators` leaves the motivating external corpus 0 / 151 incompatible, while
   keeping `model_transforms` and `BakedGeometry.cubes` public weakens the "locators, not bones"
   boundary.**
   Answered: `mcrs_minecraft_entity_geometry` already parses `locators` and Bedrock uses them as the
   standard socket contract; migrating 151 files' named socket bones to `locators` is a one-time
   asset conversion on the external host. `model_transforms` and `cubes` remain needed for
   multi-part armor-layer raycasts, which are geometry queries rather than attachment sockets. The
   tension remains noted for #1403.
3. **Unifying entity packs through `PackLayers` hits a layer wall and a missing `read_directory`
   merge.**
   Answered: `PackLayers` (`Layer::Engine`) cannot be depended on by `ResourceSet` (`Layer::Render`),
   so layering must be assembled in `crates/app/` behind `AssetSourceId::Default`, and `read_directory`
   / `is_directory` merging must land before `ResourceSet::load` can discover files added only in
   overlays (building on #1300). `PackFiles::add_file` duplicate rejection is avoided by resolving
   overrides in `ErasedAssetReader` before building `PackFiles`.
4. **Track A.1 and §3 rely on mutable dirty-variable writes and `InputRecord` headroom that do not
   exist yet.**
   Answered: `docs/molang.md` / `docs/entity-render.md` doc drift (16 slots / 96 B vs actual
   `INPUT_VALUES = 32` / 160 B) and the missing mutable/dirty `Variables` API are now explicitly
   tracked in §3 and Step 1/2. Render-controller-only variables are raised as Open question 4.
5. **Deferring the `EntityPack` / `mcrs_minecraft_render_controller` split leaves the headless server
   witness incomplete.**
   Answered: Open question 3 recommends a small CPU-only pack loader in
   `mcrs_minecraft_entity_animation` so servers load `.entity.json`, `.geo.json`, and
   `.animation.json` without `mcrs_minecraft_render_controller`.
6. **Track B's early calculations cover only single-layer `Full`-path geometry and omit
   `Compatibility`, `Minimal`, and WebGL2 `SKIN_SLOTS` pressure.**
   It stands as a constraint on Step 3: no Track B layout or cap change merges until measurements
   cover multi-layer definitions, explicit-face `cutout` inflation, `SKIN_SLOTS = 256` on WebGL2,
   and all three paths (`Full`, `Compatibility`, `Minimal`).
7. **Silent truncation under `MAX_DEFINITIONS = 16` / `MAX_ARRAYS = 8` can hide broken custom packs.**
   It stands as work for §2 and §6: define explicit missing/truncated diagnostics and avoid
   silently substituting another model.

## References

- Issue #1403 (acceptance as RFD 66 and the seven review points).
- RFD 1 (`docs/rfd/0001-requests-for-discussion.md`).
- RFD 51 (`docs/rfd/0051-crate-boundaries.md`).
- `docs/molang.md` (§5.1 variable layout, §10.1–10.2 GPU channels and pose inputs).
- `docs/entity-render.md` (§4.5 input record, §5.5 shading, §6 execution paths, §10 deferred extra
  views, §11 rejected choices).
- `docs/entity-render-budget.md` (§1–2 shapes, bytes and tier model).
- Issues #1109, #1234, #1296, #1300.
