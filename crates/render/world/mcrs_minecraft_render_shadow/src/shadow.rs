use bevy::asset::{AssetPath, LoadState};
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_resource::ExtractResource;
use glam::DVec3;
use mcrs_minecraft_resource_set::vanilla_source;
use mcrs_voxel::BlockPos;

pub const SHADOW_TEXTURE_PATH: &str = "minecraft/textures/misc/shadow.png";
pub const SHADOW_MAX_DISTANCE: f64 = 32.0;
pub const SHADOW_MAX_HEIGHT: f32 = 4.0;
pub const SHADOW_SURFACE_OFFSET: f32 = 0.015;

const SHADOW_BASE_ALPHA: f32 = 0.5;
const SHADOW_MIN_ALPHA: f32 = 0.004;
const SHADOW_MAX_DIST_SQ: f64 = SHADOW_MAX_DISTANCE * SHADOW_MAX_DISTANCE;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, ExtractResource)]
#[extract_app(RenderApp)]
pub struct ShadowSettings {
    pub enabled: bool,
}

impl Default for ShadowSettings {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowCaster {
    pub position: DVec3,
    pub radius: f32,
    pub alpha_scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowSurface {
    pub pos: BlockPos,
    pub top_y: f32,
    pub light: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShadowVertex {
    pub block: [i32; 3],
    pub offset: [f32; 3],
    pub uv: [f32; 2],
    pub alpha: f32,
}

#[derive(Resource, Clone, Default, PartialEq, ExtractResource)]
#[extract_app(RenderApp)]
pub struct EntityShadows {
    pub vertices: Vec<ShadowVertex>,
    pub shadow_texture: Option<Handle<Image>>,
    pub revision: u64,
}

impl EntityShadows {
    pub fn update(
        &mut self,
        camera_pos: DVec3,
        settings: ShadowSettings,
        casters: &[ShadowCaster],
        surface_at: impl Fn(BlockPos) -> Option<ShadowSurface>,
    ) {
        let mut next = Vec::new();
        build_shadow_vertices(camera_pos, settings, casters, surface_at, &mut next);
        if self.vertices != next {
            self.vertices = next;
            self.revision = self.revision.wrapping_add(1);
        }
    }
}

fn find_supporting_surface(
    bx: i32,
    bz: i32,
    min_y: i32,
    max_y: i32,
    caster_y: f64,
    surface_at: &impl Fn(BlockPos) -> Option<ShadowSurface>,
) -> Option<ShadowSurface> {
    for by in (min_y..=max_y).rev() {
        let candidate = surface_at(BlockPos::new(bx, by, bz));
        if let Some(surface) = candidate
            && f64::from(surface.top_y) <= caster_y + 0.01
        {
            return Some(surface);
        }
    }
    None
}

fn append_clipped_quad(
    caster: ShadowCaster,
    surface: ShadowSurface,
    alpha: f32,
    out: &mut Vec<ShadowVertex>,
) {
    let radius = f64::from(caster.radius);
    let bx = f64::from(surface.pos.x);
    let bz = f64::from(surface.pos.z);
    let x0 = (caster.position.x - radius).max(bx);
    let x1 = (caster.position.x + radius).min(bx + 1.0);
    let z0 = (caster.position.z - radius).max(bz);
    let z1 = (caster.position.z + radius).min(bz + 1.0);
    if x1 <= x0 || z1 <= z0 {
        return;
    }
    let inv_diam = 0.5 / radius;
    let u0 = ((x0 - caster.position.x) * inv_diam + 0.5) as f32;
    let u1 = ((x1 - caster.position.x) * inv_diam + 0.5) as f32;
    let v0 = ((z0 - caster.position.z) * inv_diam + 0.5) as f32;
    let v1 = ((z1 - caster.position.z) * inv_diam + 0.5) as f32;
    let ox0 = (x0 - bx) as f32;
    let ox1 = (x1 - bx) as f32;
    let oz0 = (z0 - bz) as f32;
    let oz1 = (z1 - bz) as f32;
    let oy = surface.top_y - surface.pos.y as f32 + SHADOW_SURFACE_OFFSET;
    let block = [surface.pos.x, surface.pos.y, surface.pos.z];

    let v00 = ShadowVertex {
        block,
        offset: [ox0, oy, oz0],
        uv: [u0, v0],
        alpha,
    };
    let v01 = ShadowVertex {
        block,
        offset: [ox0, oy, oz1],
        uv: [u0, v1],
        alpha,
    };
    let v11 = ShadowVertex {
        block,
        offset: [ox1, oy, oz1],
        uv: [u1, v1],
        alpha,
    };
    let v10 = ShadowVertex {
        block,
        offset: [ox1, oy, oz0],
        uv: [u1, v0],
        alpha,
    };
    out.extend_from_slice(&[v00, v01, v11, v00, v11, v10]);
}

pub fn build_shadow_vertices(
    camera_pos: DVec3,
    settings: ShadowSettings,
    casters: &[ShadowCaster],
    surface_at: impl Fn(BlockPos) -> Option<ShadowSurface>,
    out: &mut Vec<ShadowVertex>,
) {
    if !settings.enabled {
        return;
    }
    for &caster in casters {
        if !caster.position.is_finite()
            || !caster.radius.is_finite()
            || !caster.alpha_scale.is_finite()
            || caster.radius <= 0.0
            || caster.alpha_scale <= 0.0
        {
            continue;
        }
        let dist_sq = caster.position.distance_squared(camera_pos);
        if dist_sq >= SHADOW_MAX_DIST_SQ {
            continue;
        }
        let dist_fade = (1.0 - (dist_sq / SHADOW_MAX_DIST_SQ) as f32).clamp(0.0, 1.0);
        let radius = f64::from(caster.radius);
        let min_x = (caster.position.x - radius).floor() as i32;
        let max_x = (caster.position.x + radius).floor() as i32;
        let min_z = (caster.position.z - radius).floor() as i32;
        let max_z = (caster.position.z + radius).floor() as i32;
        let min_y = (caster.position.y - f64::from(SHADOW_MAX_HEIGHT)).floor() as i32;
        let max_y = caster.position.y.floor() as i32;

        for bx in min_x..=max_x {
            for bz in min_z..=max_z {
                let Some(surface) =
                    find_supporting_surface(bx, bz, min_y, max_y, caster.position.y, &surface_at)
                else {
                    continue;
                };
                let height_above = (caster.position.y - f64::from(surface.top_y)) as f32;
                if height_above < -0.01 || height_above >= SHADOW_MAX_HEIGHT {
                    continue;
                }
                let height_fade = (1.0 - height_above.max(0.0) / SHADOW_MAX_HEIGHT).clamp(0.0, 1.0);
                let light_factor = surface.light.clamp(0.0, 1.0);
                let alpha = (caster.alpha_scale
                    * dist_fade
                    * height_fade
                    * light_factor
                    * SHADOW_BASE_ALPHA)
                    .clamp(0.0, 1.0);
                if alpha < SHADOW_MIN_ALPHA {
                    continue;
                }
                append_clipped_quad(caster, surface, alpha, out);
            }
        }
    }
}

pub fn load_shadow_texture(mut shadows: ResMut<EntityShadows>, asset_server: Res<AssetServer>) {
    let asset_path = AssetPath::from(SHADOW_TEXTURE_PATH).with_source(vanilla_source::SOURCE);
    let ready = shadows.shadow_texture.as_ref().is_some_and(|existing| {
        existing.path() == Some(&asset_path)
            && matches!(
                asset_server.load_state(existing.id()),
                LoadState::Loaded | LoadState::Loading
            )
    });
    if !ready {
        shadows.shadow_texture = Some(asset_server.load(asset_path));
        shadows.revision = shadows.revision.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_shadow_fades_with_height_clips_to_block_top_and_respects_option() {
        let camera = DVec3::new(0.5, 66.0, 4.0);
        let floor = |pos: BlockPos| {
            (pos == BlockPos::new(0, 63, 0)).then_some(ShadowSurface {
                pos,
                top_y: 64.0,
                light: 1.0,
            })
        };

        let ground_caster = ShadowCaster {
            position: DVec3::new(0.8, 64.0, 0.8),
            radius: 0.5,
            alpha_scale: 1.0,
        };
        let high_caster = ShadowCaster {
            position: DVec3::new(0.8, 66.0, 0.8),
            radius: 0.5,
            alpha_scale: 1.0,
        };
        let too_high_caster = ShadowCaster {
            position: DVec3::new(0.8, 69.0, 0.8),
            radius: 0.5,
            alpha_scale: 1.0,
        };
        let far_caster = ShadowCaster {
            position: DVec3::new(0.5, 64.0, 40.0),
            radius: 0.5,
            alpha_scale: 1.0,
        };

        let mut ground_verts = Vec::new();
        build_shadow_vertices(
            camera,
            ShadowSettings { enabled: true },
            &[ground_caster],
            floor,
            &mut ground_verts,
        );
        assert_eq!(ground_verts.len(), 6);
        for vertex in &ground_verts {
            assert_eq!(vertex.block, [0, 63, 0]);
            assert!((0.0..=1.0).contains(&vertex.offset[0]));
            assert!((0.0..=1.0).contains(&vertex.offset[2]));
            assert!((vertex.offset[1] - (1.0 + SHADOW_SURFACE_OFFSET)).abs() < 1e-5);
            assert!((0.0..=1.0).contains(&vertex.uv[0]));
            assert!((0.0..=1.0).contains(&vertex.uv[1]));
            assert!(vertex.alpha > 0.2);
        }

        let mut high_verts = Vec::new();
        build_shadow_vertices(
            camera,
            ShadowSettings { enabled: true },
            &[high_caster],
            floor,
            &mut high_verts,
        );
        assert_eq!(high_verts.len(), 6);
        assert!(high_verts[0].alpha < ground_verts[0].alpha);

        let mut too_high_verts = Vec::new();
        build_shadow_vertices(
            camera,
            ShadowSettings { enabled: true },
            &[too_high_caster],
            floor,
            &mut too_high_verts,
        );
        assert!(too_high_verts.is_empty());

        let mut far_verts = Vec::new();
        build_shadow_vertices(
            camera,
            ShadowSettings { enabled: true },
            &[far_caster],
            |pos| {
                (pos.y == 63).then_some(ShadowSurface {
                    pos,
                    top_y: 64.0,
                    light: 1.0,
                })
            },
            &mut far_verts,
        );
        assert!(far_verts.is_empty());

        let mut disabled_verts = Vec::new();
        build_shadow_vertices(
            camera,
            ShadowSettings { enabled: false },
            &[ground_caster],
            floor,
            &mut disabled_verts,
        );
        assert!(disabled_verts.is_empty());
    }
}
