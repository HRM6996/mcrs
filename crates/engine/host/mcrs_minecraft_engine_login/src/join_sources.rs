use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::message::MessageWriter;
use bevy_ecs::observer::On;
use bevy_ecs::query::With;
use bevy_ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy_math::DVec3;
use mcrs_minecraft_dimension_key::registry_keys::Dimension;
use mcrs_minecraft_engine_bridge::{DimInputs, HostAnchorRef};
use mcrs_minecraft_engine_channel::{JoinPose, JoinRequested, PrepareJoin, ToDim};
use mcrs_minecraft_engine_connection::ServerSideConnection;
use mcrs_minecraft_engine_dimension::{DimensionList, WorldSave};
use mcrs_minecraft_engine_entity::{Rotation, Transform};
use mcrs_minecraft_engine_player_flow::PersistedSnapshotExt;
use mcrs_minecraft_engine_player_state::ClientInfo;
use mcrs_minecraft_engine_session::{Place, PlayerViewDistance, Session, SessionPlacement};
use mcrs_minecraft_engine_shared::{
    GameProfile, InboundPlayerSpawn, PersistedError, PersistedRegistry, PersistedSnapshot,
    SavedSpawn, SpawnOverride,
};
use mcrs_minecraft_protocol::ConnectionState;
use mcrs_minecraft_resource::ResourceKeyBuf;
use mcrs_minecraft_save::{RespawnData, player_dat_path, read_player_dat};
use mcrs_minecraft_text::Text;
use std::sync::Arc;

use crate::admission_request::{AdmissionDue, AwaitingAdmission, LoginRefusal};
use crate::session_state::ConfigurationStep;

#[derive(SystemParam)]
pub(crate) struct JoinSources<'w> {
    save: Option<Res<'w, WorldSave>>,
    saved_spawn: Option<Res<'w, SavedSpawn>>,
    spawn_override: Option<Res<'w, SpawnOverride>>,
    registry: Res<'w, PersistedRegistry>,
}

impl JoinSources<'_> {
    fn load_player(
        &self,
        profile: &GameProfile,
    ) -> (Option<ResourceKeyBuf<Dimension>>, PersistedSnapshot) {
        let Some(save) = self.save.as_ref() else {
            return (None, PersistedSnapshot::default());
        };
        match read_player_dat(&save.0, profile.id) {
            Ok(None) => (None, PersistedSnapshot::default()),
            Ok(Some(dat)) => {
                let path = player_dat_path(&save.0, profile.id);
                let snapshot = PersistedSnapshot::from_dat(&dat, &self.registry, &path)
                    .unwrap_or_else(|err| {
                        tracing::error!("player data not loaded, never saving it: {err}");
                        PersistedSnapshot::unreadable()
                    });
                (dat.dimension(), snapshot)
            }
            Err(err) => {
                tracing::error!(uuid = %profile.id, "player data unreadable, joining empty and never saved: {err}");
                (None, PersistedSnapshot::unreadable())
            }
        }
    }

    fn read(&self, profile: &GameProfile) -> JoiningPlayer {
        let (saved_dimension, mut snapshot) = self.load_player(profile);
        let spawn = self.saved_spawn.as_deref().map(|spawn| &spawn.0);
        let spawn_override = self.spawn_override.as_deref().map(|spawn| spawn.0);
        let pose = join_placement(&snapshot, spawn, spawn_override).unwrap_or_else(|err| {
            tracing::error!(uuid = %profile.id, "player pose not loaded, never saving it: {err}");
            snapshot = PersistedSnapshot::unreadable();
            join_placement(&snapshot, spawn, spawn_override).unwrap_or_else(|err| {
                tracing::error!(uuid = %profile.id, "no join pose for an unreadable snapshot: {err}");
                JoinPose::Facing(Rotation::new(0.0, 0.0))
            })
        });
        snapshot.insert_profile(profile);
        match pose {
            JoinPose::At(transform) => snapshot.insert_transform(transform),
            JoinPose::Facing(rotation) => snapshot.insert_rotation(rotation),
        }
        JoiningPlayer {
            saved_dimension: if spawn_override.is_some() {
                None
            } else {
                saved_dimension.or_else(|| spawn.map(|spawn| spawn.dimension.clone()))
            },
            pose,
            snapshot,
        }
    }
}

