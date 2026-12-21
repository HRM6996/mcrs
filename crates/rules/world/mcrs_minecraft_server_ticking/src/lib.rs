#![no_std]

mod server_ticking;
mod world_ticks;

pub use server_ticking::ServerTicking;
pub use world_ticks::WorldTickDecision;
pub use world_ticks::WorldTicks;
#[cfg(feature = "bevy")]
pub use world_ticks::WorldTicksPlugin;
