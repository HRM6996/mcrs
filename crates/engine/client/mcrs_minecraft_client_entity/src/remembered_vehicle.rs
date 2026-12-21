use bevy_ecs::prelude::*;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RememberedVehicle(Option<i32>);

impl RememberedVehicle {
    pub(crate) fn remember(&mut self, network_id: i32) {
        self.0 = Some(network_id);
    }

    pub(crate) fn forget(&mut self) {
        self.0 = None;
    }

    pub(crate) fn forget_id(&mut self, network_id: i32) {
        if self.0 == Some(network_id) {
            self.0 = None;
        }
    }

    pub(crate) fn is(&self, network_id: i32) -> bool {
        self.0 == Some(network_id)
    }
}
