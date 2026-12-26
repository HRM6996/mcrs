use bevy::render::render_resource::{Buffer, BufferDescriptor, BufferUsages};
use bevy::render::renderer::RenderDevice;

pub(crate) fn roomy_buffer(
    label: &str,
    usage: BufferUsages,
    len: u64,
    device: &RenderDevice,
) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: (len * 2).next_power_of_two(),
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
