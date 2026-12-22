use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{QueryData, With, Without};
use bevy_ecs::system::{Populated, Res, ResMut};
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block::eyes_submerged;
use mcrs_minecraft_damage::{Air, AirStep, Breath, DamageSource, Hit, Lungs};
use mcrs_minecraft_engine_block::eye_position;
use mcrs_minecraft_engine_damage::{Dying, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::InDimension;
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player::PlayerSignal;
use mcrs_minecraft_engine_player_state::PlayerBody;
use mcrs_minecraft_engine_section::WorldView;
use mcrs_minecraft_engine_tick::{BirthClock, birth_tick};
use mcrs_minecraft_entity_key::{EntityUuid, KeyedStream, WriterKey};
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode};
use mcrs_minecraft_mob_effect::ActiveEffects;
use mcrs_minecraft_replication::MobSignal;
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_voxel::BlockStateId;

use crate::drowning_types::DrowningTypes;

const DROWN_DAMAGE: f32 = 2.0;

#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct Breather {
    entity: Entity,
    uuid: &'static EntityUuid,
    transform: &'static Transform,
    body: PlayerBody,
    dimension: &'static InDimension,
    mode: &'static PlayerGameMode,
    attributes: Option<&'static Attributes>,
    effects: Option<&'static ActiveEffects>,
    air: &'static mut Air,
}

impl BreatherItem<'_, '_> {
    fn lungs(&self, player_breathes_water: bool) -> Lungs {
        Lungs {
            breathes_water: self.effects.is_some_and(ActiveEffects::breathes_water),
            holds_breath: self.effects.is_some_and(ActiveEffects::holds_breath),
            cannot_drown: player_breathes_water || Abilities::new(self.mode.0).invulnerable,
            oxygen_bonus: self
                .attributes
                .and_then(|attributes| attributes.instances().value(Attribute::OxygenBonus))
                .unwrap_or(0.0),
        }
    }

    fn submerged(&self, blocks: &Blocks, world: &WorldView) -> bool {
        let Some(view) = world.get(self.dimension.0) else {
            return false;
        };
        let body = self.body.dimensions();
        let eye = eye_position(self.transform.translation, body);
        eyes_submerged(blocks, eye, body.width, |pos| match view.block(pos) {
            Ok(state) => Some(state),
            Err(Unavailable::Outside) => Some(BlockStateId::AIR),
            Err(Unavailable::Unloaded | Unavailable::Foreign) => None,
        })
    }
}

pub(crate) fn tick_player_air(
    mut players: Populated<Breather, (With<Player>, Without<Dying>)>,
    world: WorldView,
    blocks: Res<Blocks>,
    clock: Option<Res<BirthClock>>,
    types: Res<DrowningTypes>,
    mut pending: ResMut<PendingHits>,
    mut signals: MessageWriter<PlayerSignal>,
) {
    let tick = birth_tick(clock.as_deref());
    for mut player in &mut players {
        let under_water = player.lungs(types.player_breathes_water).under_water();
        let breath = if under_water == Breath::Refill || !player.submerged(&blocks, &world) {
            Breath::Refill
        } else {
            under_water
        };
        let mut air = *player.air;
        let step = air.breathe(breath, &KeyedStream::new(player.uuid, tick));
        player.air.set_if_neq(air);
        if step == AirStep::Breathes {
            continue;
        }
        signals.write(PlayerSignal::new(player.entity, MobSignal::Drown));
        if let Some(damage_type) = types.damage_type {
            pending.push(
                HitTarget {
                    entity: player.entity,
                    key: *player.uuid,
                    position: player.transform.translation,
                },
                WriterKey::Entity { key: *player.uuid },
                Hit::new(DROWN_DAMAGE, DamageSource::of(damage_type)),
                None,
            );
        }
    }
}
