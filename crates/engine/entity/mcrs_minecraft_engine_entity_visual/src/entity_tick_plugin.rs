use core::marker::PhantomData;

use bevy_app::{App, FixedUpdate, Plugin};
use bevy_ecs::prelude::*;
use mcrs_minecraft_entity_visual::ClientEntityTick;
use mcrs_minecraft_server_ticking::{ServerTicking, WorldTickDecision};

use crate::tick::tick_entities;
use crate::ticking_area::TickingArea;

pub struct EntityTickPlugin<A: TickingArea>(PhantomData<fn() -> A>);

impl<A: TickingArea> Default for EntityTickPlugin<A> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<A: TickingArea> Plugin for EntityTickPlugin<A> {
    fn build(&self, app: &mut App) {
        app.init_resource::<ServerTicking>()
            .configure_sets(FixedUpdate, ClientEntityTick.after(WorldTickDecision))
            .add_systems(FixedUpdate, tick_entities::<A>.in_set(ClientEntityTick));
    }
}
