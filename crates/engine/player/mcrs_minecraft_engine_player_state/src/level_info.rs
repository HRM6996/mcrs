use bevy_ecs::query::With;
use bevy_ecs::system::{Query, Res, SystemParam};
use mcrs_minecraft_engine_bus::{
    GameTime, OutboundPlayerPacket, PacketPayload, set_time_payload, to,
};
use mcrs_minecraft_engine_dimension::{Dimension, HasWeather};
use mcrs_minecraft_engine_session::PlayerSession;
use mcrs_minecraft_engine_shared::{Weather, ticking_state, ticking_step};
use mcrs_minecraft_engine_tick::TickState;
use mcrs_minecraft_environment::{AdvanceTime, WorldClocks};
use mcrs_minecraft_protocol_clientbound::GameEventKind;
use mcrs_minecraft_protocol_clientbound::clientbound::ClientboundGameEvent;

use crate::respawn_packet::level_load_start;

#[derive(Clone, Debug)]
pub struct LevelInfo {
    time: PacketPayload,
    rain: Option<Weather>,
    tick_state: Option<TickState>,
}

impl LevelInfo {
    #[must_use]
    pub fn new(
        time: PacketPayload,
        weather: Option<Weather>,
        has_weather: bool,
        tick_state: Option<TickState>,
    ) -> Self {
        Self {
            time,
            rain: weather.filter(|weather| has_weather && weather.raining),
            tick_state,
        }
    }
}

pub fn level_info_packets(
    session: PlayerSession,
    level: LevelInfo,
    mut push: impl FnMut(OutboundPlayerPacket),
) {
    push(to(session, level.time));
    if let Some(weather) = level.rain {
        let thunder = if weather.thundering { 1.0 } else { 0.0 };
        for game_event in [
            GameEventKind::BeginRaining,
            GameEventKind::RainLevelChange(1.0),
            GameEventKind::ThunderLevelChange(thunder),
        ] {
            push(to(
                session,
                PacketPayload::GameEvent(ClientboundGameEvent { game_event }),
            ));
        }
    }
    push(to(session, level_load_start()));
    if let Some(state) = level.tick_state {
        push(to(session, ticking_state(state)));
        push(to(session, ticking_step(state.steps())));
    }
}

#[derive(SystemParam)]
pub struct LevelState<'w, 's> {
    game_time: Res<'w, GameTime>,
    clocks: Option<Res<'w, WorldClocks>>,
    advance_time: Option<Res<'w, AdvanceTime>>,
    weather: Option<Res<'w, Weather>>,
    tick_state: Option<Res<'w, TickState>>,
    weather_dimensions: Query<'w, 's, (), (With<Dimension>, With<HasWeather>)>,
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
            self.weather.as_deref().copied(),
            !self.weather_dimensions.is_empty(),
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
    fn the_rain_events_need_a_weather_dimension_and_rain() {
        use GameEventKind::{
            BeginRaining, LevelChunksLoadStart, RainLevelChange, ThunderLevelChange,
        };
        let raining = |thundering| Weather {
            raining: true,
            thundering,
            ..Weather::default()
        };
        let cases = [
            (false, Some(raining(true)), vec![LevelChunksLoadStart]),
            (true, None, vec![LevelChunksLoadStart]),
            (true, Some(Weather::default()), vec![LevelChunksLoadStart]),
            (
                true,
                Some(raining(false)),
                vec![
                    BeginRaining,
                    RainLevelChange(1.0),
                    ThunderLevelChange(0.0),
                    LevelChunksLoadStart,
                ],
            ),
            (
                true,
                Some(raining(true)),
                vec![
                    BeginRaining,
                    RainLevelChange(1.0),
                    ThunderLevelChange(1.0),
                    LevelChunksLoadStart,
                ],
            ),
        ];
        for (has_weather, weather, expected) in cases {
            let time = set_time_payload(GameTime(0), &WorldClocks::default(), true);
            let mut events = Vec::new();
            level_info_packets(
                PlayerSession(1),
                LevelInfo::new(time, weather, has_weather, None),
                |packet| {
                    if let PacketPayload::GameEvent(ClientboundGameEvent { game_event }) =
                        packet.data
                    {
                        events.push(game_event);
                    }
                },
            );
            assert_eq!(
                events, expected,
                "has_weather={has_weather} weather={weather:?}"
            );
        }
    }
}
