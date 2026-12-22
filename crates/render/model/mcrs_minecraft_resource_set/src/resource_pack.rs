use bevy::asset::io::memory::Dir;

#[derive(Clone, Debug)]
pub struct ResourcePack {
    pub id: String,
    pub root: Dir,
}
