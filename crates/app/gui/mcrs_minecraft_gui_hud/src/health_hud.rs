use bevy::math::IVec2;
use bevy::prelude::*;
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_client_player::{FoodLevel, HardcoreMode, LocalPlayerTick};
use mcrs_minecraft_client_session::LocalPlayer;
use mcrs_minecraft_client_world::GuiTick;
use mcrs_minecraft_engine_damage::{DamageSet, Health, HurtTimers, player_max_health};
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_entity_visual::SyncedData;
use mcrs_minecraft_game_mode::PlayerGameMode;
use mcrs_minecraft_gui_atlas::{StitchRequest, StitchRequests};
use mcrs_minecraft_mob_effect::ActiveEffects;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;

use mcrs_minecraft_gui_scene::GuiBand;
use mcrs_minecraft_gui_scene::GuiLayer;
use mcrs_minecraft_gui_scene::GuiPhase;
use mcrs_minecraft_gui_scene::GuiSize;
use mcrs_minecraft_gui_scene::QuadSink;
use mcrs_minecraft_gui_scene::gui_clock;
use mcrs_minecraft_gui_scene::layer_stale;
use mcrs_minecraft_gui_scene::sprite;
use mcrs_minecraft_gui_slots::redraws_on;

use crate::hud_visibility::{HudVisibility, has_survival_hud, hud_blocked};
use mcrs_minecraft_gui_screen::HidesHud;

pub(crate) const ICON: IVec2 = IVec2::splat(9);
const HALF_HOTBAR_WIDTH: i32 = 91;
const ROW_ZERO_ABOVE_BOTTOM: i32 = 39;
const ICON_STEP: i32 = 8;
const ICONS_PER_ROW: i32 = 10;
const HEALTH_PER_ROW: f32 = 20.0;
const ROW_HEIGHT_BASE: i32 = 12;
const MIN_ROW_HEIGHT: i32 = 3;
const SHAKE_HEALTH: i32 = 4;
const BLINK_DECREASE_TICKS: u64 = 20;
const BLINK_INCREASE_TICKS: u64 = 10;
const BLINK_PERIOD: u64 = 3;
const OLD_HEALTH_REFRESH_MS: u64 = 1000;
const REGENERATION_PERIOD_OFFSET: f32 = 5.0;
const REGENERATION_LIFT: i32 = 2;

