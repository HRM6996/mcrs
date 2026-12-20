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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraMedium {
    #[default]
    Air,
    Water,
    Lava,
    PowderSnow,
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
        let (color, environmental, environmental_scale, sky_end, cloud_end) = match inputs.medium {
            CameraMedium::Lava => {
                let ramp = liquid_ramp(inputs, CameraMedium::Lava);
                (LAVA_FOG_COLOR, ramp, 1.0, ramp.end, ramp.end)
            }
            CameraMedium::PowderSnow => {
                let ramp = liquid_ramp(inputs, CameraMedium::PowderSnow);
                (POWDER_SNOW_FOG_COLOR, ramp, 1.0, ramp.end, ramp.end)
            }
            CameraMedium::Water => {
                let ramp = FogRamp {
                    start: inputs.water_fog_start_distance,
                    end: inputs.water_fog_end_distance * inputs.underwater_vision.max(0.25),
                };
                (water_color(inputs), ramp, 1.0, ramp.end, ramp.end)
            }
            CameraMedium::Air => {
                let color = void_darkness(air_color(inputs), inputs);
                let q = if inputs.rain_fog_factor.is_finite() {
                    inputs.rain_fog_factor.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (env, env_scale) =
                    if inputs.fog_end_distance > MAX_ENVIRONMENTAL_FOG_END && q == 0.0 {
                        (FogRamp::NONE, 0.0)
                    } else {
                        let start = inputs.fog_start_distance - 160.0 * q;
                        let end = (inputs.fog_end_distance - 256.0 * q)
                            .max(inputs.fog_end_distance.min(96.0));
                        let scale = if inputs.fog_end_distance > MAX_ENVIRONMENTAL_FOG_END {
                            q
                        } else {
                            1.0
                        };
                        (FogRamp { start, end }, scale)
                    };
                let cloud_end = BLOCKS_PER_CHUNK * f32::from(inputs.cloud_distance);
                (
                    color,
                    env,
                    env_scale,
                    render_end.min(inputs.sky_fog_end_distance),
                    cloud_end.min(inputs.cloud_fog_end_distance),
                )
            }
        };
        Self {
            color,
            environmental,
            environmental_scale,
            render_distance,
            sky_end,
            cloud_end,
        }
    }
}

fn liquid_ramp(inputs: &FogInputs, medium: CameraMedium) -> FogRamp {
    if inputs.spectator {
        return FogRamp {
            start: -8.0,
            end: 8.0 * f32::from(inputs.render_distance),
        };
    }
    match medium {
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
    let amount = ((onset + inputs.min_y - inputs.camera_y) / onset).clamp(0.0, 1.0);
    if amount > 0.0 {
        let factor = (1.0 - amount) * (1.0 - amount);
        color.map(|c| c * factor)
    } else {
        color
    }
}

fn water_color(inputs: &FogInputs) -> [f32; 3] {
    let rgb = void_darkness(inputs.water_fog_color, inputs);
    let brighten = inputs.underwater_vision;
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    if max > 0.0 {
        let scale = 1.0 / max;
        rgb.map(|c| c + brighten * (c * scale - c))
    } else {
        rgb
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
