use mcrs_minecraft_item_model::item_model_bake::{ItemModels, bake_all};
use mcrs_minecraft_resource_set::atlas::SpriteRegistry;
use mcrs_minecraft_resource_set::resource_set::ResourceSet;

pub fn pack_models(pack: &ResourceSet) -> ItemModels {
    let mut sprites = SpriteRegistry::default();
    sprites.load_atlases(pack);
    let baked = bake_all(pack, &mut sprites).unwrap();
    assert!(baked.problems.is_empty(), "{:?}", baked.problems);
    baked.models
}
