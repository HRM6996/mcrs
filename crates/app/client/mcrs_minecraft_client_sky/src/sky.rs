use bevy::asset::{AssetPath, RenderAssetUsages};
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use bevy::render::{Extract, ExtractSchedule, MainWorld, RenderApp};
use bevy::transform::TransformSystems;
use core::mem;
use core::time::Duration;
use mcrs_minecraft_client_session::{CurrentDimension, SessionSet, session_boundary};
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_resource_id::Id;

use crate::sky_state::{SkyFrame, SkyKey, SkyStacks, SkyTime, SkyValues};
use mcrs_minecraft_dimension_environment::dimension_type::DimensionTypeFile;
use mcrs_minecraft_dimension_environment::environment::{
    DimensionAttributes, EnvironmentContext, WeatherLevel,
};
use mcrs_minecraft_environment::{WorldClock, WorldClocks};
use mcrs_minecraft_environment_attribute::MoonPhase;
use mcrs_minecraft_environment_key::registry_keys::WorldClock as WorldClockKey;

use crate::rain_fog::{RainFogFactor, smooth_rain_fog};
use mcrs_minecraft_client_camera::{
    CameraMedium, EyeInWater, PlayerCamera, UnderwaterVisionTicks, underwater_vision,
};
use mcrs_minecraft_client_mob_effect::{DarknessBlend, night_vision_strength};
use mcrs_minecraft_client_session::Player;
use mcrs_minecraft_entity_visual::ServerTicking;
use mcrs_minecraft_fog::{CameraMedium as Medium, EffectRemaining, FogInputs, SkyDraw};
use mcrs_minecraft_game_mode::{GameMode, PlayerGameMode};
use mcrs_minecraft_mob_effect::{ActiveEffects, EffectDuration};
use mcrs_minecraft_mob_effect_key::mob_effect_keys::MobEffect;
use mcrs_minecraft_render::sky::{ExtractedSky, SkyDrawsOnly, SkyEffects, SkyRenderPlugin};
use mcrs_minecraft_render_frame::CameraOrigin;
use mcrs_minecraft_render_layout::SkyUniform;
use mcrs_minecraft_render_terrain::{RenderDistance, WorldFog};
use mcrs_minecraft_resource_set::vanilla_source;

const SUN: &str = "minecraft/textures/environment/celestial/sun.png";

fn celestial_paths() -> impl Iterator<Item = String> {
    std::iter::once(SUN.to_owned()).chain(MoonPhase::ALL.iter().map(|phase| {
        format!(
            "minecraft/textures/environment/celestial/moon/{}.png",
            phase.name()
        )
    }))
}

const CLOUD_LAYERS: [&str; 1] = ["minecraft/textures/environment/clouds.png"];

#[derive(Resource)]
struct SkySources {
    celestials: Vec<Handle<Image>>,
    clouds: Vec<Handle<Image>>,
}

impl SkySources {
    fn handles(&self) -> impl Iterator<Item = &Handle<Image>> {
        self.celestials.iter().chain(&self.clouds)
    }
}

#[derive(Resource)]
pub struct SkyTextures {
    pub celestials: Handle<Image>,
    pub clouds: Handle<Image>,
}

pub struct SkyPlugin<S> {
    pub ready: S,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clouds {
    Off,
    #[default]
    On,
}

impl From<bool> for Clouds {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

impl<S: States> Plugin for SkyPlugin<S> {
    fn build(&self, app: &mut App) {
        app.init_resource::<SkyFrame>()
            .init_resource::<RainFogFactor>()
            .init_resource::<PreviousClockTicks>()
            .init_resource::<Clouds>()
            .init_resource::<WorldFog>()
            .init_resource::<RenderDistance>()
            .add_plugins(SkyRenderPlugin)
            .add_systems(OnEnter(self.ready.clone()), request_sources)
            .add_systems(
                Update,
                assemble_arrays.run_if(
                    resource_exists::<SkySources>.and_then(on_message::<AssetEvent<Image>>),
                ),
            )
            .add_systems(
                Update,
                (
                    clear_sky.in_set(SessionSet::Clear).run_if(session_boundary),
                    build_sky_environment
                        .after(SessionSet::Derive)
                        .run_if(resource_exists::<CurrentRegistries>),
                ),
            )
            .add_systems(
                PostUpdate,
                (
                    clear_world_fog.run_if(resource_removed::<SkyEnvironment>),
                    smooth_rain_fog.run_if(
                        resource_exists::<SkyEnvironment>
                            .and_then(resource_exists::<CameraOrigin>)
                            .and_then(any_with_component::<PlayerCamera>),
                    ),
                    evaluate_sky.run_if(resource_exists::<SkyEnvironment>),
                )
                    .chain()
                    .after(TransformSystems::Propagate),
            );
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, extract_sky.run_if(sky_extract_due));
        }
    }
}

