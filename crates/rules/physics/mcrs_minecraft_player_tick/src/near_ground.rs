use mcrs_minecraft_collision_query::BodyView;
use mcrs_minecraft_collision_query::Scratch;
use mcrs_minecraft_collision_query::View;
use mcrs_minecraft_collision_query::intersects;
use mcrs_minecraft_collision_shape::Aabb;
use mcrs_minecraft_collision_shape::COLLISION;
use mcrs_minecraft_collision_world::CollisionWorld;
use mcrs_minecraft_collision_world::QueryEntity;
use mcrs_minecraft_pose::Dimensions;

const GROUND_DISTANCE: f64 = 1.0;

#[must_use]
pub fn near_ground<W: CollisionWorld, B: BodyView>(
    view: View<'_, W, B>,
    entity: &QueryEntity,
    dimensions: Dimensions,
    scratch: &mut Scratch,
) -> bool {
    let bounds =
        Aabb::of_body(entity.position, dimensions.width, dimensions.height).deflate(COLLISION);
    let mut lowered = bounds;
    lowered.min.y -= GROUND_DISTANCE;
    !intersects(view, entity, bounds, &mut scratch.entities)
        && intersects(view, entity, lowered, &mut scratch.entities)
}
