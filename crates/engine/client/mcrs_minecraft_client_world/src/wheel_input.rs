use std::vec::Drain;

use bevy::prelude::*;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelInputSet {
    Read,
    InterceptInterface,
    InterceptWorld,
    Apply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WheelNotches {
    pub horizontal: i32,
    pub vertical: i32,
}

impl WheelNotches {
    pub const ZERO: Self = Self {
        horizontal: 0,
        vertical: 0,
    };

    #[must_use]
    pub fn dominant(self) -> i32 {
        if self.vertical == 0 {
            self.horizontal.saturating_neg()
        } else {
            self.vertical
        }
    }
}

#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub struct WheelInput(Vec<WheelNotches>);

impl WheelInput {
    #[must_use]
    pub fn notches(&self) -> &[WheelNotches] {
        &self.0
    }

    pub fn claim(&mut self) -> Drain<'_, WheelNotches> {
        self.0.drain(..)
    }
}

impl Extend<WheelNotches> for WheelInput {
    fn extend<I: IntoIterator<Item = WheelNotches>>(&mut self, notches: I) {
        self.0.extend(notches);
    }
}
