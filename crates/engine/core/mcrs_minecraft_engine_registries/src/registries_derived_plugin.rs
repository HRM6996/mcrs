use bevy_app::{App, Plugin};
use bevy_ecs::component::Mutable;
use bevy_ecs::prelude::*;
use mcrs_minecraft_registries::{CurrentRegistries, Registries};

pub struct RegistriesDerivedPlugin<T> {
    derive: fn(&Registries) -> T,
}

impl<T> RegistriesDerivedPlugin<T> {
    #[must_use]
    pub const fn new(derive: fn(&Registries) -> T) -> Self {
        Self { derive }
    }
}

impl<T: Resource<Mutability = Mutable> + Default + PartialEq> Plugin
    for RegistriesDerivedPlugin<T>
{
    fn build(&self, app: &mut App) {
        let derive = self.derive;
        let value = app
            .world()
            .get_resource::<CurrentRegistries>()
            .map_or_else(T::default, |registries| derive(registries));
        app.insert_resource(value)
            .add_observer(
                move |_: On<Insert<CurrentRegistries>>,
                      registries: Res<CurrentRegistries>,
                      mut value: ResMut<T>| {
                    value.set_if_neq(derive(&registries));
                },
            )
            .add_observer(|_: On<Remove<CurrentRegistries>>, mut value: ResMut<T>| {
                value.set_if_neq(T::default());
            });
    }
}
