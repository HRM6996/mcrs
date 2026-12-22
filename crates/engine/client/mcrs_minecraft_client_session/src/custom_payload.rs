use std::marker::PhantomData;

use bevy::log::warn;
use bevy::prelude::*;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_protocol::common::ClientboundPayload;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundCustomPayload;
use mcrs_minecraft_resource::ResourceLocation;

pub trait CustomPayloadChannel: Sized + Send + Sync + 'static {
    const CHANNEL: ResourceLocation<'static>;
    type Error: core::fmt::Display;
    fn decode(data: &[u8]) -> Result<Self, Self::Error>;
}

#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct CustomPayload<P> {
    pub connection: Entity,
    pub payload: P,
}

pub trait CustomPayloadAppExt {
    fn register_custom_payload<P: CustomPayloadChannel>(&mut self) -> &mut Self;
}

#[derive(Resource)]
struct RegisteredPayload<P>(PhantomData<fn() -> P>);

impl<P> Default for RegisteredPayload<P> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl CustomPayloadAppExt for App {
    fn register_custom_payload<P: CustomPayloadChannel>(&mut self) -> &mut Self {
        if self.world().contains_resource::<RegisteredPayload<P>>() {
            return self;
        }
        self.init_resource::<RegisteredPayload<P>>()
            .add_message::<CustomPayload<P>>()
            .add_observer(dispatch_custom_payload::<P>)
    }
}

fn dispatch_custom_payload<P: CustomPayloadChannel>(
    event: On<Received<ClientboundCustomPayload<'static>>>,
    mut writer: MessageWriter<CustomPayload<P>>,
) {
    let Some(ClientboundCustomPayload(ClientboundPayload::Raw(raw))) = event.packet() else {
        return;
    };
    if raw.channel != P::CHANNEL {
        return;
    }
    match P::decode(raw.data.0.0) {
        Ok(payload) => {
            writer.write(CustomPayload {
                connection: event.entity,
                payload,
            });
        }
        Err(error) => {
            warn!("custom payload {} failed to decode: {error}", P::CHANNEL);
        }
    }
}