const CLOUD_DISTANCE: u8 = 128;

const OCCLUDER_ANGLES: [f32; 2] = [-1.0, -8.0];
const OCCLUDER_ANGLES_BELOW_MIN_Y: [f32; 2] = [15.0, 10.0];
const OCCLUDER_ANGLES_UNDERWATER: [f32; 2] = [40.0, 20.0];

const CLOUD_BLOCKS_PER_TICK: f64 = 0.030000001;

const BLOCK_LIGHT_FACTOR: f32 = 1.4;

const CLOUD_DRIFT_SPAN: f64 = 4096.0 * 12.0;

#[derive(Resource)]
pub struct SkyEnvironment {
    attributes: DimensionAttributes,
    stacks: SkyStacks,
    key: SkyKey,
    clock: Option<Id<WorldClockKey>>,
    min_y: f32,
    flat: bool,
}

impl SkyEnvironment {
    fn compile(
        attributes: DimensionAttributes,
        clock: Option<Id<WorldClockKey>>,
        min_y: f32,
    ) -> Self {
        SkyEnvironment {
            stacks: SkyStacks::compile(&attributes),
            key: SkyKey::of(&attributes),
            attributes,
            clock,
            min_y,
        }
    }

    pub fn key(&self) -> SkyKey {
        self.key
    }

    fn drift(&self, clocks: &WorldClocks) -> f32 {
        cloud_drift(
            self.clock
                .and_then(|clock| clocks.get(clock))
                .map_or(0.0, |state| {
                    state.total_ticks as f64 + f64::from(state.partial_tick)
                }),
        )
    }

    fn weather(&self, weather: WeatherLevel) -> WeatherLevel {
        if self.attributes.can_have_weather() {
            weather
        } else {
            WeatherLevel::default()
        }
    }

