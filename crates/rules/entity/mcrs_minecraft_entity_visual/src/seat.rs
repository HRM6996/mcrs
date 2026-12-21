use glam::DVec3;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;

use crate::placement::Placement;

#[must_use]
pub fn seat_offset(vehicle: EntityType, baby: bool) -> DVec3 {
    let (adult, young) = match vehicle {
        EntityType::Pig => (DVec3::new(0.0, 0.86875, 0.0), DVec3::new(0.0, 0.5, 0.0)),
        EntityType::Cow => (DVec3::new(0.0, 1.36875, 0.0), DVec3::new(0.0, 0.75, 0.0)),
        EntityType::Sheep => (DVec3::new(0.0, 1.2375, 0.0), DVec3::new(0.0, 0.5625, 0.0)),
        EntityType::Chicken => (DVec3::new(0.0, 0.7, -0.1), DVec3::new(0.0, 0.375, 0.0)),
        _ => return DVec3::ZERO,
    };
    if baby { young } else { adult }
}

#[must_use]
pub fn seat_position(vehicle: EntityType, baby: bool, placement: &Placement) -> DVec3 {
    let offset = seat_offset(vehicle, baby);
    let (sin, cos) = f64::from(placement.yaw).to_radians().sin_cos();
    placement.position
        + DVec3::new(
            offset.x * cos - offset.z * sin,
            offset.y,
            offset.x * sin + offset.z * cos,
        )
}
