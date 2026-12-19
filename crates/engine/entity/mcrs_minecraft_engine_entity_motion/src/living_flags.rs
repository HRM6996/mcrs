use mcrs_minecraft_collision_query::GridFlags;

pub(crate) fn living_flags(dying: bool) -> GridFlags {
    if dying {
        GridFlags::empty()
    } else {
        GridFlags::PUSHABLE
    }
}