    pub fn uniform(&self, frame: &SkyFrame, medium: Medium, drift: f32) -> SkyUniform {
        let color = |attribute| self.value(frame, attribute).color();
        let sunrise = color(EnvironmentAttribute::VisualSunriseSunsetColor);
        let cloud = color(EnvironmentAttribute::VisualCloudColor);
        let [occluder_low, occluder_high] = if frame.camera_below(self.min_y) {
            OCCLUDER_ANGLES_BELOW_MIN_Y
        } else if medium == Medium::Water {
            OCCLUDER_ANGLES_UNDERWATER
        } else {
            OCCLUDER_ANGLES
        };
        SkyUniform {
            disc: raw(values.sky_color, 0.0),
            sunrise: rgba(sunrise, alpha(sunrise)),
            angles: [
                values.sun_angle.to_radians(),
                values.moon_angle.to_radians(),
                values.star_angle.to_radians(),
                Srgba::gamma_function(values.star_brightness),
            ],
            moon: [1.0 + values.moon_phase, 1.0 - view.weather.rain, 0.0, 0.0],
            fog: Vec3::from_array(view.fog.color)
                .extend(view.fog.sky_end)
                .to_array(),
            cloud_color: rgba(cloud, alpha(cloud)),
            cloud: [values.cloud_height, view.drift, view.fog.cloud_end, 0.0],
            sky_light: raw(values.sky_light_color, values.sky_light_factor),
            block_light: raw(values.block_light_tint, BLOCK_LIGHT_FACTOR),
            ambient: raw(values.ambient_light_color, 0.0),
            occluder: [occluder_low, occluder_high, values.has_sky_occluder, 0.0],
        }
    }
}

    fn fog_inputs(&self, frame: &SkyFrame, view: FogView) -> FogInputs {
        let color = |attribute| self.value(frame, attribute).color();
        let sunrise = color(EnvironmentAttribute::VisualSunriseSunsetColor);
        FogInputs {
            medium: view.medium,
            spectator: view.spectator,
            fog_color: rgb(color(EnvironmentAttribute::VisualFogColor)).to_array(),
            sky_color: rgb(color(EnvironmentAttribute::VisualSkyColor)).to_array(),
            sunrise_color: rgb(sunrise).to_array(),
            sunrise_alpha: alpha(sunrise),
            sun_angle: self.scalar(frame, EnvironmentAttribute::VisualSunAngle),
            fog_start_distance: self.scalar(frame, EnvironmentAttribute::VisualFogStartDistance),
            fog_end_distance: self.scalar(frame, EnvironmentAttribute::VisualFogEndDistance),
            sky_fog_end_distance: self.scalar(frame, EnvironmentAttribute::VisualSkyFogEndDistance),
            cloud_fog_end_distance: self
                .scalar(frame, EnvironmentAttribute::VisualCloudFogEndDistance),
            water_fog_color: rgb(color(EnvironmentAttribute::VisualWaterFogColor)).to_array(),
            water_fog_start_distance: self
                .scalar(frame, EnvironmentAttribute::VisualWaterFogStartDistance),
            water_fog_end_distance: self
                .scalar(frame, EnvironmentAttribute::VisualWaterFogEndDistance),
            underwater_vision: view.underwater_vision,
            render_distance: view.render_distance,
            cloud_distance: CLOUD_DISTANCE,
            view_east: view.view_east,
            rain_level: frame.rain,
            thunder_level: frame.thunder * frame.rain,
            rain_fog_factor: view.rain_fog_factor,
            camera_y: view.camera_y,
            min_y: self.min_y,
            flat: self.flat,
            blindness: view.effects.blindness,
            darkness: view.effects.darkness,
            night_vision: view.effects.night_vision,
            fire_resistance: view.effects.fire_resistance,
        }
    }
}

fn clear_sky(mut commands: Commands) {
    commands.remove_resource::<SkyEnvironment>();
    commands.remove_resource::<SkyFrame>();
}

fn clear_world_fog(mut fog: ResMut<WorldFog>) {
    fog.set_if_neq(WorldFog::default());
}

fn build_sky_environment(
    current: Single<&CurrentDimension, Changed<CurrentDimension>>,
    registries: Res<CurrentRegistries>,
    mut commands: Commands,
) {
    let (Some(dimension_types), Some(world_clocks)) = (
        registries.registry::<DimensionTypeFile>(),
        registries.registry::<WorldClock>(),
    ) else {
        error!("the registries hold no dimension types to draw a sky from");
        return;
    };
    let CurrentDimension {
        key: dimension,
        dimension_type,
        is_flat,
    } = &**current;
    let type_id = Id::checked(dimension_type.number(), dimension_types.len());
    let file = type_id.and_then(|id| dimension_types.get(id));
    let clock = file.and_then(|file| file.default_clock);
    let min_y = file.map_or(f32::MIN, |file| file.min_y as f32);
    let environment =
        match DimensionAttributes::of_dimension(&registries, dimension, *dimension_type) {
            Ok(attributes) => SkyEnvironment::compile(attributes, clock, min_y),
            Err(error) => {
                error!(%dimension, %error, "no environment to draw a sky from");
                commands.remove_resource::<SkyEnvironment>();
                commands.remove_resource::<SkyFrame>();
                return;
            }
        };
    let key = environment.key();

    info!(
        %dimension,
        dimension_type = ?type_id.and_then(|id| dimension_types.name(id)).map(ToString::to_string),
        skybox = ?key.skybox,
        effects = ?key.effects,
        draws = key.draws(),
        clock = ?clock
            .and_then(|clock| Id::checked(clock.number(), world_clocks.len()))
            .and_then(|clock| world_clocks.name(clock))
            .map(ToString::to_string),
        "built the sky environment"
    );
    commands.insert_resource(SkyEnvironment {
        attributes,
        layout,
        statics,
        clock,
        min_y,
        flat: *is_flat,
    });
}

