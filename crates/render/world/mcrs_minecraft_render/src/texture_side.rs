use bevy::render::renderer::RenderDevice;

const LEAST_TEXTURE_SIDE: u32 = 2048;

#[must_use]
pub fn texture_side(device: Option<&RenderDevice>) -> u32 {
    device.map_or(LEAST_TEXTURE_SIDE, |device| {
        device.limits().max_texture_dimension_2d
    })
}
