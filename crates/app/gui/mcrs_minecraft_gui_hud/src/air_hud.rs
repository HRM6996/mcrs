use bevy::math::IVec2;
use bevy::prelude::*;
use mcrs_minecraft_client_player::LocalMotion;
use mcrs_minecraft_client_session::Player;
use mcrs_minecraft_entity_visual::SyncedData;
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_gui_atlas::{StitchRequest, StitchRequests};
use mcrs_minecraft_gui_scene::{
    GuiBand, GuiLayer, GuiPhase, GuiSize, QuadSink, layer_stale, sprite,
};
use mcrs_minecraft_gui_screen::HidesHud;
use mcrs_minecraft_gui_slots::redraws_on;
use mcrs_minecraft_resource::ResourceLocation;

use crate::hud_visibility::{HudVisibility, hud_hidden};

pub const DEFAULT_MAX_AIR: i16 = 300;

const ICON: IVec2 = IVec2::splat(9);
const HALF_HOTBAR_WIDTH: i32 = 91;
const ROW_ZERO_ABOVE_BOTTOM: i32 = 39;
const AIR_ROW_ABOVE_BOTTOM: i32 = ROW_ZERO_ABOVE_BOTTOM + 10;
const ICON_STEP: i32 = 8;
const BUBBLE_COUNT: i32 = 10;
const AIR_SPRITES: [&str; 3] = [
    "minecraft:hud/air",
    "minecraft:hud/air_bursting",
    "minecraft:hud/air_empty",
];

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalAirSupply {
    pub current: i16,
    pub max: i16,
}

impl Default for LocalAirSupply {
    fn default() -> Self {
        Self {
            current: DEFAULT_MAX_AIR,
            max: DEFAULT_MAX_AIR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BubbleKind {
    Full,
    Bursting,
    Empty,
}

impl BubbleKind {
    #[must_use]
    pub const fn sprite_name(self) -> &'static str {
        match self {
            Self::Full => "hud/air",
            Self::Bursting => "hud/air_bursting",
            Self::Empty => "hud/air_empty",
        }
    }
}

#[must_use]
pub fn bubble_sprites(air: i16, max_air: i16) -> [BubbleKind; 10] {
    if max_air <= 0 {
        return [BubbleKind::Empty; 10];
    }
    let max = i32::from(max_air);
    let clamped = i32::from(air).clamp(0, max);
    let scaled = clamped * BUBBLE_COUNT;
    let full = (scaled / max) as usize;
    let partial = ((scaled + max - 1) / max) as usize;
    core::array::from_fn(|index| {
        if index < full {
            BubbleKind::Full
        } else if index < partial {
            BubbleKind::Bursting
        } else {
            BubbleKind::Empty
        }
    })
}

fn should_show_air(air: LocalAirSupply, submerged: bool) -> bool {
    air.max > 0 && (air.current < air.max || submerged)
}

#[derive(Component, Default)]
#[require(GuiLayer = GuiLayer::new(GuiBand::Hud, 0))]
pub struct AirLayer;

pub struct AirHudPlugin;

impl Plugin for AirHudPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .get_resource_or_init::<StitchRequests>()
            .extend(
                AIR_SPRITES
                    .into_iter()
                    .filter_map(|path| ResourceLocation::new_static(path).ok())
                    .map(StitchRequest::Sprite),
            );
        app.world_mut().spawn(AirLayer);
        app.add_systems(
            PostUpdate,
            draw_air_hud
                .run_if(
                    layer_stale::<AirLayer>()
                        .or_else(redraws_on::<(HidesHud,)>)
                        .or_else(resource_exists_and_changed::<HudVisibility>)
                        .or_else(
                            any_match_filter::<(
                                With<Player>,
                                Or<(
                                    Changed<PlayerGameMode>,
                                    Changed<LocalAirSupply>,
                                    Changed<SyncedData>,
                                    Changed<LocalMotion>,
                                )>,
                            )>,
                        )
                        .or_else(any_component_removed::<Player>)
                        .or_else(any_component_removed::<PlayerGameMode>)
                        .or_else(any_component_removed::<LocalAirSupply>)
                        .or_else(any_component_removed::<SyncedData>)
                        .or_else(any_component_removed::<LocalMotion>),
                )
                .in_set(GuiPhase::Draw),
        );
    }
}

fn draw_air_hud(
    player: Query<
        (
            &PlayerGameMode,
            Option<&LocalAirSupply>,
            Option<&SyncedData>,
            Option<&LocalMotion>,
        ),
        With<Player>,
    >,
    hides_hud: Query<(), With<HidesHud>>,
    hud: Option<Res<HudVisibility>>,
    size: Res<GuiSize>,
    mut layer: Single<&mut GuiLayer, With<AirLayer>>,
) {
    let mut out = layer.redraw();
    let Ok((mode, air, synced, motion)) = player.single() else {
        return;
    };
    if !matches!(mode.0, GameMode::Survival | GameMode::Adventure)
        || !hides_hud.is_empty()
        || hud_hidden(hud.as_deref())
    {
        return;
    }
    let air = air.copied().unwrap_or_else(|| {
        let current = synced.map_or(DEFAULT_MAX_AIR, |data| {
            i16::try_from(data.air_supply).unwrap_or(if data.air_supply < 0 {
                i16::MIN
            } else {
                DEFAULT_MAX_AIR
            })
        });
        LocalAirSupply {
            current,
            max: DEFAULT_MAX_AIR,
        }
    });
    let submerged = motion.is_some_and(|motion| motion.0.body.eyes_in_water);
    if !should_show_air(air, submerged) {
        return;
    }
    push_air_bar(air, *size, &mut out);
}