#[derive(Default)]
struct TickHistory {
    tick: Duration,
    previous: Vec<i64>,
    current: Vec<i64>,
}

impl TickHistory {
    fn follow(&mut self, tick: Duration, environment: &Res<SkyEnvironment>, clocks: &WorldClocks) {
        if tick != self.tick {
            self.tick = tick;
            mem::swap(&mut self.previous, &mut self.current);
        }
        environment
            .attributes
            .clock_ticks(clocks, &mut self.current);
        if environment.is_changed() || self.previous.len() != self.current.len() {
            self.previous.clone_from(&self.current);
        }
    }

    fn time(&self, partial: f32) -> SkyTime<'_> {
        SkyTime {
            previous: EnvironmentContext {
                ticks: &self.previous,
            },
            current: EnvironmentContext {
                ticks: &self.current,
            },
            partial,
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct FrameClocks<'w> {
    clocks: Res<'w, WorldClocks>,
    fixed: Option<Res<'w, Time<Fixed>>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FogView {
    medium: Medium,
    spectator: bool,
    underwater_vision: f32,
    render_distance: u8,
    view_east: f32,
    rain_fog_factor: f32,
    camera_y: f32,
    effects: FogEffects,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct FogEffects {
    blindness: Option<EffectRemaining>,
    darkness: Option<f32>,
    night_vision: Option<f32>,
    fire_resistance: bool,
}

impl FogEffects {
    fn of(effects: &ActiveEffects, blend: Option<&DarknessBlend>, partial_tick: f32) -> Self {
        let remaining = |kind| {
            effects.get(kind).map(|effect| match effect.duration {
                EffectDuration::Ticks(ticks) => EffectRemaining::Ticks(ticks),
                EffectDuration::Infinite => EffectRemaining::Infinite,
            })
        };
        Self {
            blindness: remaining(MobEffect::Blindness),
            darkness: effects
                .get(MobEffect::Darkness)
                .and(blend)
                .map(|blend| blend.at(partial_tick)),
            night_vision: effects
                .get(MobEffect::NightVision)
                .map(|effect| night_vision_strength(effect.duration, partial_tick)),
            fire_resistance: effects.get(MobEffect::FireResistance).is_some(),
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Viewer<'w, 's> {
    camera: Single<'w, 's, (&'static GlobalTransform, &'static CameraMedium), With<PlayerCamera>>,
    player: Option<
        Single<
            'w,
            's,
            (
                &'static UnderwaterVisionTicks,
                &'static EyeInWater,
                Option<&'static PlayerGameMode>,
                Option<&'static ActiveEffects>,
                Option<&'static DarknessBlend>,
            ),
            With<Player>,
        >,
    >,
    ticking: Option<Res<'w, ServerTicking>>,
    rain_fog: Res<'w, RainFogFactor>,
    render_distance: Res<'w, RenderDistance>,
}

impl Viewer<'_, '_> {
    fn position(&self) -> Vec3 {
        let (camera, _) = *self.camera;
        camera.translation()
    }

    fn view(&self, partial_tick: f32) -> FogView {
        let (camera, medium) = *self.camera;
        let partial_tick = if self
            .ticking
            .as_deref()
            .is_some_and(|ticking| ticking.frozen)
        {
            1.0
        } else {
            partial_tick
        };
        let (underwater, spectator, effects) = self.player.as_deref().map_or(
            (0.0, false, FogEffects::default()),
            |(ticks, in_water, game_mode, effects, blend)| {
                (
                    underwater_vision(ticks.0, **in_water),
                    game_mode.is_some_and(|mode| mode.0 == GameMode::Spectator),
                    effects.map_or(FogEffects::default(), |effects| {
                        FogEffects::of(effects, *blend, partial_tick)
                    }),
                )
            },
        );
        FogView {
            medium: medium.0,
            spectator,
            underwater_vision: underwater,
            render_distance: self.render_distance.0,
            view_east: camera.forward().x,
            rain_fog_factor: self.rain_fog.0,
            camera_y: camera.translation().y,
            effects,
        }
    }
}

#[cfg_attr(
    mcrs_lint,
    expect(
        mcrs::alloc_in_tick,
        reason = "the lint counts the clone of the AttributeValue base value of each sky attribute; the sky fields are colors and floats and never hold a heap variant"
    )
)]
#[cfg_attr(mcrs_lint, mcrs::alloc_sites(5))]
fn evaluate_sky(
    environment: Res<SkyEnvironment>,
    frame_clocks: FrameClocks,
    viewer: Viewer,
    weather: Res<WeatherLevel>,
    mut frame: ResMut<SkyFrame>,
    clear: ResMut<ClearColor>,
    mut world_fog: ResMut<WorldFog>,
    mut history: Local<TickHistory>,
) {
    environment
        .attributes
        .clock_ticks(&frame_clocks.clocks, &mut ticks);
    let previous = &frame_clocks.previous.0;
    let previous_ticks: &[i64] = if previous.len() == ticks.len() {
        previous
    } else {
        &ticks
    };
    let time = SkyTime {
        previous: EnvironmentContext {
            ticks: previous_ticks,
        },
        current: EnvironmentContext { ticks: &ticks },
        partial: frame_clocks
            .fixed
            .as_deref()
            .map_or(1.0, Time::overstep_fraction),
    };
    environment.layout.evaluate(
        &environment.attributes,
        &time,
        viewer.position(),
        *weather,
        &mut frame,
    );
    let inputs = environment.fog_inputs(&frame, viewer.view(time.partial));
    let fog = frame.derive_fog(&inputs);
    let [red, green, blue] = fog.color;
    clear
        .map_unchanged(|clear| &mut clear.0)
        .set_if_neq(Color::srgb(red, green, blue));
    world_fog.set_if_neq(WorldFog {
        color: fog.color,
        environmental: fog.environmental,
        environmental_scale: fog.environmental_scale,
        render_distance: fog.render_distance,
    });
    let view = SkyView {
        camera_y: camera.translation().y,
        weather,
        fog,
        drift: environment.drift(&frame_clocks.clocks),
    };
    frame.set_if_neq(SkyFrame {
        uniform: environment.uniform(&values, &view),
        effects: environment.key.effects,
    });
}

fn sky_extract_due(main: Res<MainWorld>, extracted: Option<Res<ExtractedSky>>) -> bool {
    let Some(frame) = main.get_resource_ref::<SkyFrame>() else {
        return extracted.is_some();
    };
    frame.is_changed()
        || main
            .get_resource_ref::<SkyTextures>()
            .is_some_and(|textures| textures.is_changed())
        || main
            .get_resource_ref::<Clouds>()
            .is_some_and(|clouds| clouds.is_changed())
        || main
            .get_resource_ref::<SkyDrawsOnly>()
            .is_some_and(|only| only.is_changed())
}

fn extract_sky(
    mut commands: Commands,
    sources: Extract<(Option<Res<SkyFrame>>, Option<Res<SkyTextures>>)>,
    only: Extract<Option<Res<SkyDrawsOnly>>>,
    clouds: Extract<Res<Clouds>>,
    camera: Extract<Query<&CameraMedium, With<PlayerCamera>>>,
    extracted: Option<ResMut<ExtractedSky>>,
) {
    let (Some(frame), Some(textures)) = (sources.0.as_ref(), sources.1.as_ref()) else {
        if extracted.is_some() {
            commands.remove_resource::<ExtractedSky>();
        }
        return;
    };
    let mut effects = frame.effects;
    if let Some(only) = only.as_ref() {
        effects &= only.0;
    }
    if **clouds == Clouds::Off {
        effects.remove(SkyEffects::CLOUDS);
    }
    if frame.fog.sky == SkyDraw::Hidden {
        effects.remove(
            SkyEffects::DISC
                | SkyEffects::TWILIGHT
                | SkyEffects::CELESTIAL
                | SkyEffects::STARS
                | SkyEffects::OCCLUDER,
        );
    }
    let sky = ExtractedSky {
        uniform: environment.uniform(
            &frame,
            camera.single().map_or(Medium::Air, |medium| medium.0),
            environment.drift(&clocks),
        ),
        effects,
        celestials: textures.celestials.id(),
        clouds: textures.clouds.id(),
    };
    match extracted {
        Some(mut extracted) => *extracted = sky,
        None => commands.insert_resource(sky),
    }
}

fn cloud_drift(ticks: f64) -> f32 {
    (ticks * CLOUD_BLOCKS_PER_TICK).rem_euclid(CLOUD_DRIFT_SPAN) as f32
}

fn rgb([red, green, blue, _]: [f32; 4]) -> Vec3 {
    Vec3::new(red, green, blue)
}

fn rgba(color: [f32; 4], w: f32) -> [f32; 4] {
    rgb(color).map(Srgba::gamma_function).extend(w).to_array()
}

fn raw(color: [f32; 4], w: f32) -> [f32; 4] {
    rgb(color).extend(w).to_array()
}

fn alpha([_, _, _, alpha]: [f32; 4]) -> f32 {
    alpha
}

fn request_sources(mut commands: Commands, asset_server: Res<AssetServer>) {
    let load = |path: String| {
        asset_server
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| {
                settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
            })
            .load(AssetPath::from(path).with_source(vanilla_source::SOURCE))
    };
    commands.insert_resource(SkySources {
        celestials: celestial_paths().map(load).collect(),
        clouds: CLOUD_LAYERS
            .iter()
            .map(|path| load((*path).to_owned()))
            .collect(),
    });
}

fn assemble_arrays(
    mut events: MessageReader<AssetEvent<Image>>,
    sources: Res<SkySources>,
    mut images: ResMut<Assets<Image>>,
    assembled: Option<Res<SkyTextures>>,
    mut created: Local<bool>,
    mut commands: Commands,
) {
    let mut touched = false;
    for event in events.read() {
        match event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                touched |= sources.handles().any(|handle| handle.id() == *id);
            }
            _ => {}
        }
    }
    if !touched || sources.handles().any(|handle| images.get(handle).is_none()) {
        return;
    }
    if *created && assembled.is_none() {
        return;
    }