type FillTable = [[[[&'static str; 2]; 2]; 2]; 4];

const FILLS: FillTable = [
    [
        [
            ["hud/heart/full", "hud/heart/full_blinking"],
            ["hud/heart/half", "hud/heart/half_blinking"],
        ],
        [
            [
                "hud/heart/hardcore_full",
                "hud/heart/hardcore_full_blinking",
            ],
            [
                "hud/heart/hardcore_half",
                "hud/heart/hardcore_half_blinking",
            ],
        ],
    ],
    [
        [
            [
                "hud/heart/poisoned_full",
                "hud/heart/poisoned_full_blinking",
            ],
            [
                "hud/heart/poisoned_half",
                "hud/heart/poisoned_half_blinking",
            ],
        ],
        [
            [
                "hud/heart/poisoned_hardcore_full",
                "hud/heart/poisoned_hardcore_full_blinking",
            ],
            [
                "hud/heart/poisoned_hardcore_half",
                "hud/heart/poisoned_hardcore_half_blinking",
            ],
        ],
    ],
    [
        [
            [
                "hud/heart/withered_full",
                "hud/heart/withered_full_blinking",
            ],
            [
                "hud/heart/withered_half",
                "hud/heart/withered_half_blinking",
            ],
        ],
        [
            [
                "hud/heart/withered_hardcore_full",
                "hud/heart/withered_hardcore_full_blinking",
            ],
            [
                "hud/heart/withered_hardcore_half",
                "hud/heart/withered_hardcore_half_blinking",
            ],
        ],
    ],
    [
        [
            ["hud/heart/frozen_full", "hud/heart/frozen_full_blinking"],
            ["hud/heart/frozen_half", "hud/heart/frozen_half_blinking"],
        ],
        [
            [
                "hud/heart/frozen_hardcore_full",
                "hud/heart/frozen_hardcore_full_blinking",
            ],
            [
                "hud/heart/frozen_hardcore_half",
                "hud/heart/frozen_hardcore_half_blinking",
            ],
        ],
    ],
];

const CONTAINERS: [[&str; 2]; 2] = [
    ["hud/heart/container", "hud/heart/container_blinking"],
    [
        "hud/heart/container_hardcore",
        "hud/heart/container_hardcore_blinking",
    ],
];

const ABSORBING: [[&str; 2]; 2] = [
    ["hud/heart/absorbing_full", "hud/heart/absorbing_half"],
    [
        "hud/heart/absorbing_hardcore_full",
        "hud/heart/absorbing_hardcore_half",
    ],
];

const FOOD: [[&str; 3]; 2] = [
    ["hud/food_empty", "hud/food_full", "hud/food_half"],
    [
        "hud/food_empty_hunger",
        "hud/food_full_hunger",
        "hud/food_half_hunger",
    ],
];

pub struct HealthHudPlugin;

impl Plugin for HealthHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BlinkEnd>()
            .init_resource::<TickedHealth>()
            .init_resource::<OldHealth>()
            .init_resource::<RefreshTime>()
            .add_message::<BlinkStarted>();
        app.world_mut().spawn(HealthLayer);
        app.world_mut()
            .get_resource_or_init::<StitchRequests>()
            .extend(heart_stitch_requests().chain(food_stitch_requests()));
        app.add_systems(
            FixedUpdate,
            tick_health_hud
                .run_if(resource_changed::<GuiTick>.and_then(health_hud_behind))
                .after(LocalPlayerTick)
                .before(DamageSet::Count)
                .before(DamageSet::PlayerTick),
        );
        app.add_systems(
            PostUpdate,
            (
                refresh_old_health
                    .run_if(
                        resource_changed::<GuiTick>
                            .and_then(on_message::<BlinkStarted>.or_else(old_health_due)),
                    )
                    .before(draw_health_hud),
                draw_health_hud
                    .run_if(
                        resource_changed::<GuiTick>
                            .and_then(hearts_animating)
                            .or_else(layer_stale::<HealthLayer>())
                            .or_else(hud_effects_changed)
                            .or_else(redraws_on::<(HidesHud,)>)
                            .or_else(resource_exists_and_changed::<HudVisibility>)
                            .or_else(resource_exists_and_changed::<BlinkEnd>)
                            .or_else(resource_exists_and_changed::<OldHealth>)
                            .or_else(
                                any_match_filter::<(
                                    With<LocalPlayer>,
                                    Or<(
                                        Changed<PlayerGameMode>,
                                        Changed<Health>,
                                        Changed<FoodLevel>,
                                        Changed<Attributes>,
                                        Changed<HardcoreMode>,
                                    )>,
                                )>,
                            )
                            .or_else(any_component_removed::<LocalPlayer>)
                            .or_else(any_component_removed::<PlayerGameMode>)
                            .or_else(any_component_removed::<Health>)
                            .or_else(any_component_removed::<FoodLevel>)
                            .or_else(any_component_removed::<Attributes>)
                            .or_else(any_component_removed::<HardcoreMode>),
                    )
                    .in_set(GuiPhase::Draw),
            ),
        );
    }
}

#[derive(Component, Default)]
#[require(GuiLayer = GuiLayer::new(GuiBand::Hud, 0), LastDraw)]
pub struct HealthLayer;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LastDraw {
    motion: Motion,
    effects: HudEffects,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct HudEffects {
    kind: HeartKind,
    regeneration: Regeneration,
    food: FoodKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Motion {
    #[default]
    Still,
    Moving,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BlinkEnd(u64);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TickedHealth(i32);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OldHealth(i32);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RefreshTime {
    at_ms: u64,
}

#[derive(Message, Clone, Copy, Debug)]
struct BlinkStarted;

fn blink_length(health: i32, ticked_health: i32, hurt_cooldown: u8) -> Option<u64> {
    if hurt_cooldown == 0 {
        return None;
    }
    match health.cmp(&ticked_health) {
        core::cmp::Ordering::Less => Some(BLINK_DECREASE_TICKS),
        core::cmp::Ordering::Greater => Some(BLINK_INCREASE_TICKS),
        core::cmp::Ordering::Equal => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum HeartKind {
    #[default]
    Normal,
    Poisoned,
    Withered,
    Frozen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeartShape {
    Full,
    Half,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum BlinkForm {
    #[default]
    Plain,
    Blinking,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Regeneration {
    #[default]
    Off,
    On,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FoodKind {
    #[default]
    Normal,
    Hunger,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hearts {
    health: f32,
    max_health: f32,
    absorption: f32,
    old_health: i32,
    hardcore: HardcoreMode,
    kind: HeartKind,
    regeneration: Regeneration,
    blinking: BlinkForm,
    tick: u64,
}

fn of_kind(
    [normal, poisoned, withered, frozen]: FillTable,
    kind: HeartKind,
) -> [[[&'static str; 2]; 2]; 2] {
    match kind {
        HeartKind::Normal => normal,
        HeartKind::Poisoned => poisoned,
        HeartKind::Withered => withered,
        HeartKind::Frozen => frozen,
    }
}

fn of_hardcore<T>([off, on]: [T; 2], hardcore: HardcoreMode) -> T {
    match hardcore {
        HardcoreMode::Off => off,
        HardcoreMode::On => on,
    }
}

fn of_shape<T>([full, half]: [T; 2], shape: HeartShape) -> T {
    match shape {
        HeartShape::Full => full,
        HeartShape::Half => half,
    }
}

fn of_form([plain, blinking]: [&'static str; 2], form: BlinkForm) -> &'static str {
    match form {
        BlinkForm::Plain => plain,
        BlinkForm::Blinking => blinking,
    }
}

fn fill_sprite(
    kind: HeartKind,
    hardcore: HardcoreMode,
    shape: HeartShape,
    form: BlinkForm,
) -> &'static str {
    of_form(
        of_shape(of_hardcore(of_kind(FILLS, kind), hardcore), shape),
        form,
    )
}

fn container_sprite(hardcore: HardcoreMode, form: BlinkForm) -> &'static str {
    of_form(of_hardcore(CONTAINERS, hardcore), form)
}

fn absorbing_sprite(hardcore: HardcoreMode, shape: HeartShape) -> &'static str {
    of_shape(of_hardcore(ABSORBING, hardcore), shape)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeartSprites {
    container: &'static str,
    fill: [&'static str; 2],
    blink: [&'static str; 2],
    absorbing: [&'static str; 2],
}

const SHAPES: [HeartShape; 2] = [HeartShape::Full, HeartShape::Half];

fn heart_sprites(hearts: &Hearts) -> HeartSprites {
    let hardcore = hearts.hardcore;
    let fill = |form| SHAPES.map(|shape| fill_sprite(hearts.kind, hardcore, shape, form));
    let absorbing = if hearts.kind == HeartKind::Withered {
        fill(BlinkForm::Plain)
    } else {
        SHAPES.map(|shape| absorbing_sprite(hardcore, shape))
    };
    HeartSprites {
        container: container_sprite(hardcore, hearts.blinking),
        fill: fill(BlinkForm::Plain),
        blink: fill(BlinkForm::Blinking),
        absorbing,
    }
}

fn heart_stitch_requests() -> impl Iterator<Item = StitchRequest> {
    FILLS
        .into_iter()
        .flatten()
        .flatten()
        .flatten()
        .chain(CONTAINERS.into_iter().flatten())
        .chain(ABSORBING.into_iter().flatten())
        .map(|region| StitchRequest::Sprite { region })
}

fn food_stitch_requests() -> impl Iterator<Item = StitchRequest> {
    FOOD.into_iter()
        .flatten()
        .map(|region| StitchRequest::Sprite { region })
}

fn has_effect(effects: Option<&ActiveEffects>, kind: MobEffect) -> bool {
    effects.is_some_and(|effects| effects.get(kind).is_some())
}

fn hud_effects(synced: Option<&SyncedData>, effects: Option<&ActiveEffects>) -> HudEffects {
    let kind = if has_effect(effects, MobEffect::Poison) {
        HeartKind::Poisoned
    } else if has_effect(effects, MobEffect::Wither) {
        HeartKind::Withered
    } else if synced.is_some_and(SyncedData::is_fully_frozen) {
        HeartKind::Frozen
    } else {
        HeartKind::Normal
    };
    let regeneration = if has_effect(effects, MobEffect::Regeneration) {
        Regeneration::On
    } else {
        Regeneration::Off
    };
    let food = if has_effect(effects, MobEffect::Hunger) {
        FoodKind::Hunger
    } else {
        FoodKind::Normal
    };
    HudEffects {
        kind,
        regeneration,
        food,
    }
}

const fn shape_for(points: i32, total: i32) -> HeartShape {
    if points + 1 == total {
        HeartShape::Half
    } else {
        HeartShape::Full
    }
}

const fn blink_phase(tick: u64, blink_end: u64) -> BlinkForm {
    if blink_end > tick && ((blink_end - tick) / BLINK_PERIOD) % 2 == 1 {
        BlinkForm::Blinking
    } else {
        BlinkForm::Plain
    }
}

fn health_hud_behind(player: Query<&Health, With<LocalPlayer>>, ticked: Res<TickedHealth>) -> bool {
    player
        .single()
        .is_ok_and(|health| ceil_health(health.state().health) != ticked.0)
}

fn tick_health_hud(
    player: Query<(&Health, &HurtTimers), With<LocalPlayer>>,
    ticks: Res<GuiTick>,
    mut blink_end: ResMut<BlinkEnd>,
    mut ticked: ResMut<TickedHealth>,
    mut started: MessageWriter<BlinkStarted>,
) {
    let Ok((health, timers)) = player.single() else {
        return;
    };
    let health = ceil_health(health.state().health);
    let Some(length) = blink_length(health, ticked.0, timers.state().damage_cooldown) else {
        ticked.set_if_neq(TickedHealth(health));
        return;
    };
    started.write(BlinkStarted);
    blink_end.set_if_neq(BlinkEnd(ticks.0.saturating_add(length)));
    ticked.set_if_neq(TickedHealth(health));
}

fn hud_effects_changed(
    player: Query<(Option<&SyncedData>, Option<&ActiveEffects>), With<LocalPlayer>>,
    drawn: Query<&LastDraw, With<HealthLayer>>,
) -> bool {
    player.single().is_ok_and(|(synced, effects)| {
        let effects = hud_effects(synced, effects);
        drawn.iter().any(|last| last.effects != effects)
    })
}

fn old_health_due(time: Res<Time<Real>>, refresh: Res<RefreshTime>) -> bool {
    gui_clock(&time).saturating_sub(refresh.at_ms) > OLD_HEALTH_REFRESH_MS
}

fn refresh_old_health(
    mut started: MessageReader<BlinkStarted>,
    time: Res<Time<Real>>,
    ticked: Res<TickedHealth>,
    mut old: ResMut<OldHealth>,
    mut refresh: ResMut<RefreshTime>,
) {
    let now_ms = gui_clock(&time);
    let mut at_ms = refresh.at_ms;
    if !started.is_empty() {
        started.clear();
        at_ms = now_ms;
    }
    if now_ms.saturating_sub(at_ms) > OLD_HEALTH_REFRESH_MS {
        old.set_if_neq(OldHealth(ticked.0));
        at_ms = now_ms;
    }
    refresh.set_if_neq(RefreshTime { at_ms });
}

fn draw_health_hud(
    player: Query<
        (
            &PlayerGameMode,
            &Health,
            &FoodLevel,
            Option<&Attributes>,
            Option<&HardcoreMode>,
            Option<&SyncedData>,
            Option<&ActiveEffects>,
        ),
        With<LocalPlayer>,
    >,
    hides_hud: Query<(), With<HidesHud>>,
    hud: Option<Res<HudVisibility>>,
    blink_end: Res<BlinkEnd>,
    old: Res<OldHealth>,
    ticks: Res<GuiTick>,
    size: Res<GuiSize>,
    layer: Single<(&mut GuiLayer, &mut LastDraw), With<HealthLayer>>,
) {
    let (mut layer, mut last) = layer.into_inner();
    let mut out = layer.redraw();
    let Ok((mode, health, food, attributes, hardcore, synced, active_effects)) = player.single()
    else {
        last.set_if_neq(LastDraw::default());
        return;
    };
    let effects = hud_effects(synced, active_effects);
    if !has_survival_hud(mode.0) || hud_blocked(hud.as_deref(), &hides_hud) {
        last.set_if_neq(LastDraw {
            motion: Motion::Still,
            effects,
        });
        return;
    }
    let state = health.state();
    let hearts = Hearts {
        health: state.health,
        max_health: player_max_health(attributes),
        absorption: state.absorption,
        old_health: old.0,
        hardcore: hardcore.copied().unwrap_or_default(),
        kind: effects.kind,
        regeneration: effects.regeneration,
        blinking: blink_phase(ticks.0, blink_end.0),
        tick: ticks.0,
    };
    let sprites = heart_sprites(&hearts);
    push_hearts(hearts, sprites, *size, &mut out);
    push_food_bar(*food, effects.food, ticks.0, *size, &mut out);
    last.set_if_neq(LastDraw {
        motion: motion_of(&hearts, *food),
        effects,
    });
}

fn motion_of(hearts: &Hearts, food: FoodLevel) -> Motion {
    if hearts.blinking == BlinkForm::Blinking
        || hearts.regeneration == Regeneration::On
        || shakes(
            ceil_health(hearts.health),
            ceil_absorption(hearts.absorption),
        )
        || food_shakes(food, hearts.tick)
    {
        Motion::Moving
    } else {
        Motion::Still
    }
}

fn push_hearts(hearts: Hearts, sprites: HeartSprites, size: GuiSize, quads: &mut impl QuadSink) {
    let limit = max_health_limit();
    let health = ceil_health(hearts.health);
    let absorption = ceil_absorption(hearts.absorption);
    let old_health = hearts.old_health.max(0);
    let health_limit = hearts
        .max_health
        .clamp(0.0, limit)
        .max(old_health as f32)
        .max(health as f32);
    let health_hearts = (health_limit / 2.0).ceil() as i32;
    let absorption_hearts = (absorption as f32 / 2.0).ceil() as i32;
    let total_hearts = health_hearts.saturating_add(absorption_hearts);
    let rows = ((health_limit + absorption as f32) / HEALTH_PER_ROW).ceil() as i32;
    let row_height = (ROW_HEIGHT_BASE - rows).max(MIN_ROW_HEIGHT);
    let is_shaking = shakes(health, absorption);
    let wave = (hearts.regeneration == Regeneration::On)
        .then(|| {
            let period = (health_limit + REGENERATION_PERIOD_OFFSET).ceil() as u64;
            i32::try_from(hearts.tick % period).ok()
        })
        .flatten()
        .filter(|&k| k < health_hearts);
    let left = (size.width >> 1) - HALF_HOTBAR_WIDTH;
    let bottom = size.height - ROW_ZERO_ABOVE_BOTTOM;
    for index in (0..total_hearts).rev() {
        let shake = if is_shaking {
            shake(hearts.tick, index)
        } else {
            0
        };
        let lift = if wave == Some(index) {
            REGENERATION_LIFT
        } else {
            0
        };
        let at = IVec2::new(
            left + ICON_STEP * (index % ICONS_PER_ROW),
            bottom - row_height * (index / ICONS_PER_ROW) + shake - lift,
        );
        quads.push(sprite(at, ICON, sprites.container));
        if index >= health_hearts {
            let absorbed_points = 2 * (index - health_hearts);
            if absorbed_points < absorption {
                let shape = shape_for(absorbed_points, absorption);
                quads.push(sprite(at, ICON, of_shape(sprites.absorbing, shape)));
            }
        }
        let points = 2 * index;
        if hearts.blinking == BlinkForm::Blinking && points < old_health {
            let shape = shape_for(points, old_health);
            quads.push(sprite(at, ICON, of_shape(sprites.blink, shape)));
        }
        if points < health {
            let shape = shape_for(points, health);
            quads.push(sprite(at, ICON, of_shape(sprites.fill, shape)));
        }
    }
}

pub(crate) const fn food_column(size: GuiSize, index: i32) -> i32 {
    (size.width >> 1) + HALF_HOTBAR_WIDTH - ICON.x - ICON_STEP * index
}

fn push_food_bar(
    food: FoodLevel,
    kind: FoodKind,
    tick: u64,
    size: GuiSize,
    quads: &mut impl QuadSink,
) {
    let [empty, full, half] = match kind {
        FoodKind::Normal => FOOD[0],
        FoodKind::Hunger => FOOD[1],
    };
    let top = size.height - ROW_ZERO_ABOVE_BOTTOM;
    let shaking = food_shakes(food, tick);
    for index in 0..ICONS_PER_ROW {
        let offset = if shaking { food_shake(tick, index) } else { 0 };
        let at = IVec2::new(food_column(size, index), top + offset);
        quads.push(sprite(at, ICON, empty));
        let points = 2 * index + 1;
        if points < food.food {
            quads.push(sprite(at, ICON, full));
        } else if points == food.food {
            quads.push(sprite(at, ICON, half));
        }
    }
}

fn max_health_limit() -> f32 {
    Attribute::MaxHealth.definition().range.max as f32
}

fn max_absorption_limit() -> f32 {
    Attribute::MaxAbsorption.definition().range.max as f32
}

fn ceil_health(health: f32) -> i32 {
    health.ceil().clamp(0.0, max_health_limit()) as i32
}

fn ceil_absorption(absorption: f32) -> i32 {
    absorption.ceil().clamp(0.0, max_absorption_limit()) as i32
}

fn shakes(health: i32, absorption: i32) -> bool {
    health.saturating_add(absorption) <= SHAKE_HEALTH
}

fn food_shakes(food: FoodLevel, tick: u64) -> bool {
    let period = (3 * u64::from(food.food.max(0).cast_unsigned())).saturating_add(1);
    food.saturation <= 0.0 && tick.is_multiple_of(period)
}

fn hearts_animating(
    players: Query<(&Health, &FoodLevel, Option<&ActiveEffects>), With<LocalPlayer>>,
    drawn: Query<&LastDraw, With<HealthLayer>>,
    blink_end: Res<BlinkEnd>,
    ticks: Res<GuiTick>,
) -> bool {
    let tick = ticks.0;
    drawn.iter().any(|last| last.motion == Motion::Moving)
        || blink_end.0 > tick
        || players.iter().any(|(health, food, effects)| {
            let state = health.state();
            shakes(ceil_health(state.health), ceil_absorption(state.absorption))
                || food_shakes(*food, tick)
                || has_effect(effects, MobEffect::Regeneration)
        })
}

fn hash_icon(tick: u64, index: i32) -> u32 {
    let mut mixed =
        (tick as u32).wrapping_mul(0x9E37_79B9) ^ index.cast_unsigned().wrapping_mul(0x85EB_CA6B);
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x7FEB_352D);
    mixed ^= mixed >> 15;
    mixed
}

pub(crate) fn shake(tick: u64, index: i32) -> i32 {
    i32::from(hash_icon(tick, index) & 1 == 1)
}

fn food_shake(tick: u64, icon: i32) -> i32 {
    (hash_icon(tick, icon) % 3) as i32 - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::time::Duration;
    use mcrs_minecraft_engine_damage::{
        HealthRequest, HealthRequestPlugin, InitialHealth, spawn_health,
    };
    use mcrs_minecraft_game_mode::GameMode;
    use mcrs_minecraft_gui_fixtures::gui_test_app::layer_quads;
    use mcrs_minecraft_gui_scene::GuiQuad;

    #[derive(Clone, Copy)]
    enum Bar {
        Hearts(Hearts),
        Food(FoodLevel, FoodKind, u64),
    }

    struct Case {
        bar: Bar,
        width: i32,
        height: i32,
        count: usize,
        first: &'static [(i32, i32, &'static str)],
    }

    const fn hearts(health: f32, max_health: f32, hardcore: HardcoreMode) -> Bar {
        Bar::Hearts(Hearts {
            health,
            max_health,
            hardcore,
            ..BASE_HEARTS
        })
    }

    const fn steady_food(food: i32) -> Bar {
        Bar::Food(
            FoodLevel {
                food,
                saturation: 5.0,
            },
            FoodKind::Normal,
            0,
        )
    }

    fn draw_bar(bar: Bar, width: i32, height: i32) -> Vec<(i32, i32, &'static str)> {
        let size = GuiSize {
            width,
            height,
            scale: 1,
            framebuffer: UVec2::new(width.unsigned_abs(), height.unsigned_abs()),
        };
        let mut quads = Vec::new();
        match bar {
            Bar::Hearts(hearts) => {
                push_hearts(hearts, heart_sprites(&hearts), size, &mut quads);
            }
            Bar::Food(food, kind, tick) => push_food_bar(food, kind, tick, size, &mut quads),
        }
        quads
            .iter()
            .filter_map(|quad| match *quad {
                GuiQuad::Sprite { rect, region, .. } if rect.size() == ICON => {
                    Some((rect.min.x, rect.min.y, region))
                }
                _ => None,
            })
            .collect()
    }

    const BASE_HEARTS: Hearts = Hearts {
        health: 0.0,
        max_health: 20.0,
        absorption: 0.0,
        old_health: 0,
        hardcore: HardcoreMode::Off,
        kind: HeartKind::Normal,
        regeneration: Regeneration::Off,
        blinking: BlinkForm::Plain,
        tick: 0,
    };

    const FULL_FOOD: FoodLevel = FoodLevel {
        food: 20,
        saturation: 5.0,
    };

    fn hud_app<M>(
        plugins: impl bevy::app::Plugins<M>,
        initial: InitialHealth,
        food: FoodLevel,
    ) -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<GuiTick>()
            .insert_resource(GuiSize::of(UVec2::new(480, 270), 1))
            .add_plugins(plugins);
        if !app.is_plugin_added::<HealthRequestPlugin>() {
            app.add_plugins(HealthRequestPlugin);
        }
        app.add_plugins(HealthHudPlugin);
        let player = app
            .world_mut()
            .spawn((LocalPlayer, PlayerGameMode(GameMode::Survival), food))
            .id();
        let world = app.world_mut();
        spawn_health(world.commands().entity(player), initial);
        world.flush();
        (app, player)
    }

    fn ys_of(app: &mut App, region: &str) -> Vec<i32> {
        layer_quads::<HealthLayer>(app)
            .iter()
            .filter_map(|q| match q {
                GuiQuad::Sprite {
                    rect, region: r, ..
                } if *r == region => Some(rect.min.y),
                _ => None,
            })
            .collect()
    }

    fn layer_changed(app: &mut App) -> bevy::ecs::change_detection::Tick {
        app.world_mut()
            .query_filtered::<Ref<GuiLayer>, With<HealthLayer>>()
            .single(app.world())
            .unwrap()
            .last_changed()
    }

    const CASES: [Case; 10] = [
        Case {
            bar: hearts(6.5, 8.0, HardcoreMode::Off),
            width: 480,
            height: 270,
            count: 8,
            first: &[
                (173, 231, "hud/heart/container"),
                (173, 231, "hud/heart/half"),
                (165, 231, "hud/heart/container"),
                (165, 231, "hud/heart/full"),
                (157, 231, "hud/heart/container"),
                (157, 231, "hud/heart/full"),
                (149, 231, "hud/heart/container"),
                (149, 231, "hud/heart/full"),
            ],
        },
        Case {
            bar: hearts(5.0, 7.0, HardcoreMode::On),
            width: 479,
            height: 260,
            count: 7,
            first: &[
                (172, 221, "hud/heart/container_hardcore"),
                (164, 221, "hud/heart/container_hardcore"),
                (164, 221, "hud/heart/hardcore_half"),
                (156, 221, "hud/heart/container_hardcore"),
                (156, 221, "hud/heart/hardcore_full"),
                (148, 221, "hud/heart/container_hardcore"),
                (148, 221, "hud/heart/hardcore_full"),
            ],
        },
        Case {
            bar: hearts(22.0, 22.0, HardcoreMode::Off),
            width: 480,
            height: 270,
            count: 22,
            first: &[
                (149, 221, "hud/heart/container"),
                (149, 221, "hud/heart/full"),
                (221, 231, "hud/heart/container"),
                (221, 231, "hud/heart/full"),
            ],
        },
        Case {
            bar: hearts(21.5, 2.0, HardcoreMode::Off),
            width: 480,
            height: 270,
            count: 22,
            first: &[
                (149, 221, "hud/heart/container"),
                (149, 221, "hud/heart/full"),
            ],
        },
        Case {
            bar: hearts(200.0, 200.0, HardcoreMode::Off),
            width: 480,
            height: 270,
            count: 200,
            first: &[
                (221, 204, "hud/heart/container"),
                (221, 204, "hud/heart/full"),
            ],
        },
        Case {
            bar: steady_food(7),
            width: 480,
            height: 270,
            count: 14,
            first: &[
                (322, 231, "hud/food_empty"),
                (322, 231, "hud/food_full"),
                (314, 231, "hud/food_empty"),
                (314, 231, "hud/food_full"),
                (306, 231, "hud/food_empty"),
                (306, 231, "hud/food_full"),
                (298, 231, "hud/food_empty"),
                (298, 231, "hud/food_half"),
                (290, 231, "hud/food_empty"),
            ],
        },
        Case {
            bar: steady_food(0),
            width: 481,
            height: 270,
            count: 10,
            first: &[(322, 231, "hud/food_empty"), (314, 231, "hud/food_empty")],
        },
        Case {
            bar: Bar::Hearts(Hearts {
                health: 3.0,
                max_health: 4.0,
                absorption: 2.0,
                old_health: 4,
                kind: HeartKind::Poisoned,
                blinking: BlinkForm::Blinking,
                ..BASE_HEARTS
            }),
            width: 480,
            height: 270,
            count: 8,
            first: &[
                (165, 231, "hud/heart/container_blinking"),
                (165, 231, "hud/heart/absorbing_full"),
                (157, 231, "hud/heart/container_blinking"),
                (157, 231, "hud/heart/poisoned_full_blinking"),
                (157, 231, "hud/heart/poisoned_half"),
                (149, 231, "hud/heart/container_blinking"),
                (149, 231, "hud/heart/poisoned_full_blinking"),
                (149, 231, "hud/heart/poisoned_full"),
            ],
        },
        Case {
            bar: Bar::Hearts(Hearts {
                health: 3.0,
                max_health: 4.0,
                absorption: 2.0,
                old_health: 4,
                hardcore: HardcoreMode::On,
                kind: HeartKind::Withered,
                blinking: BlinkForm::Blinking,
                ..BASE_HEARTS
            }),
            width: 480,
            height: 270,
            count: 8,
            first: &[
                (165, 231, "hud/heart/container_hardcore_blinking"),
                (165, 231, "hud/heart/withered_hardcore_full"),
                (157, 231, "hud/heart/container_hardcore_blinking"),
                (157, 231, "hud/heart/withered_hardcore_full_blinking"),
                (157, 231, "hud/heart/withered_hardcore_half"),
                (149, 231, "hud/heart/container_hardcore_blinking"),
                (149, 231, "hud/heart/withered_hardcore_full_blinking"),
                (149, 231, "hud/heart/withered_hardcore_full"),
            ],
        },
        Case {
            bar: Bar::Food(
                FoodLevel {
                    food: 7,
                    saturation: 5.0,
                },
                FoodKind::Hunger,
                0,
            ),
            width: 480,
            height: 270,
            count: 14,
            first: &[
                (322, 231, "hud/food_empty_hunger"),
                (322, 231, "hud/food_full_hunger"),
                (314, 231, "hud/food_empty_hunger"),
                (314, 231, "hud/food_full_hunger"),
                (306, 231, "hud/food_empty_hunger"),
                (306, 231, "hud/food_full_hunger"),
                (298, 231, "hud/food_empty_hunger"),
                (298, 231, "hud/food_half_hunger"),
                (290, 231, "hud/food_empty_hunger"),
                (282, 231, "hud/food_empty_hunger"),
                (274, 231, "hud/food_empty_hunger"),
                (266, 231, "hud/food_empty_hunger"),
                (258, 231, "hud/food_empty_hunger"),
                (250, 231, "hud/food_empty_hunger"),
            ],
        },
    ];

    #[test]
    fn hearts_and_food_follow_the_layout() {
        for (number, case) in CASES.iter().enumerate() {
            let drawn = draw_bar(case.bar, case.width, case.height);
            assert_eq!(drawn.len(), case.count, "case {number}");
            assert_eq!(
                drawn.get(..case.first.len()),
                Some(case.first),
                "case {number}"
            );
        }
    }

    #[test]
    fn chh_cnt_001_002_and_chh_src_003_absorption_and_row_compression() {
        let cases = [
            (20.0, 4.0, 157, 221, 12, "hud/heart/absorbing_full"),
            (19.0, 1.0, 149, 220, 11, "hud/heart/absorbing_half"),
            (20.0, 20.0, 221, 221, 20, "hud/heart/absorbing_full"),
            (160.0, 20.0, 221, 207, 90, "hud/heart/absorbing_full"),
        ];
        for (max_health, absorption, expected_x, expected_y, expected_hearts, top_sprite) in cases {
            let drawn = draw_bar(
                Bar::Hearts(Hearts {
                    health: max_health,
                    max_health,
                    absorption,
                    ..BASE_HEARTS
                }),
                480,
                270,
            );
            assert_eq!(drawn.len(), expected_hearts as usize * 2);
            assert_eq!(drawn[0], (expected_x, expected_y, "hud/heart/container"));
            assert_eq!(drawn[1], (expected_x, expected_y, top_sprite));
        }
    }

    #[test]
    fn chh_spr_001_002_hardcore_frozen_and_absorption_fill_variants() {
        let cases = [
            (
                HeartKind::Normal,
                HardcoreMode::Off,
                BlinkForm::Plain,
                &[
                    "hud/heart/container",
                    "hud/heart/absorbing_full",
                    "hud/heart/container",
                    "hud/heart/half",
                ][..],
            ),
            (
                HeartKind::Frozen,
                HardcoreMode::On,
                BlinkForm::Blinking,
                &[
                    "hud/heart/container_hardcore_blinking",
                    "hud/heart/absorbing_hardcore_full",
                    "hud/heart/container_hardcore_blinking",
                    "hud/heart/frozen_hardcore_full_blinking",
                    "hud/heart/frozen_hardcore_half",
                ][..],
            ),
        ];
        for (kind, hardcore, blinking, expected) in cases {
            let drawn = draw_bar(
                Bar::Hearts(Hearts {
                    health: 1.0,
                    max_health: 2.0,
                    absorption: 2.0,
                    old_health: 2,
                    hardcore,
                    kind,
                    regeneration: Regeneration::Off,
                    blinking,
                    tick: 0,
                }),
                480,
                270,
            );
            let names: Vec<_> = drawn.iter().map(|q| q.2).collect();
            assert_eq!(names, expected, "{kind:?} {hardcore:?} {blinking:?}");
        }
    }

    #[test]
    fn chh_blk_002_003_and_chh_draw_001_002_blink_phases_and_layers() {
        for (health, ticked_health, hurt_cooldown, want) in [
            (13, 20, 20, Some(20)),
            (16, 13, 10, Some(10)),
            (13, 13, 19, None),
            (12, 20, 0, None),
        ] {
            assert_eq!(blink_length(health, ticked_health, hurt_cooldown), want);
        }
        let flashes = |len: u64| -> Vec<u64> {
            (1..=len)
                .filter(|q| blink_phase(len - q, len) == BlinkForm::Blinking)
                .collect()
        };
        assert_eq!(flashes(20), vec![3, 4, 5, 9, 10, 11, 15, 16, 17]);
        assert_eq!(flashes(10), vec![3, 4, 5, 9, 10]);
        let drawn = draw_bar(
            Bar::Hearts(Hearts {
                health: 13.0,
                old_health: 20,
                blinking: BlinkForm::Blinking,
                tick: 5,
                ..BASE_HEARTS
            }),
            480,
            270,
        );
        assert_eq!(
            &drawn[0..9],
            &[
                (221, 231, "hud/heart/container_blinking"),
                (221, 231, "hud/heart/full_blinking"),
                (213, 231, "hud/heart/container_blinking"),
                (213, 231, "hud/heart/full_blinking"),
                (205, 231, "hud/heart/container_blinking"),
                (205, 231, "hud/heart/full_blinking"),
                (197, 231, "hud/heart/container_blinking"),
                (197, 231, "hud/heart/full_blinking"),
                (197, 231, "hud/heart/half"),
            ]
        );
    }

    #[test]
    fn chh_food_003_food_bar_shakes_when_saturation_is_empty() {
        let full_sat = FoodLevel {
            food: 0,
            saturation: 1.0,
        };
        let empty = FoodLevel {
            food: 0,
            saturation: 0.0,
        };
        let full = FoodLevel {
            food: 20,
            saturation: 0.0,
        };
        assert!(!food_shakes(full_sat, 0));
        assert!((0..4).all(|tick| food_shakes(empty, tick)));
        assert_eq!(
            [0, 1, 60, 61].map(|tick| food_shakes(full, tick)),
            [true, false, false, true]
        );
        let steady = draw_bar(Bar::Food(full, FoodKind::Normal, 1), 480, 270);
        assert!(steady.iter().all(|q| q.1 == 231));
        let shaking = draw_bar(Bar::Food(empty, FoodKind::Normal, 0), 480, 270);
        assert!(shaking.iter().all(|q| (230..=232).contains(&q.1)));
        assert!(shaking.iter().any(|q| q.1 != 231));

        let (mut app, _) = hud_app((), InitialHealth::new(20.0), full);
        for tick in 2..20 {
            app.world_mut().resource_mut::<GuiTick>().0 = tick;
            app.world_mut().run_schedule(PostUpdate);
        }
        for (tick, shaking, name) in [
            (20, false, "a steady tick"),
            (61, true, "a shake tick"),
            (63, false, "a frame of two ticks after a shake tick"),
            (64, false, "a steady tick"),
        ] {
            app.world_mut().resource_mut::<GuiTick>().0 = tick;
            app.world_mut().run_schedule(PostUpdate);
            assert_eq!(
                ys_of(&mut app, "hud/food_empty").iter().any(|&y| y != 231),
                shaking,
                "{name}"
            );
        }
    }

    const HUNGRY: FoodLevel = FoodLevel {
        food: 20,
        saturation: 0.0,
    };

    #[test]
    fn chh_mov_001_and_chh_food_003_hearts_animating_follows_the_tick() {
        use Motion::{Moving, Still};
        let rows = [
            (20.0, 0.0, FULL_FOOD, 0, 0, Still, false, "steady"),
            (
                2.0,
                2.0,
                FULL_FOOD,
                0,
                0,
                Still,
                true,
                "hearts at the shake threshold",
            ),
            (
                2.0,
                3.0,
                FULL_FOOD,
                0,
                0,
                Still,
                false,
                "hearts above the shake threshold",
            ),
            (20.0, 0.0, FULL_FOOD, 5, 6, Still, true, "a blink runs"),
            (20.0, 0.0, FULL_FOOD, 6, 6, Still, false, "a blink ended"),
            (
                20.0,
                0.0,
                FULL_FOOD,
                6,
                6,
                Moving,
                true,
                "the last draw blinked",
            ),
            (20.0, 0.0, HUNGRY, 61, 0, Still, true, "the food shakes"),
            (
                20.0,
                0.0,
                HUNGRY,
                63,
                0,
                Moving,
                true,
                "the last draw shook",
            ),
            (20.0, 0.0, HUNGRY, 63, 0, Still, false, "the food is steady"),
        ];
        for (health, absorption, food, tick, blink_end, drawn, expected, name) in rows {
            let (mut app, _) = hud_app(
                (),
                InitialHealth {
                    absorption,
                    ..InitialHealth::new(health)
                },
                food,
            );
            app.world_mut().resource_mut::<GuiTick>().0 = tick;
            app.world_mut().resource_mut::<BlinkEnd>().0 = blink_end;
            let layer = app
                .world_mut()
                .query_filtered::<Entity, With<HealthLayer>>()
                .single(app.world())
                .unwrap();
            app.world_mut().entity_mut(layer).insert(LastDraw {
                motion: drawn,
                effects: HudEffects::default(),
            });
            assert_eq!(
                app.world_mut().run_system_cached(hearts_animating).unwrap(),
                expected,
                "{name}"
            );
        }
    }

    #[derive(Clone, Copy)]
    enum Write {
        Set(f32),
        Received(f32),
        Cooldown(u8),
        Absorption(f32),
        Freeze(i32),
    }

    fn run_frame(app: &mut App, player: Entity, elapsed_ms: u64, ticks: u8, writes: &[Write]) {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .update_with_duration(Duration::from_millis(elapsed_ms));
        app.world_mut().run_schedule(First);
        for _ in 0..ticks {
            app.world_mut().run_schedule(bevy::app::FixedMain);
        }
        for &write in writes {
            let request = match write {
                Write::Set(health) => HealthRequest::set(player, health),
                Write::Received(health) => HealthRequest::received(player, health),
                Write::Cooldown(ticks) => HealthRequest::set_damage_cooldown(player, ticks),
                Write::Absorption(absorption) => HealthRequest::set_absorption(player, absorption),
                Write::Freeze(ticks_frozen) => {
                    app.world_mut().entity_mut(player).insert(SyncedData {
                        ticks_frozen,
                        ..SyncedData::default()
                    });
                    continue;
                }
            };
            app.world_mut().write_message(request);
        }
        app.world_mut().run_schedule(Update);
        app.world_mut().run_schedule(PostUpdate);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Seen {
        blink_end: u64,
        old_health: i32,
        hurt_cooldown: u8,
        containers: BlinkForm,
    }

    struct Frame {
        at_ms: u64,
        ticks: u8,
        writes: &'static [Write],
        want: Seen,
        name: &'static str,
    }

    const fn frame(
        at_ms: u64,
        ticks: u8,
        writes: &'static [Write],
        (blink_end, old_health, hurt_cooldown, containers): (u64, i32, u8, BlinkForm),
        name: &'static str,
    ) -> Frame {
        Frame {
            at_ms,
            ticks,
            writes,
            want: Seen {
                blink_end,
                old_health,
                hurt_cooldown,
                containers,
            },
            name,
        }
    }

    const PLAIN: BlinkForm = BlinkForm::Plain;

    const FRAMES: [Frame; 14] = [
        frame(
            500,
            1,
            &[],
            (0, 0, 0, PLAIN),
            "the old health waits for the refresh",
        ),
        frame(1001, 1, &[], (0, 20, 0, PLAIN), "the first refresh"),
        frame(2002, 1, &[], (0, 20, 0, PLAIN), "a steady refresh"),
        frame(
            2500,
            1,
            &[Write::Set(13.0)],
            (0, 20, 0, PLAIN),
            "a change with no cooldown waits for the refresh",
        ),
        frame(2600, 1, &[], (0, 20, 0, PLAIN), "the tick of the change"),
        frame(
            3003,
            1,
            &[],
            (0, 13, 0, PLAIN),
            "the refresh after the change",
        ),
        frame(
            3100,
            1,
            &[Write::Received(9.0)],
            (0, 13, 20, PLAIN),
            "a loss",
        ),
        frame(
            3200,
            2,
            &[],
            (28, 13, 18, PLAIN),
            "the blink starts in the first tick of a frame",
        ),
        frame(3300, 4, &[], (28, 13, 14, BlinkForm::Blinking), "a flash"),
        frame(3400, 1, &[], (28, 13, 13, PLAIN), "between two flashes"),
        frame(
            3500,
            1,
            &[Write::Set(8.0), Write::Cooldown(1)],
            (28, 13, 1, PLAIN),
            "a loss with one tick of cooldown",
        ),
        frame(
            3600,
            1,
            &[],
            (36, 13, 0, PLAIN),
            "the HUD reads the cooldown before the count-down",
        ),
        frame(
            4500,
            1,
            &[],
            (36, 13, 0, PLAIN),
            "the old health waits 1000 ms after the start of a blink",
        ),
        frame(
            4601,
            1,
            &[],
            (36, 8, 0, PLAIN),
            "the refresh after the blink",
        ),
    ];

    #[test]
    fn chh_blk_and_mov_the_app_blinks_on_the_shared_hurt_timer_and_shakes() {
        use mcrs_minecraft_client_player::ClientPlayerPlugin;
        use mcrs_minecraft_client_world::GuiTickPlugin;

        let (mut app, player) = hud_app(
            (ClientPlayerPlugin, GuiTickPlugin),
            InitialHealth::new(20.0),
            FULL_FOOD,
        );
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .update_with_duration(Duration::ZERO);
        let mut elapsed = 0;
        for frame in FRAMES {
            run_frame(
                &mut app,
                player,
                frame.at_ms - elapsed,
                frame.ticks,
                frame.writes,
            );
            elapsed = frame.at_ms;
            let seen = Seen {
                blink_end: app.world().resource::<BlinkEnd>().0,
                old_health: app.world().resource::<OldHealth>().0,
                hurt_cooldown: app
                    .world()
                    .get::<HurtTimers>(player)
                    .unwrap()
                    .state()
                    .damage_cooldown,
                containers: if ys_of(&mut app, "hud/heart/container_blinking").is_empty() {
                    BlinkForm::Plain
                } else {
                    BlinkForm::Blinking
                },
            };
            assert_eq!(seen, frame.want, "{}", frame.name);
        }
        run_frame(
            &mut app,
            player,
            100,
            20,
            &[Write::Set(2.0), Write::Absorption(2.0)],
        );
        assert!(
            ys_of(&mut app, "hud/heart/container")
                .iter()
                .any(|&y| y == 232 || y == 222)
        );
        run_frame(&mut app, player, 100, 1, &[Write::Absorption(3.0)]);
        assert!(
            ys_of(&mut app, "hud/heart/container")
                .iter()
                .all(|&y| y == 231 || y == 221)
        );
        for _ in 0..5 {
            run_frame(&mut app, player, 100, 0, &[]);
        }
        assert!(ys_of(&mut app, "hud/heart/frozen_full").is_empty());
        run_frame(&mut app, player, 100, 0, &[Write::Freeze(140)]);
        assert!(
            !ys_of(&mut app, "hud/heart/frozen_full").is_empty(),
            "a freeze between two ticks shows in the same frame"
        );
    }

    fn effects_with(
        entries: &[(MobEffect, mcrs_minecraft_mob_effect::EffectDuration)],
    ) -> ActiveEffects {
        use mcrs_minecraft_mob_effect::{Effect, EffectFlags};
        let mut active = ActiveEffects::default();
        for &(kind, duration) in entries {
            active.replace(Effect::new(kind, 0, duration, EffectFlags::default()));
        }
        active
    }

    struct EffectCase {
        frozen: Option<i32>,
        effects: &'static [(MobEffect, mcrs_minecraft_mob_effect::EffectDuration)],
        expected: HudEffects,
    }

    struct SpriteCase {
        kind: HeartKind,
        hardcore: HardcoreMode,
        blinking_container: &'static str,
        plain: HeartSprites,
    }

    fn eff_case(
        frozen: Option<i32>,
        effects: &'static [(MobEffect, mcrs_minecraft_mob_effect::EffectDuration)],
        expected: HudEffects,
    ) -> EffectCase {
        EffectCase {
            frozen,
            effects,
            expected,
        }
    }

    #[test]
    fn chh_src_005_and_spr_001_hud_effects_priority_and_durations() {
        use FoodKind::{Hunger as Hf, Normal as Nf};
        use HeartKind::{Frozen, Normal, Poisoned, Withered};
        use MobEffect::{Hunger, Poison, Regeneration as Regen, Wither};
        use Regeneration::{Off as Roff, On as Ron};
        use mcrs_minecraft_mob_effect::EffectDuration::{Infinite, Ticks};
        let eff = |kind, regeneration, food| HudEffects {
            kind,
            regeneration,
            food,
        };
        for case in [
            eff_case(
                Some(140),
                &[
                    (Poison, Ticks(10)),
                    (Wither, Ticks(10)),
                    (Regen, Ticks(10)),
                    (Hunger, Infinite),
                ],
                eff(Poisoned, Ron, Hf),
            ),
            eff_case(Some(140), &[(Wither, Ticks(10))], eff(Withered, Roff, Nf)),
            eff_case(Some(140), &[], eff(Frozen, Roff, Nf)),
            eff_case(Some(139), &[], eff(Normal, Roff, Nf)),
            eff_case(None, &[(Poison, Ticks(0))], eff(Poisoned, Roff, Nf)),
            eff_case(None, &[(Regen, Infinite)], eff(Normal, Ron, Nf)),
            eff_case(None, &[(Hunger, Ticks(0))], eff(Normal, Roff, Hf)),
        ] {
            let synced = case.frozen.map(|ticks_frozen| SyncedData {
                ticks_frozen,
                ..SyncedData::default()
            });
            assert_eq!(
                hud_effects(synced.as_ref(), Some(&effects_with(case.effects))),
                case.expected
            );
        }
    }

    const WITHERED: [&str; 2] = ["hud/heart/withered_full", "hud/heart/withered_half"];
    const WITHERED_HC: [&str; 2] = [
        "hud/heart/withered_hardcore_full",
        "hud/heart/withered_hardcore_half",
    ];
    const PLAIN_C: &str = "hud/heart/container";
    const BLINK_C: &str = "hud/heart/container_blinking";
    const HC_C: &str = "hud/heart/container_hardcore";
    const HC_BLINK_C: &str = "hud/heart/container_hardcore_blinking";

    const fn sprite_case(
        kind: HeartKind,
        hardcore: HardcoreMode,
        container: &'static str,
        blinking_container: &'static str,
        fill: [&'static str; 2],
        blink: [&'static str; 2],
        absorbing: [&'static str; 2],
    ) -> SpriteCase {
        SpriteCase {
            kind,
            hardcore,
            blinking_container,
            plain: HeartSprites {
                container,
                fill,
                blink,
                absorbing,
            },
        }
    }

    const SPRITE_CASES: [SpriteCase; 4] = [
        sprite_case(
            HeartKind::Poisoned,
            HardcoreMode::Off,
            PLAIN_C,
            BLINK_C,
            ["hud/heart/poisoned_full", "hud/heart/poisoned_half"],
            [
                "hud/heart/poisoned_full_blinking",
                "hud/heart/poisoned_half_blinking",
            ],
            ["hud/heart/absorbing_full", "hud/heart/absorbing_half"],
        ),
        sprite_case(
            HeartKind::Poisoned,
            HardcoreMode::On,
            HC_C,
            HC_BLINK_C,
            [
                "hud/heart/poisoned_hardcore_full",
                "hud/heart/poisoned_hardcore_half",
            ],
            [
                "hud/heart/poisoned_hardcore_full_blinking",
                "hud/heart/poisoned_hardcore_half_blinking",
            ],
            [
                "hud/heart/absorbing_hardcore_full",
                "hud/heart/absorbing_hardcore_half",
            ],
        ),
        sprite_case(
            HeartKind::Withered,
            HardcoreMode::Off,
            PLAIN_C,
            BLINK_C,
            WITHERED,
            [
                "hud/heart/withered_full_blinking",
                "hud/heart/withered_half_blinking",
            ],
            WITHERED,
        ),
        sprite_case(
            HeartKind::Withered,
            HardcoreMode::On,
            HC_C,
            HC_BLINK_C,
            WITHERED_HC,
            [
                "hud/heart/withered_hardcore_full_blinking",
                "hud/heart/withered_hardcore_half_blinking",
            ],
            WITHERED_HC,
        ),
    ];

    #[test]
    fn chh_spr_002_and_draw_001_status_heart_sprites_and_absorption() {
        for case in SPRITE_CASES {
            for (blinking, expected) in [
                (BlinkForm::Plain, case.plain),
                (
                    BlinkForm::Blinking,
                    HeartSprites {
                        container: case.blinking_container,
                        ..case.plain
                    },
                ),
            ] {
                let got = heart_sprites(&Hearts {
                    hardcore: case.hardcore,
                    kind: case.kind,
                    blinking,
                    ..BASE_HEARTS
                });
                assert_eq!(
                    got, expected,
                    "{:?} {:?} {blinking:?}",
                    case.kind, case.hardcore
                );
            }
        }
    }

    #[test]
    fn chh_mov_002_regeneration_wave_lifts_health_hearts_and_stops_when_removed() {
        use mcrs_minecraft_mob_effect::EffectDuration;
        let heart_pos = |tick, health, max_health, absorption| -> Vec<(i32, i32)> {
            draw_bar(
                Bar::Hearts(Hearts {
                    health,
                    max_health,
                    absorption,
                    regeneration: Regeneration::On,
                    tick,
                    ..BASE_HEARTS
                }),
                480,
                270,
            )
            .into_iter()
            .filter_map(|(x, y, r)| (r == "hud/heart/container").then_some((x, y)))
            .collect()
        };
        for tick in 0..=25 {
            let wave = tick % 25;
            for (pos, (x, y)) in heart_pos(tick, 20.0, 20.0, 4.0).into_iter().enumerate() {
                let index = 11 - pos;
                let base_y = if index >= 10 { 221 } else { 231 };
                let lift = if index < 10 && index as u64 == wave {
                    2
                } else {
                    0
                };
                assert_eq!(
                    (x, y),
                    (149 + 8 * (index as i32 % 10), base_y - lift),
                    "tick={tick} index={index}"
                );
            }
        }
        let (at_10, at_25, at_26) = (
            heart_pos(10, 20.0, 20.5, 0.0),
            heart_pos(25, 20.0, 20.5, 0.0),
            heart_pos(26, 20.0, 20.5, 0.0),
        );
        assert_eq!(at_10[0], (149, 219));
        assert!(at_10[1..].iter().all(|&(_, y)| y == 231));
        assert_eq!(at_25[0], (149, 221));
        assert!(at_25[1..].iter().all(|&(_, y)| y == 231));
        assert_eq!(at_26[0], (149, 221));
        assert_eq!(at_26[10], (149, 229));
        assert!(at_26[1..10].iter().all(|&(_, y)| y == 231));

        let shaken = (0..10)
            .find(|&t| shake(t, t as i32) == 1)
            .expect("shake tick in 0..10");
        assert_eq!(
            heart_pos(shaken, 2.0, 20.0, 0.0)[9 - shaken as usize].1,
            230
        );

        let (mut app, player) = hud_app((), InitialHealth::new(20.0), FULL_FOOD);
        app.world_mut().entity_mut(player).insert(effects_with(&[(
            MobEffect::Regeneration,
            EffectDuration::Ticks(20),
        )]));
        app.world_mut().run_schedule(PostUpdate);
        assert!(app.world_mut().run_system_cached(hearts_animating).unwrap());
        assert!(ys_of(&mut app, "hud/heart/container").contains(&229));

        app.world_mut().entity_mut(player).remove::<ActiveEffects>();
        assert!(app.world_mut().run_system_cached(hearts_animating).unwrap());
        app.world_mut().resource_mut::<GuiTick>().0 = 1;
        app.world_mut().run_schedule(PostUpdate);
        assert!(
            ys_of(&mut app, "hud/heart/container")
                .iter()
                .all(|&y| y == 231)
        );
        assert!(!app.world_mut().run_system_cached(hearts_animating).unwrap());
    }

    #[test]
    fn chh_food_002_and_src_005_hud_effects_transitions_and_skip_unrelated() {
        use mcrs_minecraft_mob_effect::EffectDuration;
        let (mut app, player) = hud_app((), InitialHealth::new(20.0), FULL_FOOD);
        for _ in 0..5 {
            app.world_mut().run_schedule(PostUpdate);
        }
        assert_eq!(ys_of(&mut app, "hud/heart/full").len(), 10);
        assert_eq!(ys_of(&mut app, "hud/food_full").len(), 10);
        let settled = layer_changed(&mut app);
        app.world_mut().increment_change_tick();
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(layer_changed(&mut app), settled);

        app.world_mut().increment_change_tick();
        app.world_mut().entity_mut(player).insert(effects_with(&[(
            MobEffect::Poison,
            EffectDuration::Ticks(10),
        )]));
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(ys_of(&mut app, "hud/heart/poisoned_full").len(), 10);
        assert!(ys_of(&mut app, "hud/heart/full").is_empty());

        app.world_mut().increment_change_tick();
        app.world_mut().entity_mut(player).insert(effects_with(&[(
            MobEffect::Hunger,
            EffectDuration::Ticks(0),
        )]));
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(ys_of(&mut app, "hud/heart/full").len(), 10);
        assert_eq!(ys_of(&mut app, "hud/food_empty_hunger").len(), 10);
        assert_eq!(ys_of(&mut app, "hud/food_full_hunger").len(), 10);
        assert!(ys_of(&mut app, "hud/food_empty").is_empty());

        let last_drawn = layer_changed(&mut app);
        app.world_mut().increment_change_tick();
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(layer_changed(&mut app), last_drawn);

        app.world_mut().increment_change_tick();
        app.world_mut().entity_mut(player).insert(effects_with(&[
            (MobEffect::Hunger, EffectDuration::Ticks(0)),
            (MobEffect::NightVision, EffectDuration::Ticks(200)),
        ]));
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(layer_changed(&mut app), last_drawn);

        app.world_mut().increment_change_tick();
        app.world_mut().entity_mut(player).remove::<ActiveEffects>();
        app.world_mut().run_schedule(PostUpdate);
        assert_eq!(ys_of(&mut app, "hud/heart/full").len(), 10);
        assert_eq!(ys_of(&mut app, "hud/food_full").len(), 10);
        assert!(ys_of(&mut app, "hud/heart/poisoned_full").is_empty());
        assert!(ys_of(&mut app, "hud/food_empty_hunger").is_empty());
    }
}
