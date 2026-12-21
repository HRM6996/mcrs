use bevy::prelude::*;
use mcrs_minecraft_biome_file::BiomeFile;
use mcrs_minecraft_client_column_cache::ColumnStore;
use mcrs_minecraft_client_session::CurrentDimension;
use mcrs_minecraft_dimension_environment::environment::WeatherLevel;
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_render_frame::CameraOrigin;
use mcrs_minecraft_resource_id::Id;
use mcrs_minecraft_volume::{BiomeVolume, LightVolume};
use mcrs_voxel::BlockPos;

use crate::sky::SkyEnvironment;

const OPEN_SKY_LIGHT: u8 = 15;
const SNAP: f32 = 1e-4;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct RainFogFactor(pub(crate) f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Precipitation {
    Falls,
    None,
}

#[must_use]
pub(crate) fn rain_fog_target(rain: f32, sky_light: u8, precipitation: Precipitation) -> f32 {
    let sky = ((f32::from(sky_light.min(OPEN_SKY_LIGHT)) - 8.0) / 7.0).clamp(0.0, 1.0);
    let biome = match precipitation {
        Precipitation::Falls => 1.0,
        Precipitation::None => 0.5,
    };
    rain * sky * biome
}

#[must_use]
pub(crate) fn step_rain_fog(factor: f32, target: f32, delta_ticks: f32) -> f32 {
    let next = factor + (target - factor) * (0.2 * delta_ticks).clamp(0.0, 1.0);
    if target == 0.0 && next < SNAP {
        0.0
    } else {
        next
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct CameraCell<'w> {
    store: Option<Res<'w, ColumnStore>>,
    registries: Option<Res<'w, CurrentRegistries>>,
}

impl CameraCell<'_> {
    fn sky_light(&self, cell: BlockPos) -> u8 {
        self.store
            .as_deref()
            .and_then(|store| store.light(cell).ok())
            .map_or(OPEN_SKY_LIGHT, |light| light & 0x0f)
    }

    fn precipitation(&self, cell: BlockPos) -> Precipitation {
        let falls = self
            .store
            .as_deref()
            .and_then(|store| store.biome_at(cell).ok())
            .and_then(|id| {
                let registry = self.registries.as_deref()?.registry::<BiomeFile>()?;
                registry.get(Id::checked(id, registry.len())?)
            })
            .is_none_or(|biome| biome.has_precipitation);
        if falls {
            Precipitation::Falls
        } else {
            Precipitation::None
        }
    }
}

type DimensionWeather<'w, 's> =
    Option<Single<'w, 's, &'static WeatherLevel, With<CurrentDimension>>>;

fn rain(environment: &SkyEnvironment, weather: Option<&WeatherLevel>) -> f32 {
    environment
        .weather(weather.copied().unwrap_or_default())
        .rain
}

pub(crate) fn rain_fog_moves(
    environment: Res<SkyEnvironment>,
    weather: DimensionWeather,
    factor: Res<RainFogFactor>,
) -> bool {
    rain(&environment, weather.as_deref().copied()) != 0.0 || factor.0 != 0.0
}

pub(crate) fn smooth_rain_fog(
    time: Option<Res<Time>>,
    fixed: Option<Res<Time<Fixed>>>,
    environment: Res<SkyEnvironment>,
    weather: DimensionWeather,
    origin: Res<CameraOrigin>,
    cell: CameraCell,
    mut factor: ResMut<RainFogFactor>,
) {
    let delta_ticks = match (time.as_deref(), fixed.as_deref()) {
        (Some(time), Some(fixed)) if fixed.timestep().as_secs_f32() > 0.0 => {
            time.delta_secs() / fixed.timestep().as_secs_f32()
        }
        _ => 0.0,
    };
    let at = BlockPos::from(origin.eye());
    let rain = rain(&environment, weather.as_deref().copied());
    let target = rain_fog_target(rain, cell.sky_light(at), cell.precipitation(at));
    factor.set_if_neq(RainFogFactor(step_rain_fog(factor.0, target, delta_ticks)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_follows_sky_light_and_precipitation() {
        for (name, rain, sky_light, precipitation, expected) in [
            ("CFOG-ENV-002 open sky", 1.0, 15, Precipitation::Falls, 1.0),
            (
                "CFOG-ENV-002 light 11",
                1.0,
                11,
                Precipitation::Falls,
                3.0 / 7.0,
            ),
            ("CFOG-ENV-002 light 8", 1.0, 8, Precipitation::Falls, 0.0),
            ("CFOG-ENV-002 desert", 1.0, 15, Precipitation::None, 0.5),
            ("CFOG-ENV-002 half rain", 0.5, 15, Precipitation::Falls, 0.5),
        ] {
            let target = rain_fog_target(rain, sky_light, precipitation);
            assert!((target - expected).abs() <= 1e-6, "{name}: {target}");
        }
    }

    #[test]
    fn the_factor_approaches_the_target_with_a_five_tick_time_constant() {
        for (name, start, target, delta_ticks, steps, low, high) in [
            ("CFOG-ENV-002 one tick", 0.0, 1.0, 1.0, 1, 0.2, 0.2),
            ("CFOG-ENV-002 long frame", 0.0, 0.5, 10.0, 1, 0.5, 0.5),
            ("CFOG-ENV-002 20 ticks", 0.0, 1.0, 1.0, 20, 0.98, 1.0),
            ("snap to 0 after the rain", 1.0, 0.0, 1.0, 50, 0.0, 0.0),
            ("no time passes", 0.3, 1.0, 0.0, 1, 0.3, 0.3),
        ] {
            let mut factor = start;
            for _ in 0..steps {
                factor = step_rain_fog(factor, target, delta_ticks);
            }
            assert!(
                factor >= low - 1e-6 && factor <= high + 1e-6,
                "{name}: {factor} outside [{low}, {high}]"
            );
        }
    }
}
