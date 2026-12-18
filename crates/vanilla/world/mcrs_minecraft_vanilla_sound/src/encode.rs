use bytes::{BufMut, Bytes, BytesMut};
use glam::DVec3;
use mcrs_minecraft_block::definition::{BlockDefinitions, BlockStateFlags};
use mcrs_minecraft_protocol::Packet;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundSound;
use mcrs_minecraft_protocol_clientbound::sound::{SoundHolder, SoundSource};
use mcrs_minecraft_registries::{CurrentRegistries, Ref, Resolved};
use mcrs_minecraft_resource::{ResourceLocation, ResourceLocationBuf};
use mcrs_minecraft_sound::{BlockSoundSet, Sound};
use mcrs_minecraft_sound_key::registry_keys::SOUND_EVENT;
use mcrs_voxel::BlockStateId;

pub const VANILLA_HEARING_BASE: f64 = 16.0;
pub const LIGHTNING_THUNDER_VOLUME: f32 = 10_000.0;
pub const LIGHTNING_IMPACT_VOLUME: f32 = 2.0;

pub const EVENT_LIGHTNING_THUNDER: &str = "minecraft:entity.lightning_bolt.thunder";
pub const EVENT_LIGHTNING_IMPACT: &str = "minecraft:entity.lightning_bolt.impact";
pub const EVENT_PLAYER_HURT: &str = "minecraft:entity.player.hurt";
pub const EVENT_PLAYER_DEATH: &str = "minecraft:entity.player.death";
pub const EVENT_GENERIC_HURT: &str = "minecraft:entity.generic.hurt";
pub const EVENT_GENERIC_DEATH: &str = "minecraft:entity.generic.death";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockSoundKind {
    Place,
    Break,
}

#[must_use]
pub fn hearing_range(volume: f32) -> f64 {
    let scaled = if volume.is_finite() {
        volume.max(1.0)
    } else {
        1.0
    };
    VANILLA_HEARING_BASE * f64::from(scaled)
}

#[must_use]
pub fn sound_holder_for(
    registries: Option<&CurrentRegistries>,
    event_name: &str,
) -> Option<SoundHolder> {
    let location = ResourceLocation::read(event_name).ok()?;
    if let Some(id) = registries.and_then(|regs| regs.id_of(SOUND_EVENT.location(), location)) {
        return Some(SoundHolder::Registry(id));
    }
    ResourceLocationBuf::read(event_name)
        .ok()
        .map(|buf| SoundHolder::direct(buf, None))
}

#[must_use]
pub fn encode_sound(
    sound: SoundHolder,
    source: SoundSource,
    position: DVec3,
    volume: f32,
    pitch: f32,
    seed: i64,
) -> Option<Bytes> {
    let (x, y, z) = ClientboundSound::fixed_point(position);
    let packet = ClientboundSound {
        sound,
        source,
        x,
        y,
        z,
        volume,
        pitch,
        seed,
    };
    let mut buffer = BytesMut::new().writer();
    if let Err(error) = packet.encode_with_id(&mut buffer) {
        tracing::warn!("sound packet did not encode: {error}");
        return None;
    }
    Some(buffer.into_inner().freeze())
}

#[must_use]
pub fn block_sound(
    blocks: &BlockDefinitions,
    registries: Option<&CurrentRegistries>,
    state_id: BlockStateId,
    kind: BlockSoundKind,
) -> Option<(SoundHolder, f32, f32)> {
    let state = blocks.state(state_id);
    if state.flags.contains(BlockStateFlags::IS_AIR) {
        return None;
    }
    if let Some(key) = state.sound_set.and_then(|id| blocks.sound_set(id))
        && let Some(regs) = registries
        && let Some(sound_sets) = regs.registry::<BlockSoundSet>()
        && let Some(set_id) = sound_sets.by_name(key.location())
        && let Some(sound_set) = sound_sets.get(set_id)
    {
        let sound_ref = match kind {
            BlockSoundKind::Place => sound_set.place_sound.as_ref(),
            BlockSoundKind::Break => sound_set.break_sound.as_ref(),
        };
        if let Some(holder) = sound_ref.map(holder_from_resolved) {
            return Some((
                holder,
                (sound_set.volume + 1.0) * 0.5,
                sound_set.pitch * 0.8,
            ));
        }
    }
    let fallback = match kind {
        BlockSoundKind::Place => "minecraft:block.stone.place",
        BlockSoundKind::Break => "minecraft:block.stone.break",
    };
    sound_holder_for(registries, fallback).map(|holder| (holder, 1.0, 0.8))
}

fn holder_from_resolved(sound: &Sound<Resolved>) -> SoundHolder {
    match sound {
        Ref::Id(id) => SoundHolder::Registry(id.number()),
        Ref::Inline(value) => SoundHolder::direct(value.sound_id.clone(), value.range.0),
    }
}