fn push_air_bar(air: LocalAirSupply, size: GuiSize, quads: &mut impl QuadSink) {
    let right = (size.width >> 1) + HALF_HOTBAR_WIDTH - ICON.x;
    let top = size.height - AIR_ROW_ABOVE_BOTTOM;
    for (index, kind) in bubble_sprites(air.current, air.max).into_iter().enumerate() {
        let offset = i32::try_from(index).unwrap_or(0);
        let at = IVec2::new(right - ICON_STEP * offset, top);
        quads.push(sprite(at, ICON, kind.sprite_name()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HudVisibility;
    use mcrs_minecraft_client_session::Player;
    use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
    use mcrs_minecraft_gui_scene::{GuiQuad, GuiSize};

    fn drawn_sprites(app: &mut App) -> Vec<(i32, i32, &'static str)> {
        let mut query = app
            .world_mut()
            .query_filtered::<&GuiLayer, With<AirLayer>>();
        let layer = query.single(app.world()).unwrap();
        layer
            .quads()
            .iter()
            .filter_map(|quad| match *quad {
                GuiQuad::Sprite { rect, region, .. } => Some((rect.min.x, rect.min.y, region)),
                _ => None,
            })
            .collect()
    }

    fn hud_app(mode: GameMode, air: LocalAirSupply) -> App {
        let mut app = App::new();
        app.insert_resource(GuiSize {
            width: 480,
            height: 270,
            scale: 1,
            framebuffer: UVec2::new(480, 270),
        })
        .init_resource::<HudVisibility>()
        .init_resource::<Time<Real>>()
        .add_plugins(AirHudPlugin);
        app.world_mut().spawn((Player, PlayerGameMode(mode), air));
        app.update();
        app
    }

    fn air(current: i16, max: i16) -> LocalAirSupply {
        LocalAirSupply { current, max }
    }

    #[test]
    fn air_hud_renders_full_bursting_and_empty_bubbles_for_air_values() {
        assert_eq!(bubble_sprites(300, 300), [BubbleKind::Full; 10]);
        assert_eq!(
            bubble_sprites(285, 300),
            [
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Full,
                BubbleKind::Bursting,
            ]
        );
        assert_eq!(bubble_sprites(0, 300), [BubbleKind::Empty; 10]);
        assert_eq!(bubble_sprites(-20, 300), [BubbleKind::Empty; 10]);
        assert_eq!(bubble_sprites(15, 0), [BubbleKind::Empty; 10]);

        let mut full_app = hud_app(GameMode::Survival, air(300, 300));
        assert!(drawn_sprites(&mut full_app).is_empty());

        let mut app = hud_app(GameMode::Survival, air(285, 300));
        let sprites = drawn_sprites(&mut app);
        assert_eq!(sprites.len(), 10);
        assert_eq!(sprites[0], (322, 221, "hud/air"));
        assert_eq!(sprites[8], (258, 221, "hud/air"));
        assert_eq!(sprites[9], (250, 221, "hud/air_bursting"));

        app.world_mut()
            .query_filtered::<&mut LocalAirSupply, With<Player>>()
            .single_mut(app.world_mut())
            .unwrap()
            .current = 0;
        app.update();
        let empty = drawn_sprites(&mut app);
        assert_eq!(empty.len(), 10);
        assert!(
            empty
                .iter()
                .all(|(_, y, name)| *y == 221 && *name == "hud/air_empty")
        );

        app.world_mut()
            .resource_mut::<HudVisibility>()
            .set_if_neq(HudVisibility::Hidden);
        app.update();
        assert!(drawn_sprites(&mut app).is_empty());

        for mode in [GameMode::Creative, GameMode::Spectator] {
            let mut hidden = hud_app(mode, air(150, 300));
            assert!(drawn_sprites(&mut hidden).is_empty(), "{mode:?}");
        }

        let mut adventure = hud_app(GameMode::Adventure, air(285, 300));
        assert_eq!(drawn_sprites(&mut adventure).len(), 10);

        let mut submerged_app = hud_app(GameMode::Survival, air(300, 300));
        let player = submerged_app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(submerged_app.world())
            .unwrap();
        let mut dry_swimming = mcrs_minecraft_player_motion_state::PlayerState::default();
        dry_swimming.body.eyes_in_water = false;
        submerged_app.world_mut().entity_mut(player).insert((
            SyncedData {
                shared_flags: 1 << 4,
                ..SyncedData::default()
            },
            LocalMotion(dry_swimming),
        ));
        submerged_app.update();
        assert!(
            drawn_sprites(&mut submerged_app).is_empty(),
            "swimming flag without eyes in water must not show full air bar"
        );

        let mut standing_submerged = mcrs_minecraft_player_motion_state::PlayerState::default();
        standing_submerged.body.eyes_in_water = true;
        submerged_app
            .world_mut()
            .entity_mut(player)
            .insert((SyncedData::default(), LocalMotion(standing_submerged)));
        submerged_app.update();
        let submerged_sprites = drawn_sprites(&mut submerged_app);
        assert_eq!(submerged_sprites.len(), 10);
        assert!(
            submerged_sprites
                .iter()
                .all(|(_, _, name)| *name == "hud/air")
        );
    }
}
