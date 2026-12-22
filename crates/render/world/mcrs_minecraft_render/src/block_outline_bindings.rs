use std::num::NonZeroU64;

use bevy::render::render_resource::binding_types::uniform_buffer_sized;
use bevy::render::render_resource::{
    BindGroupEntry, BindGroupLayoutDescriptor, Buffer, ShaderStages,
};

use mcrs_minecraft_render_layout::OUTLINE_FRAME_SIZE;

pub struct BlockOutlineViewEntries<'a> {
    pub frame: &'a Buffer,
}

impl<'a> BlockOutlineViewEntries<'a> {
    pub const FRAME: u32 = 0;

    pub fn layout() -> BindGroupLayoutDescriptor {
        BindGroupLayoutDescriptor::new(
            "block outline view",
            &[
                uniform_buffer_sized(false, NonZeroU64::new(OUTLINE_FRAME_SIZE))
                    .build(Self::FRAME, ShaderStages::VERTEX_FRAGMENT),
            ],
        )
    }

    pub fn entries(self) -> [BindGroupEntry<'a>; 1] {
        [BindGroupEntry {
            binding: Self::FRAME,
            resource: self.frame.as_entire_binding(),
        }]
    }
}
