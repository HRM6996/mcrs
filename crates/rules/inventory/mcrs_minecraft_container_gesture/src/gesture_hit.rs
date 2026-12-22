use mcrs_minecraft_container_click::{Clicked, StackPresence};

use crate::target_entry::TargetEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GestureHit {
    pub clicked: Option<Clicked>,
    pub entry: Option<TargetEntry>,
    pub target: Option<StackPresence>,
    pub takes_left_press: bool,
    pub permits_drag: bool,
}

impl GestureHit {
    pub(crate) fn menu_index(self) -> Option<u16> {
        match self.entry {
            Some(TargetEntry::Menu(index)) => Some(index),
            Some(TargetEntry::Grid(_) | TargetEntry::Destroy) | None => None,
        }
    }
}
