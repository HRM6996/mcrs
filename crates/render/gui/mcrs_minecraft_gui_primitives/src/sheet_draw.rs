use bevy::math::{IRect, IVec2, Rect};

use mcrs_minecraft_gui_scene::GuiQuad;
use mcrs_minecraft_gui_scene::QuadSink;
use mcrs_minecraft_gui_scene::WHITE;

pub fn draw_sheet(region: IRect, sheet: IVec2, source: IRect, at: IVec2, out: &mut impl QuadSink) {
    let origin = region.min.as_vec2();
    let size = region.size().as_vec2();
    let sheet = sheet.as_vec2();
    out.push(GuiQuad::Texels {
        rect: IRect::from_corners(at, at + source.size()),
        texels: Rect::from_corners(
            origin + source.min.as_vec2() / sheet * size,
            origin + source.max.as_vec2() / sheet * size,
        ),
        color: WHITE,
    });
}