    let (celestials, clouds) = match assemble(&images, &sources) {
        Ok(arrays) => arrays,
        Err(err) => {
            error!("{err}");
            return;
        }
    };

    log_array("celestials", &celestials);
    log_array("clouds", &clouds);

    if let Some(existing) =
        assembled.map(|existing| (existing.celestials.clone(), existing.clouds.clone()))
    {
        for (handle, rebuilt) in [(&existing.0, celestials), (&existing.1, clouds)] {
            if let Some(mut slot) = images.get_mut(handle) {
                *slot = rebuilt;
            } else {
                error!("the assembled sky array vanished from Assets<Image>");
            }
        }
    } else {
        commands.insert_resource(SkyTextures {
            celestials: images.add(celestials),
            clouds: images.add(clouds),
        });
        *created = true;
    }
}

fn assemble(images: &Assets<Image>, sources: &SkySources) -> Result<(Image, Image), String> {
    let mut format = None;
    let celestials = array(images, &sources.celestials, &mut format)?;
    let clouds = array(images, &sources.clouds, &mut format)?;
    let side = clouds.texture_descriptor.size.width;
    if !side.is_power_of_two() {
        return Err(format!(
            "the cloud field is {side}x{side}, and the march can only wrap a power of two"
        ));
    }
    Ok((celestials, clouds))
}

