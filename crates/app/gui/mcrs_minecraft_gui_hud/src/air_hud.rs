use bevy::math::IVec2;
use bevy::prelude::*;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block::eyes_in_water;
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_player::{LocalMotion, local_dimensions};
use mcrs_minecraft_client_session::LocalPlayer;
use mcrs_minecraft_client_world::GuiTick;
use mcrs_minecraft_damage::Air;
use mcrs_minecraft_engine_entity::Transform as PhysicsTransform;
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_gui_atlas::{StitchRequest, StitchRequests};
use mcrs_minecraft_gui_scene::{
    GuiBand, GuiLayer, GuiPhase, GuiSize, QuadSink, layer_stale, sprite,
};
use mcrs_minecraft_gui_screen::HidesHud;
use mcrs_minecraft_gui_slots::redraws_on;
use mcrs_minecraft_resource::ResourceLocation;
use mcrs_minecraft_volume::BlockVolume;

use crate::health_hud::{HALF_HOTBAR_WIDTH, ICON, ICON_STEP, hash_icon};
use crate::hud_visibility::{HudVisibility, hud_hidden};

const AIR_BASE_ABOVE_BOTTOM: i32 = 49;
const VEHICLE_ROW_STEP: i32 = 10;
const MAX_VEHICLE_HEARTS: i32 = 30;
const BUBBLES: i32 = 10;
const BURST_OFFSET: i32 = -2;

const SPRITE_FULL: &str = "hud/air";
const SPRITE_BURSTING: &str = "hud/air_bursting";
const SPRITE_EMPTY: &str = "hud/air_empty";
const AIR_SPRITES: [&str; 3] = [SPRITE_FULL, SPRITE_BURSTING, SPRITE_EMPTY];

pub struct AirHudPlugin;

impl Plugin for AirHudPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().spawn(AirLayer);
        app.world_mut()
            .get_resource_or_init::<StitchRequests>()
            .extend(air_stitch_requests());
        app.add_systems(
            PostUpdate,
            draw_air_hud
                .run_if(
                    resource_changed::<GuiTick>
                        .and_then(air_wobbling)
                        .or_else(layer_stale::<AirLayer>())
                        .or_else(redraws_on::<(HidesHud,)>)
                        .or_else(resource_exists_and_changed::<HudVisibility>)
                        .or_else(resource_exists_and_changed::<ColumnStore>)
                        .or_else(resource_exists_and_changed::<Blocks>)
                        .or_else(
                            any_match_filter::<(
                                With<LocalPlayer>,
                                Or<(
                                    Changed<PlayerGameMode>,
                                    Changed<Air>,
                                    Changed<PhysicsTransform>,
                                    Changed<LocalMotion>,
                                )>,
                            )>,
                        )
                        .or_else(any_component_removed::<LocalPlayer>)
                        .or_else(any_component_removed::<PlayerGameMode>)
                        .or_else(any_component_removed::<Air>)
                        .or_else(any_component_removed::<PhysicsTransform>)
                        .or_else(any_component_removed::<LocalMotion>),
                )
                .in_set(GuiPhase::Draw),
        );
    }
}

