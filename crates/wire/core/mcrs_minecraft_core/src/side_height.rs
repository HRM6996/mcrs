#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SideHeight {
    #[default]
    None = 0,
    Low = 1,
    Tall = 2,
}

impl SideHeight {
    pub const ALL: [SideHeight; 3] = [SideHeight::None, SideHeight::Low, SideHeight::Tall];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SideHeight::None => "none",
            SideHeight::Low => "low",
            SideHeight::Tall => "tall",
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> SideHeight {
        match code {
            1 => SideHeight::Low,
            2 => SideHeight::Tall,
            _ => SideHeight::None,
        }
    }
}