fn array(
    images: &Assets<Image>,
    handles: &[Handle<Image>],
    format: &mut Option<TextureFormat>,
) -> Result<Image, String> {
    let mut side = 0;
    let mut pixels = Vec::new();
    for handle in handles {
        let path = handle.path().map(ToString::to_string).unwrap_or_default();
        let image = images
            .get(handle)
            .ok_or_else(|| format!("{path} is not loaded"))?;
        let (width, height) = (image.width(), image.height());
        if width != height {
            return Err(format!("{path} is {width}x{height}, not square"));
        }
        if side != 0 && width != side {
            return Err(format!(
                "{path} is {width}x{width} where the layers before it were {side}x{side}"
            ));
        }
        side = width;
        let layer_format = image.texture_descriptor.format;
        let earlier_format = *format.get_or_insert(layer_format);
        if earlier_format != layer_format {
            return Err(format!(
                "{path} is {layer_format:?} where the layers before it were {earlier_format:?}"
            ));
        }
        let data = image
            .data
            .as_deref()
            .ok_or_else(|| format!("{path} kept no pixel data in the main world"))?;
        pixels.extend_from_slice(data);
    }

    let format = format.ok_or_else(|| "a layer list is never empty".to_owned())?;
    let mut array = Image::new(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: handles.len() as u32,
        },
        TextureDimension::D2,
        pixels,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    array.sampler = ImageSampler::nearest();
    if handles.len() > 1 {
        array.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..default()
        });
    }
    Ok(array)
}

