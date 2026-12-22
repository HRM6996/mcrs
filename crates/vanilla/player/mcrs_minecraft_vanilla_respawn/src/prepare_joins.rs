use alloc::vec::Vec;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::{MessageMutator, MessageReader, MessageWriter};
use bevy_ecs::query::With;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Commands, Query, Res};
use mcrs_minecraft_engine_channel::{JoinPose, JoinPrepared, PrepareJoin};
use mcrs_minecraft_engine_column_lifecycle::{
    ColumnAwaitsLight, ColumnLightSettled, ColumnLoading, ColumnTicket, LightGated,
};
use mcrs_minecraft_engine_column_streams::{HotTicket, LandedColumns};
use mcrs_minecraft_engine_columns::ColumnStoreLink;
use mcrs_minecraft_engine_entity::{Rotation, Transform};
use mcrs_minecraft_engine_player_flow::PersistedSnapshotExt;
use mcrs_minecraft_engine_session::{DimPlayerIndex, PlayerSession};
use mcrs_minecraft_engine_shared::{InboundPlayerDespawn, InboundPlayerSpawn};
use mcrs_voxel::ColumnPos;

use crate::spawn_site::SpawnSite;

#[derive(Resource, Clone, Copy, Debug)]
pub(crate) struct JoinDistance(pub(crate) u8);

impl JoinDistance {
    fn around(self, at: Transform) -> HotTicket {
        HotTicket::new(ColumnPos::from(at.translation), i32::from(self.0))
    }

    fn column_count(self) -> usize {
        let side = usize::from(self.0) * 2 + 1;
        side * side
    }
}

#[derive(Component, Debug)]
pub(crate) struct JoinPreparation {
    session: PlayerSession,
    stage: Stage,
    left: Vec<AwaitedColumn>,
}

impl JoinPreparation {
    fn load(&mut self, at: Transform, distance: JoinDistance) {
        self.stage = Stage::Loading(at);
        let columns = ColumnPos::from(at.translation).square(i32::from(distance.0));
        self.left.extend(columns.map(|column| AwaitedColumn {
            column,
            awaits: Awaits::Blocks,
        }));
    }
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Placing(Rotation),
    Loading(Transform),
    Ready(Transform),
    Entered,
}

#[derive(Clone, Copy, Debug)]
struct AwaitedColumn {
    column: ColumnPos,
    awaits: Awaits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Awaits {
    Blocks,
    Light,
}

pub(crate) fn begin_preparations(
    mut joins: MessageReader<PrepareJoin>,
    site: SpawnSite,
    distance: Res<JoinDistance>,
    mut commands: Commands,
) {
    for &PrepareJoin { session, pose } in joins.read() {
        let mut preparation = JoinPreparation {
            session,
            stage: Stage::Placing(pose.rotation()),
            left: Vec::with_capacity(distance.column_count()),
        };
        let hold = match pose {
            JoinPose::At(at) => {
                preparation.load(at, *distance);
                distance.around(at)
            }
            JoinPose::Facing(_) => site.join_hold(),
        };
        commands.spawn((preparation, hold));
    }
}

pub(crate) fn cancel_preparations(
    mut despawns: MessageReader<InboundPlayerDespawn>,
    preparations: Query<(Entity, &JoinPreparation)>,
    mut commands: Commands,
) {
    for despawn in despawns.read() {
        for (entity, preparation) in &preparations {
            if preparation.session == despawn.session {
                commands.entity(entity).despawn();
            }
        }
    }
}

pub(crate) fn place_preparations(
    mut preparations: Query<(&mut JoinPreparation, &mut HotTicket)>,
    store: Option<Res<ColumnStoreLink>>,
    site: SpawnSite,
    distance: Res<JoinDistance>,
    mut tickets: MessageWriter<ColumnTicket>,
) {
    let searches = store.is_some_and(|store| store.generates()) && site.join_reads_columns();
    for (mut preparation, mut hold) in &mut preparations {
        let Stage::Placing(rotation) = preparation.stage else {
            continue;
        };
        let found = if searches {
            site.join_position()
        } else {
            Some(site.spawn_centre())
        };
        let Some(translation) = found else {
            continue;
        };
        let at = Transform {
            translation,
            rotation,
        };
        hold.move_to(distance.around(at), &mut tickets);
        preparation.load(at, *distance);
    }
}

pub(crate) fn load_preparations(
    mut preparations: Query<&mut JoinPreparation>,
    store: Option<Res<ColumnStoreLink>>,
    light_gated: Option<Res<LightGated>>,
    columns: LandedColumns,
    mut settled: MessageReader<ColumnLightSettled>,
    mut awaiting_light: MessageWriter<ColumnAwaitsLight>,
    mut prepared: MessageWriter<JoinPrepared>,
) {
    let can_land = |column| store.as_deref().is_some_and(|store| store.can_land(column));
    for &ColumnLightSettled(lit) in settled.read() {
        for mut preparation in &mut preparations {
            preparation
                .left
                .retain(|wait| wait.column != lit || wait.awaits != Awaits::Light);
        }
    }
    for mut preparation in &mut preparations {
        let Stage::Loading(at) = preparation.stage else {
            continue;
        };
        preparation.left.retain_mut(|wait| {
            let column = wait.column;
            if wait.awaits == Awaits::Light {
                return true;
            }
            if !can_land(column) {
                return false;
            }
            let mut around = column.square(1).filter(|&near| can_land(near));
            if !around.all(|near| columns.landed(near)) {
                return true;
            }
            if light_gated.is_none() || !column.square(1).all(can_land) {
                return false;
            }
            if columns.lit(column) {
                awaiting_light.write(ColumnAwaitsLight(column));
                wait.awaits = Awaits::Light;
            }
            true
        });
        if preparation.left.is_empty() {
            preparation.stage = Stage::Ready(at);
            prepared.write(JoinPrepared {
                session: preparation.session,
            });
        }
    }
}

pub(crate) fn enter_prepared(
    mut spawns: MessageMutator<InboundPlayerSpawn>,
    mut preparations: Query<&mut JoinPreparation>,
) {
    for spawn in spawns.read() {
        for mut preparation in &mut preparations {
            if preparation.session == spawn.session
                && let Stage::Ready(at) = preparation.stage
            {
                spawn.snapshot.insert_transform(at);
                preparation.stage = Stage::Entered;
            }
        }
    }
}

pub(crate) fn release_entered(
    preparations: Query<(Entity, &JoinPreparation)>,
    players: Res<DimPlayerIndex>,
    holding: Query<(), With<HotTicket>>,
    loading: Query<(), With<ColumnLoading>>,
    mut commands: Commands,
) {
    for (entity, preparation) in &preparations {
        let player_holds = players
            .0
            .get(&preparation.session)
            .is_none_or(|&player| holding.contains(player) || loading.is_empty());
        if matches!(preparation.stage, Stage::Entered) && player_holds {
            commands.entity(entity).despawn();
        }
    }
}
