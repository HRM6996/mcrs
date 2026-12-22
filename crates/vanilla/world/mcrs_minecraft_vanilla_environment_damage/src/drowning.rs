use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{QueryData, With, Without};
use bevy_ecs::system::{Populated, Res, ResMut};
use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
use mcrs_minecraft_block::definition::Blocks;
use mcrs_minecraft_block::eyes_in_water;
use mcrs_minecraft_block_key::block_keys::Block;
use mcrs_minecraft_damage::{Air, AirStep, Breath, DamageSource, Hit};
use mcrs_minecraft_engine_block::eye_position;
use mcrs_minecraft_engine_damage::{Dying, HitTarget, PendingHits};
use mcrs_minecraft_engine_dimension::InDimension;
use mcrs_minecraft_engine_entity::{Player, Transform};
use mcrs_minecraft_engine_mob_attributes::Attributes;
use mcrs_minecraft_engine_player::PlayerSignal;
use mcrs_minecraft_engine_player_state::PlayerBody;
use mcrs_minecraft_engine_section::WorldView;
use mcrs_minecraft_engine_tick::BirthClock;
use mcrs_minecraft_entity_key::{EntityUuid, KeyedStream, WriterKey};
use mcrs_minecraft_game_mode::{Abilities, PlayerGameMode};
use mcrs_minecraft_mob_effect::ActiveEffects;
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use mcrs_minecraft_replication::MobSignal;
use mcrs_minecraft_volume::{BlockVolume, Unavailable};
use mcrs_voxel::BlockPos;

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
    fn breath_under_water(&self, player_breathes_water: bool) -> Breath {
        let has = |kind| {
            self.effects
                .is_some_and(|effects| effects.get(kind).is_some())
        };
        if has(MobEffect::WaterBreathing) || has(MobEffect::ConduitPower) {
            Breath::Refill
        } else if has(MobEffect::BreathOfTheNautilus) {
            Breath::Hold
        } else if player_breathes_water || Abilities::new(self.mode.0).invulnerable {
            Breath::Refill
        } else {
            Breath::Drain {
                oxygen_bonus: self
                    .attributes
                    .and_then(|attributes| attributes.instances().value(Attribute::OxygenBonus))
                    .unwrap_or(0.0),
            }
        }
    }
}

pub(crate) fn tick_player_air(
    mut players: Populated<Breather, (With<Player>, Without<Dying>)>,
    world: WorldView,
    blocks: Option<Res<Blocks>>,
    clock: Option<Res<BirthClock>>,
    types: Res<DrowningTypes>,
    mut pending: ResMut<PendingHits>,
    mut signals: MessageWriter<PlayerSignal>,
) {
    let Some(blocks) = blocks.as_deref() else {
        return;
    };
    let tick = clock.map_or(0, |clock| clock.0);
    for mut player in &mut players {
        let Some(view) = world.get(player.dimension.0) else {
            continue;
        };
        let eye = eye_position(player.transform.translation, player.body.dimensions());
        let eye_block = view.block(BlockPos::from(eye));
        if eye_block == Err(Unavailable::Unloaded) {
            continue;
        }
        let in_bubble_column = eye_block
            .is_ok_and(|state| blocks.block_index(state) == Some(Block::BubbleColumn.id()));
        let submerged = !in_bubble_column && eyes_in_water(blocks, eye, |pos| view.block(pos).ok());
        let breath = if submerged {
            player.breath_under_water(types.player_breathes_water)
        } else {
            Breath::Refill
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
