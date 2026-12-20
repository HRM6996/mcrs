use bevy::math::DVec3;
use mcrs_minecraft_client_player::Experience;
use mcrs_minecraft_engine_packet_events::Received;
use mcrs_minecraft_game_mode::GameMode;
use mcrs_minecraft_protocol::{ConnectionState, Encode, Packet, VarInt};
use mcrs_minecraft_protocol_clientbound::KeptPlayerData;
use mcrs_minecraft_protocol_clientbound::clientbound::{
    ClientboundLogin, ClientboundRespawn, ClientboundSetExperience,
};

use crate::support::session;
use mcrs_minecraft_client_session_fixtures::{TestSession, login, spawn_info};

fn set_experience(progress: f32, level: i32, total: i32) -> ClientboundSetExperience {
    ClientboundSetExperience {
        experience_progress: progress,
        experience_level: VarInt(level),
        total_experience: VarInt(total),
    }
}

fn receive<P: Packet + Encode>(session: &mut TestSession, packet: P) {
    session.receive(packet).unwrap();
    session.app.update();
}

fn current(session: &TestSession) -> Experience {
    *session
        .app
        .world()
        .get::<Experience>(session.player)
        .unwrap()
}

#[test]
fn set_experience_updates_the_local_player_without_recomputing_fields() {
    let mut session = session(DVec3::ZERO);
    assert_eq!(current(&session), Experience::default());

    receive(&mut session, set_experience(0.625, 12, 999));
    assert_eq!(
        current(&session),
        Experience {
            progress: 0.625,
            level: 12,
            total: 999,
        }
    );

    receive(&mut session, set_experience(0.25, -3, 0));
    assert_eq!(
        current(&session),
        Experience {
            progress: 0.25,
            level: -3,
            total: 0,
        }
    );
}

#[derive(Clone, Copy, Debug)]
enum Boundary {
    Respawn(KeptPlayerData),
    Login,
    Configuration,
    UndecodableLogin,
}

#[test]
fn session_boundaries_reset_experience_even_when_keep_entity_data_is_set() {
    let populated = Experience {
        progress: 0.75,
        level: 20,
        total: 550,
    };
    let cases = [
        (
            Boundary::Respawn(KeptPlayerData::new()),
            Experience::default(),
        ),
        (
            Boundary::Respawn(KeptPlayerData::new().with_entity_data(true)),
            Experience::default(),
        ),
        (
            Boundary::Respawn(
                KeptPlayerData::new()
                    .with_attribute_modifiers(true)
                    .with_entity_data(true),
            ),
            Experience::default(),
        ),
        (Boundary::Login, Experience::default()),
        (Boundary::Configuration, Experience::default()),
        (Boundary::UndecodableLogin, populated),
    ];
    for (boundary, expected) in cases {
        let mut session = session(DVec3::ZERO);
        receive(&mut session, set_experience(0.75, 20, 550));
        assert_eq!(current(&session), populated);

        match boundary {
            Boundary::Respawn(data_to_keep) => receive(
                &mut session,
                ClientboundRespawn {
                    player_spawn_info: spawn_info(GameMode::Survival).unwrap(),
                    data_to_keep,
                },
            ),
            Boundary::Login => receive(&mut session, login(GameMode::Survival).unwrap()),
            Boundary::Configuration => {
                *session
                    .app
                    .world_mut()
                    .get_mut::<ConnectionState>(session.connection)
                    .unwrap() = ConnectionState::Configuration;
                session.app.update();
            }
            Boundary::UndecodableLogin => {
                let connection = session.connection;
                session
                    .app
                    .world_mut()
                    .trigger(Received::<ClientboundLogin>::new(
                        connection,
                        vec![0xff].into(),
                    ));
                session.app.update();
            }
        }
        assert_eq!(current(&session), expected, "{boundary:?}");
    }
}