fn log_array(name: &str, image: &Image) {
    let descriptor = &image.texture_descriptor;
    info!(
        name,
        layers = descriptor.size.depth_or_array_layers,
        width = descriptor.size.width,
        height = descriptor.size.height,
        format = ?descriptor.format,
        "assembled sky array"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    mod jar {
        use super::*;

        #[test]
        fn every_layer_path_names_a_file_in_the_corpus() {
            for path in celestial_paths().chain(CLOUD_LAYERS.iter().map(|p| (*p).to_owned())) {
                assert!(
                    mcrs_minecraft_resource_set::resource_set::ResourceSet::corpus()
                        .unwrap()
                        .get(&path)
                        .is_some(),
                    "{path} is missing"
                );
            }
        }
    }
}

#[cfg(test)]
mod sky_regression {
    use mcrs_minecraft_environment::ClockTime;
    use mcrs_minecraft_resource::ResourceKeyBuf;

    use super::*;
    use crate::sky_state::test_dimension;

    fn overworld() -> SkyEnvironment {
        let dimension: Dimension = read("dimension_type/overworld.json");
        let mut timelines = Vec::new();
        tagged_timelines("in_overworld", &mut timelines);
        let attributes = DimensionAttributes::build(
            &DimensionEnvironment {
                attributes: &dimension.attributes,
                skybox: dimension.skybox,
                can_have_weather: dimension.has_skylight && !dimension.has_ceiling,
            },
            &timelines.iter().collect::<Vec<_>>(),
            test_clock_count(),
        )
        .unwrap();
        let layout = SkyLayout::derive(&attributes);
        let statics = layout.constants(&attributes, &EnvironmentContext { ticks: &[] });
        SkyEnvironment {
            attributes,
            layout,
            statics,
            clock: None,
            min_y: dimension.min_y as f32,
            flat: false,
        }
    }

    fn ticks_at(attributes: &DimensionAttributes, ticks: i64) -> Vec<i64> {
        let mut clocks = WorldClocks::default();
        for clock in attributes.clocks() {
            clocks.insert(
                *clock,
                ClockTime {
                    total_ticks: ticks,
                    ..default()
                },
            );
        }
        let mut resolved = Vec::new();
        attributes.clock_ticks(&clocks, &mut resolved);
        resolved
    }

    fn packed(ticks: i64, camera: Vec3) -> SkyUniform {
        let environment = overworld();
        let resolved = ticks_at(&environment.attributes, ticks);
        let mut frame = SkyFrame::default();
        environment.layout.evaluate(
            &environment.attributes,
            &SkyTime {
                previous: EnvironmentContext { ticks: &resolved },
                current: EnvironmentContext { ticks: &resolved },
                partial: 0.0,
            },
            camera,
            WeatherLevel::default(),
            &mut frame,
        );
        environment.uniform(&frame, Medium::Air, cloud_drift(ticks as f64))
    }

    #[test]
    fn the_flat_flag_switches_void_darkness_onset_in_fog_inputs() {
        let mut environment = overworld();
        let resolved = ticks_at(&environment.attributes, 6000);
        let mut frame = SkyFrame::default();
        environment.layout.evaluate(
            &environment.attributes,
            &SkyTime {
                previous: EnvironmentContext { ticks: &resolved },
                current: EnvironmentContext { ticks: &resolved },
                partial: 0.0,
            },
            Vec3::new(0.0, -50.0, 0.0),
            WeatherLevel::default(),
            &mut frame,
        );
        let view = FogView {
            medium: Medium::Air,
            spectator: false,
            underwater_vision: 0.0,
            render_distance: 12,
            view_east: 0.0,
            rain_fog_factor: 0.0,
            camera_y: -50.0,
            effects: FogEffects::default(),
        };
        environment.flat = false;
        let normal = frame.derive_fog(&environment.fog_inputs(&frame, view));
        environment.flat = true;
        let flat = frame.derive_fog(&environment.fog_inputs(&frame, view));
        let ratio = normal.color[0] / flat.color[0];
        assert!(
            (ratio - 0.19140625).abs() < 1e-4,
            "normal/flat void darkening ratio at y=-50: {ratio}"
        );
    }

    #[test]
    fn the_occluder_rises_above_the_horizon_only_from_below_the_lowest_block() {
        for (eye_y, medium, occluder) in [
            (-64.0, Medium::Air, [-1.0, -8.0, 1.0]),
            (-64.5, Medium::Air, [15.0, 10.0, 1.0]),
            (-64.0, Medium::Water, [40.0, 20.0, 1.0]),
            (-64.5, Medium::Water, [15.0, 10.0, 1.0]),
        ] {
            let environment = overworld();
            let resolved = ticks_at(&environment.attributes, 6000);
            let mut frame = SkyFrame::default();
            environment.layout.evaluate(
                &environment.attributes,
                &SkyTime {
                    previous: EnvironmentContext { ticks: &resolved },
                    current: EnvironmentContext { ticks: &resolved },
                    partial: 0.0,
                },
                Vec3::new(0.0, eye_y, 0.0),
                WeatherLevel::default(),
                &mut frame,
            );
            let packed = environment
                .uniform(&frame, medium, cloud_drift(6000.0))
                .occluder;
            assert_eq!(packed[..3], occluder, "eye at {eye_y}, {medium:?}");
        }
    }

    #[test]
    fn the_moon_walks_its_phases_and_returns_to_the_first() {
        let layer = |day: i64| packed(day * 24000 + 18000, Vec3::ZERO).moon[0];
        assert_eq!(
            layer(0),
            1.0,
            "the first night is the full moon, celestial layer 1"
        );
        assert_eq!(layer(3), 4.0);
        assert_eq!(layer(8), 1.0);
    }

    #[test]
    fn the_clouds_drift_with_the_clock_and_wrap_inside_the_widest_field() {
        assert_eq!(cloud_drift(0.0), 0.0);
        assert!(
            (cloud_drift(6000.0) - 180.0).abs() < 1e-3,
            "{}",
            cloud_drift(6000.0)
        );
        let span = 4096.0 * 12.0;
        let a_lot = 1_000_000_000.0;
        assert!(cloud_drift(a_lot) < span as f32);
        assert_eq!(
            cloud_drift(a_lot),
            cloud_drift(a_lot + span / CLOUD_BLOCKS_PER_TICK)
        );
    }

    #[test]
    fn the_drift_follows_the_default_clock_by_id_and_reads_none_without_one() {
        let overworld_clock = mcrs_minecraft_registries::Resolver::id(
            mcrs_minecraft_registry_fixtures::test_registries(),
            &ResourceKeyBuf::from_location(
                mcrs_minecraft_environment_key::world_clock_keys::OVERWORLD
                    .location()
                    .into(),
            ),
        )
        .unwrap();
        let mut clocks = WorldClocks::default();
        clocks.insert(
            overworld_clock,
            ClockTime {
                total_ticks: 6000,
                ..default()
            },
        );

        let mut environment = overworld();
        assert_eq!(environment.drift(&clocks), 0.0);

        environment.clock = Some(overworld_clock);
        assert_eq!(environment.drift(&clocks), cloud_drift(6000.0));
    }
}
