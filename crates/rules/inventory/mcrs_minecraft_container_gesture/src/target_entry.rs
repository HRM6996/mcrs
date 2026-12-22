#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetEntry {
    Menu(u16),
    Grid(u16),
    Destroy,
}
