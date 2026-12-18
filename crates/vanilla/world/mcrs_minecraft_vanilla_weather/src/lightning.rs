use bevy_ecs::message::Message;
use bytes::{BufMut, Bytes, BytesMut};
use glam::DVec3;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_protocol::{Packet, VarInt};
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundAddEntity;
use mcrs_minecraft_protocol_field::{ByteAngle, LpVec3};
use uuid::Uuid;

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct LightningSpawned {
    pub entity_id: i32,
    pub position: DVec3,
}

pub fn encode_lightning_bolt(entity_id: i32, uuid: Uuid, position: DVec3) -> Option<Bytes> {
    let packet = ClientboundAddEntity {
        id: VarInt(entity_id),
        uuid,
        kind: EntityType::LightningBolt,
        pos: position,
        movement: LpVec3(DVec3::ZERO),
        pitch: ByteAngle(0),
        yaw: ByteAngle(0),
        head_yaw: ByteAngle(0),
        data: VarInt(0),
    };
    let mut buffer = BytesMut::new().writer();
    if let Err(error) = packet.encode_with_id(&mut buffer) {
        tracing::warn!("lightning bolt packet did not encode: {error}");
        return None;
    }
    Some(buffer.into_inner().freeze())
}
