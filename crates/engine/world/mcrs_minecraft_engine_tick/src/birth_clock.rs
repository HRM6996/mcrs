use bevy_ecs::resource::Resource;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BirthClock(pub u64);

#[must_use]
pub fn birth_tick(clock: Option<&BirthClock>) -> u64 {
    clock.map_or(0, |clock| clock.0)
}
