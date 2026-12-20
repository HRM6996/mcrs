mod camera;
mod camera_distance;
mod medium;
mod underwater_vision;

pub use camera::{CameraPlugin, CursorFocus, FovOptions, PlayerCamera};
pub use medium::CameraMedium;
pub use underwater_vision::{EyeInWater, UnderwaterVisionTicks, underwater_vision};