struct JoiningPlayer {
    saved_dimension: Option<ResourceKeyBuf<Dimension>>,
    pose: JoinPose,
    snapshot: PersistedSnapshot,
}

fn join_placement(
    snapshot: &PersistedSnapshot,
    spawn: Option<&RespawnData>,
    spawn_override: Option<DVec3>,
) -> Result<JoinPose, PersistedError> {
    let pos = snapshot.pos()?;
    let spawn_rotation = spawn.map_or([0.0; 2], |spawn| [spawn.yaw, spawn.pitch]);
    let [yaw, pitch] = snapshot.rotation()?.unwrap_or(spawn_rotation);
    let rotation = Rotation::new(yaw, pitch);
    Ok(match spawn_override.or(pos) {
        Some(translation) => JoinPose::At(Transform {
            translation,
            rotation,
        }),
        None => JoinPose::Facing(rotation),
    })
}

pub(crate) fn request_join_preparation(
    connections: Query<(&HostAnchorRef, &ConfigurationStep)>,
    sessions: Query<(&Session, &SessionPlacement, &GameProfile)>,
    dim_inputs: Res<DimInputs>,
    sources: JoinSources,
    mut requests: MessageWriter<JoinRequested>,
) {
    if dim_inputs.is_empty() {
        return;
    }
    for (&HostAnchorRef(anchor), step) in &connections {
        if !matches!(step, ConfigurationStep::Preparing) {
            continue;
        }
        let Ok((&Session(session), placement, profile)) = sessions.get(anchor) else {
            continue;
        };
        if placement.place() != Place::Unplaced {
            continue;
        }
        let player = sources.read(profile);
        requests.write(JoinRequested {
            saved_dimension: player.saved_dimension,
            join: PrepareJoin {
                session,
                pose: player.pose,
            },
        });
    }
}