#[derive(Component, Default)]
#[require(GuiLayer = GuiLayer::new(GuiBand::Hud, 0), LastAirDraw)]
struct AirLayer;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LastAirDraw {
    wobbling: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BubbleCounts {
    full: i32,
    pop_pos: i32,
    empty: i32,
    has_burst: bool,
}

fn air_stitch_requests() -> impl Iterator<Item = StitchRequest> {
    AIR_SPRITES
        .into_iter()
        .filter_map(|path| ResourceLocation::new("minecraft", path).ok())
        .filter_map(StitchRequest::sprite)
}

fn slot(air: i32, offset: i32) -> i32 {
    let scaled = (air + offset) * BUBBLES;
    (scaled as f32 / f32::from(Air::MAX.ticks())).ceil() as i32
}

fn bubble_counts(air: Air, submerged: bool) -> BubbleCounts {
    let clamped = i32::from(air.ticks().clamp(0, Air::MAX.ticks()));
    let full = slot(clamped, BURST_OFFSET);
    let pop_pos = slot(clamped, 0);
    let delay = i32::from(clamped != 0 && submerged);
    let empty = BUBBLES - slot(clamped, delay);
    BubbleCounts {
        full,
        pop_pos,
        empty,
        has_burst: full != pop_pos,
    }
}

fn air_visible(mode: GameMode, air: Air, submerged: bool) -> bool {
    matches!(mode, GameMode::Survival | GameMode::Adventure)
        && (submerged || air.ticks() < Air::MAX.ticks())
}

fn air_row_top(height: i32, vehicle_max_health: Option<f32>) -> i32 {
    let vehicle_hearts = vehicle_max_health
        .filter(|h| h.is_finite() && *h > 0.0)
        .map_or(0, |h| {
            (((h + 0.5).floor() as i32) / 2).clamp(0, MAX_VEHICLE_HEARTS)
        });
    let rows = (vehicle_hearts + 9) / 10;
    height - AIR_BASE_ABOVE_BOTTOM - (rows - 1).max(0) * VEHICLE_ROW_STEP
}

fn wobble_offset(tick: u64, bubble: i32, empty: i32) -> i32 {
    if empty == BUBBLES && tick.is_multiple_of(2) {
        i32::from(hash_icon(tick, bubble) & 1 == 1)
    } else {
        0
    }
}

fn push_air_bubbles(
    counts: BubbleCounts,
    submerged: bool,
    vehicle_max_health: Option<f32>,
    tick: u64,
    size: GuiSize,
    quads: &mut impl QuadSink,
) {
    let x_right = (size.width >> 1) + HALF_HOTBAR_WIDTH;
    let y = air_row_top(size.height, vehicle_max_health);
    for bubble in 1..=BUBBLES {
        let x = x_right - (bubble - 1) * ICON_STEP - ICON.x;
        if bubble <= counts.full {
            quads.push(sprite(IVec2::new(x, y), ICON, SPRITE_FULL));
        } else if counts.has_burst && bubble == counts.pop_pos && submerged {
            quads.push(sprite(IVec2::new(x, y), ICON, SPRITE_BURSTING));
        } else if bubble > BUBBLES - counts.empty {
            let wobble = wobble_offset(tick, bubble, counts.empty);
            quads.push(sprite(IVec2::new(x, y + wobble), ICON, SPRITE_EMPTY));
        }
    }
}

fn air_wobbling(
    players: Query<(&PlayerGameMode, &Air), With<LocalPlayer>>,
    drawn: Query<&LastAirDraw, With<AirLayer>>,
    hides_hud: Query<(), With<HidesHud>>,
    hud: Option<Res<HudVisibility>>,
) -> bool {
    if !hides_hud.is_empty() || hud_hidden(hud.as_deref()) {
        return false;
    }
    drawn.iter().any(|last| last.wobbling)
        || players.iter().any(|(mode, air)| {
            matches!(mode.0, GameMode::Survival | GameMode::Adventure) && air.ticks() <= 0
        })
}

fn draw_air_hud(
    player: Query<
        (
            &PlayerGameMode,
            &PhysicsTransform,
            Option<&LocalMotion>,
            &Air,
        ),
        With<LocalPlayer>,
    >,
    hides_hud: Query<(), With<HidesHud>>,
    hud: Option<Res<HudVisibility>>,
    blocks: Option<Res<Blocks>>,
    store: Option<Res<ColumnStore>>,
    ticks: Res<GuiTick>,
    size: Res<GuiSize>,
    layer: Single<(&mut GuiLayer, &mut LastAirDraw), With<AirLayer>>,
) {
    let (mut layer, mut last) = layer.into_inner();
    let mut out = layer.redraw();
    let Ok((mode, transform, motion, &air)) = player.single() else {
        last.set_if_neq(LastAirDraw::default());
        return;
    };
    let dimensions = local_dimensions(motion);
    let eye = dimensions.eye(transform.translation);
    let submerged = blocks
        .as_deref()
        .zip(store.as_deref())
        .is_some_and(|(blocks, store)| {
            eyes_in_water(blocks, eye, dimensions.width, |pos| store.block(pos).ok())
        });
    if !air_visible(mode.0, air, submerged) || !hides_hud.is_empty() || hud_hidden(hud.as_deref()) {
        last.set_if_neq(LastAirDraw { wobbling: false });
        return;
    }
    let counts = bubble_counts(air, submerged);
    push_air_bubbles(counts, submerged, None, ticks.0, *size, &mut out);
    last.set_if_neq(LastAirDraw {
        wobbling: counts.empty == BUBBLES,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::{DVec3, UVec2};
    use mcrs_minecraft_gui_scene::GuiQuad;

    fn test_size() -> GuiSize {
        GuiSize {
            width: 480,
            height: 270,
            scale: 1,
            framebuffer: UVec2::new(480, 270),
        }
    }

    fn bubble_row(air: i16, submerged: bool, tick: u64) -> Vec<(i32, i32, &'static str)> {
        let mut quads = Vec::new();
        let counts = bubble_counts(Air::new(air), submerged);
        push_air_bubbles(counts, submerged, None, tick, test_size(), &mut quads);
        quads
            .into_iter()
            .filter_map(|quad| match quad {
                GuiQuad::Sprite { rect, region, .. } => Some((rect.min.x, rect.min.y, region)),
                _ => None,
            })
            .collect()
    }

    fn sprite_counts(row: &[(i32, i32, &'static str)]) -> (usize, usize, usize) {
        let full = row.iter().filter(|(_, _, r)| *r == SPRITE_FULL).count();
        let burst = row.iter().filter(|(_, _, r)| *r == SPRITE_BURSTING).count();
        let empty = row.iter().filter(|(_, _, r)| *r == SPRITE_EMPTY).count();
        (full, burst, empty)
    }

    #[test]
    fn submerged_mapping_matches_every_cah_map_001_row() {
        let rows = [
            (300, (10, 0, 0)),
            (272, (9, 1, 0)),
            (271, (9, 1, 0)),
            (270, (9, 0, 0)),
            (269, (9, 0, 1)),
            (150, (5, 0, 4)),
            (149, (5, 0, 5)),
            (30, (1, 0, 8)),
            (2, (0, 1, 9)),
            (1, (0, 1, 9)),
            (0, (0, 0, 10)),
            (-10, (0, 0, 10)),
        ];
        for (air, expected) in rows {
            let row = bubble_row(air, true, 1);
            assert_eq!(sprite_counts(&row), expected, "air={air}");
        }
        let full = bubble_row(300, true, 1);
        assert_eq!(full[0], (322, 221, SPRITE_FULL));
        assert_eq!(full[9], (250, 221, SPRITE_FULL));
        let bursting = bubble_row(272, true, 1);
        assert_eq!(bursting[9], (250, 221, SPRITE_BURSTING));
    }

    #[test]
    fn dry_refill_suppresses_bursting_and_gap() {
        let rows = [
            (272, (9, 0, 0)),
            (271, (9, 0, 0)),
            (270, (9, 0, 1)),
            (150, (5, 0, 5)),
            (0, (0, 0, 10)),
        ];
        for (air, expected) in rows {
            let row = bubble_row(air, false, 1);
            assert_eq!(sprite_counts(&row), expected, "dry air={air}");
        }
        assert!(!air_visible(GameMode::Survival, Air::new(300), false));
        assert!(air_visible(GameMode::Survival, Air::new(150), false));
        assert!(air_visible(GameMode::Survival, Air::new(300), true));
        assert!(air_visible(GameMode::Survival, Air::new(-10), false));
        assert!(!air_visible(GameMode::Creative, Air::new(0), true));
        assert!(!air_visible(GameMode::Spectator, Air::new(0), true));
        assert!(air_visible(GameMode::Adventure, Air::new(0), true));
    }

    #[test]
    fn vehicle_row_offset_matches_cah_pos_002() {
        let h = 270;
        let cases = [
            (None, 221),
            (Some(0.0), 221),
            (Some(20.0), 221),
            (Some(22.0), 211),
            (Some(30.0), 211),
            (Some(40.0), 211),
            (Some(42.0), 201),
            (Some(100.0), 201),
        ];
        for (vehicle_hp, expected_y) in cases {
            assert_eq!(air_row_top(h, vehicle_hp), expected_y, "hp={vehicle_hp:?}");
        }
    }

    #[test]
    fn wobble_runs_only_on_even_ticks_at_zero_air() {
        let mut saw_shift = false;
        for tick in (0u64..40).step_by(2) {
            for bubble in 1..=BUBBLES {
                let offset = wobble_offset(tick, bubble, 10);
                assert!((0..=1).contains(&offset));
                saw_shift |= offset == 1;
                assert_eq!(wobble_offset(tick + 1, bubble, 10), 0);
                assert_eq!(wobble_offset(tick, bubble, 9), 0);
            }
        }
        assert!(saw_shift);
    }

    #[test]
    fn air_hud_plugin_obeys_visibility_and_redraws_on_wobble() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>()
            .init_resource::<GuiTick>()
            .init_resource::<HudVisibility>()
            .insert_resource(test_size())
            .add_plugins(AirHudPlugin);
        let player = app
            .world_mut()
            .spawn((
                LocalPlayer,
                PlayerGameMode(GameMode::Survival),
                PhysicsTransform::from_translation(DVec3::ZERO),
                Air::default(),
            ))
            .id();
        let draw_count = |app: &mut App| {
            app.update();
            app.world_mut()
                .query_filtered::<&GuiLayer, With<AirLayer>>()
                .single(app.world())
                .unwrap()
                .quads()
                .len()
        };
        assert_eq!(draw_count(&mut app), 0);

        *app.world_mut().get_mut::<Air>(player).unwrap() = Air::new(150);
        assert_eq!(draw_count(&mut app), 10);

        app.world_mut().get_mut::<PlayerGameMode>(player).unwrap().0 = GameMode::Creative;
        assert_eq!(draw_count(&mut app), 0);

        app.world_mut().get_mut::<PlayerGameMode>(player).unwrap().0 = GameMode::Survival;
        assert_eq!(draw_count(&mut app), 10);

        *app.world_mut().resource_mut::<HudVisibility>() = HudVisibility::Hidden;
        assert_eq!(draw_count(&mut app), 0);

        *app.world_mut().resource_mut::<HudVisibility>() = HudVisibility::Shown;
        assert_eq!(draw_count(&mut app), 10);

        let blocker = app.world_mut().spawn(HidesHud).id();
        assert_eq!(draw_count(&mut app), 0);

        app.world_mut().despawn(blocker);
        *app.world_mut().get_mut::<Air>(player).unwrap() = Air::new(0);
        app.world_mut().resource_mut::<GuiTick>().0 = 2;
        assert_eq!(draw_count(&mut app), 10);
        let ys_of = |app: &mut App| -> Vec<i32> {
            app.world_mut()
                .query_filtered::<&GuiLayer, With<AirLayer>>()
                .single(app.world())
                .unwrap()
                .quads()
                .iter()
                .filter_map(|quad| match quad {
                    GuiQuad::Sprite { rect, .. } => Some(rect.min.y),
                    _ => None,
                })
                .collect()
        };
        let even_ys = ys_of(&mut app);
        assert!(even_ys.contains(&222), "{even_ys:?}");
        assert!(app.world_mut().run_system_cached(air_wobbling).unwrap());

        app.world_mut().resource_mut::<GuiTick>().0 = 3;
        assert_eq!(draw_count(&mut app), 10);
        assert!(ys_of(&mut app).iter().all(|&y| y == 221));
    }
}
