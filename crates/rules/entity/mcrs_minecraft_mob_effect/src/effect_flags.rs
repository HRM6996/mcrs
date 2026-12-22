#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EffectFlags {
    pub ambient: bool,
    pub visible: bool,
    pub icon: bool,
}

impl Default for EffectFlags {
    fn default() -> Self {
        Self {
            ambient: false,
            visible: true,
            icon: true,
        }
    }
}
