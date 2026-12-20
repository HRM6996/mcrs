use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::message::{MessageReader, MessageWriter};
use bevy_ecs::system::Query;
use bevy_ecs::world::Ref;
use mcrs_minecraft_engine_bus::{OutboundPlayerPacket, send_own_entity_state};
use mcrs_minecraft_engine_player_state::player_network_id;
use mcrs_minecraft_engine_session::{Owner, PlayerSession};
use mcrs_minecraft_engine_shared::OpLevelAnnounced;
use mcrs_minecraft_mob_effect::{ActiveEffects, EffectChange, EffectSnapshot};
use mcrs_minecraft_protocol::VarInt;
use mcrs_minecraft_protocol_clientbound::MobEffectFlags;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundRemoveMobEffect, ClientboundUpdateMobEffect,
};

use crate::effect_changed::EffectChanged;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blend {
    FadeIn,
    Instant,
}

pub(crate) fn send_effect_packets(
    mut changes: MessageReader<EffectChanged>,
    owners: Query<&Owner>,
    mut writer: MessageWriter<OutboundPlayerPacket>,
) {
    for changed in changes.read() {
        let Ok(&Owner(session)) = owners.get(changed.target) else {
            continue;
        };
        match changed.change {
            EffectChange::Added(effect) => send_update(&mut writer, session, effect, Blend::FadeIn),
            EffectChange::Updated(effect) | EffectChange::Refreshed(effect) => {
                send_update(&mut writer, session, effect, Blend::Instant);
            }
            EffectChange::Removed(kind) => send_own_entity_state(
                &mut writer,
                session,
                &ClientboundRemoveMobEffect {
                    entity_id: VarInt(player_network_id(session)),
                    effect: kind,
                },
                "effect removal",
            ),
        }
    }
}

pub(crate) fn send_entered_effects(
    mut announced: MessageReader<OpLevelAnnounced>,
    players: Query<(Ref<ActiveEffects>, &Owner)>,
    mut writer: MessageWriter<OutboundPlayerPacket>,
) {
    for announcement in announced.read() {
        let Ok((effects, &Owner(session))) = players.get(announcement.player) else {
            continue;
        };
        if !effects.is_added() {
            continue;
        }
        for effect in effects.iter() {
            send_update(&mut writer, session, effect.snapshot(), Blend::Instant);
        }
    }
}

fn send_update(
    writer: &mut MessageWriter<OutboundPlayerPacket>,
    session: PlayerSession,
    effect: EffectSnapshot,
    blend: Blend,
) {
    let packet = ClientboundUpdateMobEffect {
        entity_id: VarInt(player_network_id(session)),
        effect: effect.kind,
        amplifier: VarInt(i32::from(effect.amplifier)),
        duration: VarInt(effect.duration.to_raw()),
        flags: MobEffectFlags::new()
            .with_ambient(effect.flags.ambient)
            .with_visible(effect.flags.visible)
            .with_icon(effect.flags.icon)
            .with_blend(blend == Blend::FadeIn),
    };
    send_own_entity_state(writer, session, &packet, "effect");
}
