use bevy_ecs::message::MessageWriter;
use bevy_ecs::query::{Changed, With};
use bevy_ecs::system::{Local, Res, Single, SystemParam};
use mcrs_minecraft_dimension_environment::environment::WeatherLevel;
use mcrs_minecraft_engine_bus::{
    GameTime, OutboundPlayerPacket, PacketPayload, PacketTarget, set_time_payload, to, to_target,
};
use mcrs_minecraft_engine_dimension::{Dimension, DimensionLabel};
use mcrs_minecraft_engine_session::PlayerSession;
use mcrs_minecraft_engine_shared::{ticking_state, ticking_step};
use mcrs_minecraft_engine_tick::TickState;
use mcrs_minecraft_environment::{AdvanceTime, WorldClocks};
use mcrs_minecraft_protocol_clientbound::GameEventKind;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundGameEvent;

use crate::respawn_packet::level_load_start;

#[derive(Clone, Debug)]
pub struct LevelInfo {
    time: PacketPayload,
    weather: Option<WeatherLevel>,
    tick_state: Option<TickState>,
}

impl LevelInfo {
    #[must_use]
    pub fn new(
        time: PacketPayload,
        weather: Option<WeatherLevel>,
        tick_state: Option<TickState>,
    ) -> Self {
        Self {
            time,
            weather,
            tick_state,
        }
    }
}

pub fn weather_events(
    previous: Option<WeatherLevel>,
    current: WeatherLevel,
) -> impl Iterator<Item = GameEventKind> {
    let crossing = match previous {
        Some(previous) => previous.rains() != current.rains(),
        None => current.rains(),
    }
    .then_some(if current.rains() {
        GameEventKind::BeginRaining
    } else {
        GameEventKind::EndRaining
    });
    let changed = |strength: fn(WeatherLevel) -> f32| {
        previous.is_some_and(|previous| strength(previous) != strength(current))
    };
    [
        changed(|level| level.rain).then_some(GameEventKind::RainLevelChange(current.rain)),
        changed(|level| level.thunder)
            .then_some(GameEventKind::ThunderLevelChange(current.thunder)),
        crossing,
        crossing.map(|_| GameEventKind::RainLevelChange(current.rain)),
        crossing.map(|_| GameEventKind::ThunderLevelChange(current.thunder)),
    ]
    .into_iter()
    .flatten()
}

fn game_event(game_event: GameEventKind) -> PacketPayload {
    PacketPayload::GameEvent(ClientboundGameEvent { game_event })
}

pub fn level_info_packets(
    session: PlayerSession,
    level: LevelInfo,
    mut push: impl FnMut(OutboundPlayerPacket),
) {
    push(to(session, level.time));
    if let Some(weather) = level.weather {
        for event in weather_events(None, weather) {
            push(to(session, game_event(event)));
        }
    }
    push(to(session, level_load_start()));
    if let Some(state) = level.tick_state {
        push(to(session, ticking_state(state)));
        push(to(session, ticking_step(state.steps())));
    }
}

pub fn send_weather_level(
    level: Single<&WeatherLevel, (With<Dimension>, Changed<WeatherLevel>)>,
    label: Res<DimensionLabel>,
    mut sent: Local<Option<WeatherLevel>>,
    mut packets: MessageWriter<OutboundPlayerPacket>,
) {
    let current = **level;
    if let Some(previous) = sent.replace(current) {
        for event in weather_events(Some(previous), current) {
            packets.write(to_target(
                PacketTarget::AllInDim(label.0),
                game_event(event),
            ));
        }
    }
}

#[derive(SystemParam)]
pub struct LevelState<'w, 's> {
    game_time: Res<'w, GameTime>,
    clocks: Option<Res<'w, WorldClocks>>,
    advance_time: Option<Res<'w, AdvanceTime>>,
    weather: Option<Single<'w, 's, &'static WeatherLevel, With<Dimension>>>,
    tick_state: Option<Res<'w, TickState>>,
}

impl LevelState<'_, '_> {
    #[must_use]
    pub fn game_time(&self) -> GameTime {
        *self.game_time
    }

    #[must_use]
    pub fn level_info(&self) -> LevelInfo {
        LevelInfo::new(
            set_time_payload(
                *self.game_time,
                self.clocks.as_deref().unwrap_or(&WorldClocks::default()),
                self.advance_time.as_deref().is_none_or(|advance| advance.0),
            ),
            self.weather.as_deref().map(|level| **level),
            self.tick_state.as_deref().copied(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;

    #[test]
    fn the_level_packets_carry_the_rain_case_of_the_strengths() {
        use GameEventKind::{
            BeginRaining, LevelChunksLoadStart, RainLevelChange, ThunderLevelChange,
        };
        let below = f32::from_bits(0.2f32.to_bits() - 1);
        let level = |rain, thunder| Some(WeatherLevel { rain, thunder });
        let cases = [
            (None, vec![LevelChunksLoadStart]),
            (level(0.0, 0.0), vec![LevelChunksLoadStart]),
            (level(below, 1.0), vec![LevelChunksLoadStart]),
            (
                level(0.2, 0.0),
                vec![
                    BeginRaining,
                    RainLevelChange(0.2),
                    ThunderLevelChange(0.0),
                    LevelChunksLoadStart,
                ],
            ),
            (
                level(0.55, 0.3),
                vec![
                    BeginRaining,
                    RainLevelChange(0.55),
                    ThunderLevelChange(0.3),
                    LevelChunksLoadStart,
                ],
            ),
            (
                level(1.0, 1.0),
                vec![
                    BeginRaining,
                    RainLevelChange(1.0),
                    ThunderLevelChange(1.0),
                    LevelChunksLoadStart,
                ],
            ),
        ];
        for (weather, expected) in cases {
            let time = set_time_payload(GameTime(0), &WorldClocks::default(), true);
            let mut events = Vec::new();
            level_info_packets(
                PlayerSession(1),
                LevelInfo::new(time, weather, None),
                |packet| {
                    if let PacketPayload::GameEvent(ClientboundGameEvent { game_event }) =
                        packet.data
                    {
                        events.push(game_event);
                    }
                },
            );
            assert_eq!(events, expected, "{weather:?}");
        }
    }
}
