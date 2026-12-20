use mcrs_minecraft_numeric as numeric;

const BLOCKS_PER_CHUNK: f32 = 16.0;
const SUNRISE_MIN_RENDER_DISTANCE: u8 = 4;
const RAIN_DARKNESS: [f32; 3] = [0.5, 0.5, 0.4];
const THUNDER_DARKNESS: f32 = 0.5;
const SKY_TERM_CHUNKS: f32 = 32.0;
const SKY_TERM_LOW_END: f32 = 0.25;
const SKY_TERM_EXPONENT: f64 = 0.25;
const MAX_ENVIRONMENTAL_FOG_END: f32 = 512.0;
const DEFAULT_WATER_FOG_COLOR: [f32; 3] = [5.0 / 255.0, 5.0 / 255.0, 51.0 / 255.0];
const LAVA_FOG_COLOR: [f32; 3] = [153.0 / 255.0, 25.0 / 255.0, 0.0];
const POWDER_SNOW_FOG_COLOR: [f32; 3] = [159.0 / 255.0, 187.0 / 255.0, 204.0 / 255.0];
const BLINDNESS_FOG_END: f32 = 5.0;
const BLINDNESS_FADE_TICKS: f32 = 20.0;
const BLINDNESS_START_FACTOR: f32 = 0.25;
const BLINDNESS_SKY_FACTOR: f32 = 0.8;
const DARKNESS_FOG_END: f32 = 15.0;
const DARKNESS_START_FACTOR: f32 = 0.75;
const FIRE_RESISTANCE_LAVA_FOG: FogRamp = FogRamp {
    start: 0.0,
    end: 5.0,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMedium {
    #[default]
    Air,
    Water,
    Lava,
    PowderSnow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectRemaining {
    Ticks(u32),
    Infinite,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkyDraw {
    #[default]
    Drawn,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogInputs {
    pub medium: CameraMedium,
    pub spectator: bool,
    pub fog_color: [f32; 3],
    pub sky_color: [f32; 3],
    pub sunrise_color: [f32; 3],
    pub sunrise_alpha: f32,
    pub sun_angle: f32,
    pub fog_start_distance: f32,
    pub fog_end_distance: f32,
    pub sky_fog_end_distance: f32,
    pub cloud_fog_end_distance: f32,
    pub water_fog_color: [f32; 3],
    pub water_fog_start_distance: f32,
    pub water_fog_end_distance: f32,
    pub underwater_vision: f32,
    pub render_distance: u8,
    pub cloud_distance: u8,
    pub view_east: f32,
    pub rain_level: f32,
    pub thunder_level: f32,
    pub rain_fog_factor: f32,
    pub camera_y: f32,
    pub min_y: f32,
    pub flat: bool,
    pub blindness: Option<EffectRemaining>,
    pub darkness: Option<f32>,
    pub night_vision: Option<f32>,
    pub fire_resistance: bool,
}

impl Default for FogInputs {
    fn default() -> Self {
        Self {
            medium: CameraMedium::Air,
            spectator: false,
            fog_color: [0.0; 3],
            sky_color: [0.0; 3],
            sunrise_color: [0.0; 3],
            sunrise_alpha: 0.0,
            sun_angle: 0.0,
            fog_start_distance: 0.0,
            fog_end_distance: 0.0,
            sky_fog_end_distance: 0.0,
            cloud_fog_end_distance: 0.0,
            water_fog_color: DEFAULT_WATER_FOG_COLOR,
            water_fog_start_distance: -8.0,
            water_fog_end_distance: 96.0,
            underwater_vision: 0.0,
            render_distance: 0,
            cloud_distance: 0,
            view_east: 0.0,
            rain_level: 0.0,
            thunder_level: 0.0,
            rain_fog_factor: 0.0,
            camera_y: 0.0,
            min_y: f32::NEG_INFINITY,
            flat: false,
            blindness: None,
            darkness: None,
            night_vision: None,
            fire_resistance: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FogRamp {
    pub start: f32,
    pub end: f32,
}

impl FogRamp {
    pub const NONE: Self = Self {
        start: f32::MAX,
        end: f32::MAX,
    };
}

#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogParameters {
    pub color: [f32; 3],
    pub environmental: FogRamp,
    pub environmental_scale: f32,
    pub render_distance: FogRamp,
    pub sky_end: f32,
    pub cloud_end: f32,
    pub sky: SkyDraw,
}

impl FogParameters {
    #[must_use]
    pub fn from_inputs(inputs: &FogInputs) -> Self {
        let render_end = BLOCKS_PER_CHUNK * f32::from(inputs.render_distance);
        let render_length = (render_end / 10.0).clamp(4.0, 64.0);
        let render_distance = FogRamp {
            start: render_end - render_length,
            end: render_end,
        };
        let color = brighten(base_color(inputs), inputs);
        let Distances {
            environmental,
            environmental_scale,
            sky_end,
            cloud_end,
        } = distances(inputs, render_end);
        let sky = match (inputs.medium, inputs.blindness, inputs.darkness) {
            (CameraMedium::Lava | CameraMedium::PowderSnow, _, _)
            | (_, Some(_), _)
            | (_, _, Some(_)) => SkyDraw::Hidden,
            _ => SkyDraw::Drawn,
        };
        Self {
            color,
            environmental,
            environmental_scale,
            render_distance,
            sky_end,
            cloud_end,
            sky,
        }
    }
}

fn base_color(inputs: &FogInputs) -> [f32; 3] {
    match inputs.medium {
        CameraMedium::Lava => LAVA_FOG_COLOR,
        CameraMedium::PowderSnow => POWDER_SNOW_FOG_COLOR,
        CameraMedium::Water => void_darkness(inputs.water_fog_color, inputs),
        CameraMedium::Air => void_darkness(air_color(inputs), inputs),
    }
}

fn brighten(color: [f32; 3], inputs: &FogInputs) -> [f32; 3] {
    let max = color[0].max(color[1]).max(color[2]);
    let scale = 1.0 / max;
    match inputs.medium {
        CameraMedium::Water if max > 0.0 => {
            lerp(inputs.underwater_vision, color, color.map(|c| c * scale))
        }
        CameraMedium::Water => color,
        CameraMedium::Air | CameraMedium::Lava | CameraMedium::PowderSnow => {
            match (inputs.night_vision, inputs.darkness) {
                (Some(strength), None) if color.iter().all(|&c| c != 0.0) => {
                    lerp(strength, color, color.map(|c| c * scale))
                }
                _ => color,
            }
        }
    }
}

struct Distances {
    environmental: FogRamp,
    environmental_scale: f32,
    sky_end: f32,
    cloud_end: f32,
}

impl Distances {
    const fn unscaled(environmental: FogRamp, end: f32) -> Self {
        Self {
            environmental,
            environmental_scale: 1.0,
            sky_end: end,
            cloud_end: end,
        }
    }
}

fn distances(inputs: &FogInputs, render_end: f32) -> Distances {
    match (inputs.medium, inputs.blindness, inputs.darkness) {
        (CameraMedium::Lava | CameraMedium::PowderSnow, _, _) => {
            let ramp = liquid_ramp(inputs);
            Distances::unscaled(ramp, ramp.end)
        }
        (_, Some(remaining), _) => {
            let end = match remaining {
                EffectRemaining::Infinite => BLINDNESS_FOG_END,
                EffectRemaining::Ticks(ticks) => {
                    let t = (ticks as f32 / BLINDNESS_FADE_TICKS).min(1.0);
                    numeric::lerp(t, render_end, BLINDNESS_FOG_END)
                }
            };
            let ramp = FogRamp {
                start: BLINDNESS_START_FACTOR * end,
                end,
            };
            let sky = BLINDNESS_SKY_FACTOR * end;
            Distances::unscaled(ramp, sky)
        }
        (_, None, Some(blend)) => {
            let end = numeric::lerp(blend, render_end, DARKNESS_FOG_END);
            let ramp = FogRamp {
                start: DARKNESS_START_FACTOR * end,
                end,
            };
            Distances::unscaled(ramp, end)
        }
        (CameraMedium::Water, None, None) => {
            let ramp = FogRamp {
                start: inputs.water_fog_start_distance,
                end: inputs.water_fog_end_distance * inputs.underwater_vision.max(0.25),
            };
            Distances::unscaled(ramp, ramp.end)
        }
        (CameraMedium::Air, None, None) => air_distances(inputs, render_end),
    }
}

fn air_distances(inputs: &FogInputs, render_end: f32) -> Distances {
    let q = if inputs.rain_fog_factor.is_finite() {
        inputs.rain_fog_factor.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (env, env_scale) = if inputs.fog_end_distance > MAX_ENVIRONMENTAL_FOG_END && q == 0.0 {
        (FogRamp::NONE, 0.0)
    } else {
        let start = inputs.fog_start_distance - 160.0 * q;
        let end = (inputs.fog_end_distance - 256.0 * q).max(inputs.fog_end_distance.min(96.0));
        let scale = if inputs.fog_end_distance > MAX_ENVIRONMENTAL_FOG_END {
            q
        } else {
            1.0
        };
        (FogRamp { start, end }, scale)
    };
    let cloud_end = BLOCKS_PER_CHUNK * f32::from(inputs.cloud_distance);
    Distances {
        environmental: env,
        environmental_scale: env_scale,
        sky_end: render_end.min(inputs.sky_fog_end_distance),
        cloud_end: cloud_end.min(inputs.cloud_fog_end_distance),
    }
}

fn liquid_ramp(inputs: &FogInputs) -> FogRamp {
    if inputs.spectator {
        return FogRamp {
            start: -8.0,
            end: 8.0 * f32::from(inputs.render_distance),
        };
    }
    match inputs.medium {
        CameraMedium::Lava if inputs.fire_resistance => FIRE_RESISTANCE_LAVA_FOG,
        CameraMedium::Lava => FogRamp {
            start: 0.25,
            end: 1.0,
        },
        _ => FogRamp {
            start: 0.0,
            end: 2.0,
        },
    }
}

fn void_darkness(color: [f32; 3], inputs: &FogInputs) -> [f32; 3] {
    let onset = if inputs.flat { 1.0 } else { 32.0 };
    let void = ((onset + inputs.min_y - inputs.camera_y) / onset).clamp(0.0, 1.0);
    let amount = match (inputs.blindness, inputs.darkness) {
        (Some(EffectRemaining::Infinite), _) => 1.0,
        (Some(EffectRemaining::Ticks(ticks)), _) if ticks as f32 >= BLINDNESS_FADE_TICKS => 1.0,
        (Some(EffectRemaining::Ticks(ticks)), _) => (ticks as f32 / BLINDNESS_FADE_TICKS).max(void),
        (None, Some(blend)) => blend.max(void),
        (None, None) => void,
    };
    if amount > 0.0 {
        let factor = (1.0 - amount) * (1.0 - amount);
        color.map(|c| c * factor)
    } else {
        color
    }
}

fn air_color(inputs: &FogInputs) -> [f32; 3] {
    let mut color = inputs.fog_color;
    if inputs.render_distance >= SUNRISE_MIN_RENDER_DISTANCE {
        let sun_east: f32 = if libm::sinf(inputs.sun_angle.to_radians()) > 0.0 {
            -1.0
        } else {
            1.0
        };
        let toward_sun = sun_east * inputs.view_east;
        if toward_sun > 0.0 && inputs.sunrise_alpha > 0.0 {
            color = lerp(
                toward_sun * inputs.sunrise_alpha,
                color,
                inputs.sunrise_color,
            );
        }
    }
    let mut sky = inputs.sky_color;
    if inputs.rain_level > 0.0 {
        sky = darken(sky, RAIN_DARKNESS.map(|d| 1.0 - d * inputs.rain_level));
    }
    if inputs.thunder_level > 0.0 {
        sky = darken(sky, [1.0 - THUNDER_DARKNESS * inputs.thunder_level; 3]);
    }
    let chunks =
        (inputs.sky_fog_end_distance / BLOCKS_PER_CHUNK).min(f32::from(inputs.render_distance));
    let progress = (chunks / SKY_TERM_CHUNKS).clamp(0.0, 1.0);
    let base = SKY_TERM_LOW_END + progress * (1.0 - SKY_TERM_LOW_END);
    lerp(
        1.0 - libm::pow(f64::from(base), SKY_TERM_EXPONENT) as f32,
        color,
        sky,
    )
}

fn lerp(amount: f32, from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let mut color = from;
    for (channel, target) in color.iter_mut().zip(to) {
        *channel += amount * (target - *channel);
    }
    color
}

fn darken(color: [f32; 3], factors: [f32; 3]) -> [f32; 3] {
    let mut darker = color;
    for (channel, factor) in darker.iter_mut().zip(factors) {
        *channel = (*channel * factor).clamp(0.0, 1.0);
    }
    darker
}
