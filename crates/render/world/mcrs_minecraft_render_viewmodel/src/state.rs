use bevy::asset::{AssetPath, LoadState};
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_resource::ExtractResource;
use mcrs_minecraft_game_mode::GameMode;
use mcrs_minecraft_resource_set::vanilla_source;

use crate::animation::ViewmodelAnimationState;
use crate::arm::{ArmModel, HandSide};
use crate::mesh::{ItemVertex, SpecialVertex, WorldItemVertex, WorldSpecialVertex};

pub const DEFAULT_WIDE_SKIN_PATH: &str = "minecraft/textures/entity/player/wide/steve.png";
pub const DEFAULT_SLIM_SKIN_PATH: &str = "minecraft/textures/entity/player/slim/alex.png";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemUsePose {
    #[default]
    None,
    Eat,
    Drink,
    Block,
    Bow,
    Crossbow,
    Trident,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldMapMode {
    TwoHanded,
    SingleHanded(HandSide),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum HeldItemRender {
    #[default]
    BareArm,
    Baked {
        items: Vec<ItemVertex>,
        specials: Vec<SpecialVertex>,
    },
    Map {
        mode: HeldMapMode,
    },
    Empty,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewmodelHandState {
    pub render: HeldItemRender,
}

#[derive(Resource, Clone, PartialEq, ExtractResource)]
#[extract_app(RenderApp)]
pub struct ViewmodelState {
    pub visible: bool,
    pub arm_model: ArmModel,
    pub main_side: HandSide,
    pub main_hand: ViewmodelHandState,
    pub off_hand: ViewmodelHandState,
    pub animation: ViewmodelAnimationState,
    pub block_light: u8,
    pub sky_light: u8,
    pub skin_rgba: Option<Vec<u8>>,
    pub skin_revision: u64,
    pub default_wide_skin: Option<Handle<Image>>,
    pub default_slim_skin: Option<Handle<Image>>,
    pub revision: u64,
}

impl Default for ViewmodelState {
    fn default() -> Self {
        Self {
            visible: false,
            arm_model: ArmModel::Wide,
            main_side: HandSide::Right,
            main_hand: ViewmodelHandState {
                render: HeldItemRender::BareArm,
            },
            off_hand: ViewmodelHandState {
                render: HeldItemRender::Empty,
            },
            animation: ViewmodelAnimationState::default(),
            block_light: 0,
            sky_light: 15,
            skin_rgba: None,
            skin_revision: 0,
            default_wide_skin: None,
            default_slim_skin: None,
            revision: 0,
        }
    }
}

#[derive(Resource, Clone, Default, PartialEq, ExtractResource)]
#[extract_app(RenderApp)]
pub struct WorldHeldItems {
    pub item_vertices: Vec<WorldItemVertex>,
    pub special_vertices: Vec<WorldSpecialVertex>,
    pub revision: u64,
}

#[must_use]
pub fn should_show_viewmodel(first_person: bool, game_mode: GameMode, hud_hidden: bool) -> bool {
    first_person && game_mode != GameMode::Spectator && !hud_hidden
}

pub fn load_default_viewmodel_skins(
    mut state: ResMut<ViewmodelState>,
    asset_server: Res<AssetServer>,
) {
    let state = &mut *state;
    let mut changed = false;
    for (slot, path) in [
        (&mut state.default_wide_skin, DEFAULT_WIDE_SKIN_PATH),
        (&mut state.default_slim_skin, DEFAULT_SLIM_SKIN_PATH),
    ] {
        let asset_path = AssetPath::from(path).with_source(vanilla_source::SOURCE);
        let ready = slot.as_ref().is_some_and(|existing| {
            existing.path() == Some(&asset_path)
                && matches!(
                    asset_server.load_state(existing.id()),
                    LoadState::Loaded | LoadState::Loading
                )
        });
        if !ready {
            *slot = Some(asset_server.load(asset_path));
            changed = true;
        }
    }
    if changed {
        state.revision = state.revision.wrapping_add(1);
    }
}