pub(crate) fn enter_world(
    due: On<AdmissionDue>,
    mut connections: Query<
        (
            &AwaitingAdmission,
            Option<&LoginRefusal>,
            &HostAnchorRef,
            &mut ConnectionState,
            &mut ServerSideConnection,
            Option<&ClientInfo>,
        ),
        With<ConfigurationStep>,
    >,
    mut sessions: Query<(&Session, &mut SessionPlacement)>,
    mut dim_inputs: ResMut<DimInputs>,
    dimension_list: Option<Res<DimensionList>>,
    sources: JoinSources,
    mut commands: Commands,
) {
    let connection: Entity = due.connection;
    let Ok((awaiting, refusal, &HostAnchorRef(anchor), mut state, mut con, info)) =
        connections.get_mut(connection)
    else {
        return;
    };
    let AwaitingAdmission(profile) = awaiting;
    let entered = match refusal {
        Some(LoginRefusal(reason)) => Err(reason.clone()),
        None => sessions
            .get_mut(anchor)
            .ok()
            .is_some_and(|(&Session(session), mut placement)| {
                if placement.place().in_world() {
                    return true;
                }
                let (Place::Preparing(dim), Some(dimensions)) =
                    (placement.place(), dimension_list.as_deref())
                else {
                    return false;
                };
                let mut snapshot = sources.read(profile).snapshot;
                if let Some(info) = info {
                    snapshot.insert_client_info(info);
                    snapshot.insert_view_distance(PlayerViewDistance {
                        distance: info.view_distance,
                        vert_distance: PlayerViewDistance::default().vert_distance,
                    });
                }
                let sent = dim_inputs.send_control(
                    dim,
                    ToDim::Spawn(InboundPlayerSpawn {
                        session,
                        snapshot,
                        dimensions: Arc::clone(dimensions.keys()),
                    }),
                );
                if sent {
                    placement.set(Place::Joining(dim));
                }
                sent
            })
            .then_some(())
            .ok_or_else(|| {
                Text::translate("multiplayer.disconnect.invalid_player_data", Vec::new())
            }),
    };
    let mut connection = commands.entity(connection);
    connection.remove::<(AwaitingAdmission, LoginRefusal, ConfigurationStep)>();
    match entered {
        Ok(()) => {
            state.set_if_neq(ConnectionState::Game);
        }
        Err(reason) => {
            tracing::info!(name = %profile.username, "refused at the entry to the world: {reason:?}");
            con.kick(ConnectionState::Game, reason);
            connection.remove::<ServerSideConnection>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_math::DVec3;

    fn spawn() -> RespawnData {
        RespawnData {
            pos: [100, 64, -50],
            yaw: 30.0,
            pitch: -5.0,
            ..RespawnData::default()
        }
    }

    fn pose_snapshot(at: DVec3, rotation: Option<[f32; 2]>) -> PersistedSnapshot {
        let [yaw, pitch] = rotation.unwrap_or_default();
        let mut snapshot = PersistedSnapshot::default();
        snapshot.insert_transform(Transform {
            translation: at,
            rotation: Rotation::new(yaw, pitch),
        });
        if rotation.is_none() {
            snapshot.remove("Rotation");
        }
        snapshot
    }

    #[test]
    fn a_malformed_pos_fails_the_placement_instead_of_taking_the_spawn() {
        let mut snapshot = PersistedSnapshot::default();
        snapshot.put(&["Pos"], &"here").unwrap();

        assert!(join_placement(&snapshot, Some(&spawn()), None).is_err());
    }

    fn placed_at(pose: JoinPose) -> Transform {
        match pose {
            JoinPose::At(transform) => transform,
            JoinPose::Facing(rotation) => panic!("a file with a pos joins at it, got {rotation:?}"),
        }
    }

    #[test]
    fn a_file_without_pos_leaves_the_position_to_the_spawn_placement() {
        let cases = [
            (Some(spawn()), None, [30.0, -5.0]),
            (Some(spawn()), Some([90.0, 10.0]), [90.0, 10.0]),
            (None, None, [0.0, 0.0]),
        ];
        for (spawn, rotation, expected) in cases {
            let mut snapshot = PersistedSnapshot::default();
            if let Some([yaw, pitch]) = rotation {
                snapshot.insert_rotation(Rotation::new(yaw, pitch));
            }

            let placed = join_placement(&snapshot, spawn.as_ref(), None).unwrap();

            assert_eq!(
                placed,
                JoinPose::Facing(Rotation::new(expected[0], expected[1])),
                "SAVE-PLAYER-001: no position before the spawn placement, rotation {rotation:?} with spawn {:?}",
                spawn.map(|spawn| spawn.pos)
            );
        }
    }

    #[test]
    fn the_pos_and_the_rotation_of_a_file_come_before_the_spawn() {
        let at = DVec3::new(1.0, 2.0, 3.0);
        let placed = placed_at(
            join_placement(&pose_snapshot(at, Some([90.0, 10.0])), Some(&spawn()), None).unwrap(),
        );

        assert_eq!(placed.translation, at);
        assert_eq!(
            [placed.rotation.yaw(), placed.rotation.pitch()],
            [90.0, 10.0]
        );
    }

    #[test]
    fn a_rotation_missing_from_a_file_with_a_pos_takes_the_spawn_rotation() {
        let at = DVec3::new(1.0, 2.0, 3.0);
        let placed =
            placed_at(join_placement(&pose_snapshot(at, None), Some(&spawn()), None).unwrap());

        assert_eq!(placed.translation, at);
        assert_eq!(placed.rotation.yaw(), 30.0);
    }

    #[test]
    fn a_spawn_override_replaces_the_position_and_keeps_the_rotation() {
        let at = DVec3::new(1.0, 2.0, 3.0);
        let over = DVec3::new(500.0, 90.0, -40.0);
        let placed = placed_at(
            join_placement(
                &pose_snapshot(at, Some([90.0, 10.0])),
                Some(&spawn()),
                Some(over),
            )
            .unwrap(),
        );

        assert_eq!(placed.translation, over);
        assert_eq!(
            [placed.rotation.yaw(), placed.rotation.pitch()],
            [90.0, 10.0]
        );

        let fresh = placed_at(
            join_placement(&PersistedSnapshot::default(), Some(&spawn()), Some(over)).unwrap(),
        );
        assert_eq!(fresh.translation, over);
    }
}
