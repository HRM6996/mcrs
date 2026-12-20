use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::{With, Without};
use bevy_ecs::system::Query;
use bevy_ecs::world::{Mut, Ref};
use mcrs_minecraft_client_session::Player;
use mcrs_minecraft_engine_entity_motion_state::ticked;
use mcrs_minecraft_entity_visual::ClientEntity;
use mcrs_minecraft_mob_effect::{ActiveEffects, EffectDuration};
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use mcrs_minecraft_motion_state::Age;

use crate::darkness_blend::DarknessBlend;

type Holder<'a> = (Mut<'a, ActiveEffects>, Option<Mut<'a, DarknessBlend>>);

pub(crate) fn tick_effects(
    mut players: Query<(&mut ActiveEffects, Option<&mut DarknessBlend>), With<Player>>,
    mut entities: Query<
        (&mut ActiveEffects, Option<&mut DarknessBlend>, Ref<Age>),
        (With<ClientEntity>, Without<Player>),
    >,
) {
    for holder in &mut players {
        tick_holder(holder);
    }
    for (effects, blend, age) in &mut entities {
        if ticked(&age) {
            tick_holder((effects, blend));
        }
    }
}

fn tick_holder((mut effects, blend): Holder<'_>) {
    if effects
        .iter()
        .any(|effect| matches!(effect.level.duration, EffectDuration::Ticks(1..)))
    {
        effects.count_down();
    }
    if let Some(mut blend) = blend
        && let Some(darkness) = effects.get(MobEffect::Darkness)
    {
        let stepped = blend.stepped(darkness.level.duration);
        blend.set_if_neq(stepped);
    }
}
