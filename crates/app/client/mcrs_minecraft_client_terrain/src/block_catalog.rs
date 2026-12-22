use std::sync::Arc;

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use mcrs_minecraft_block::definition::{BlockDefinitions, Blocks};
use mcrs_minecraft_block_model::block_catalog::{self, Catalog};
use mcrs_minecraft_block_model::catalog_failure::CatalogFailure;
use mcrs_minecraft_font::{ClientLanguage, Font, FontOptions};
use mcrs_minecraft_gui_atlas::StitchRequests;
use mcrs_minecraft_gui_atlas::inflate_zip;
use mcrs_minecraft_item_model::item_model_bake::{BakedItems, ItemModels, bake_all as bake_items};
use mcrs_minecraft_item_model::item_model_error::ItemBakeError;
use mcrs_minecraft_mesh_block::block::BlockInfo;
use mcrs_minecraft_render_layout::SpriteEntry;
use mcrs_minecraft_render_sprites::{Animation, AtlasUpdate, STILL, SpriteUpload};
use mcrs_minecraft_render_terrain::{Upload, Uploads};
use mcrs_minecraft_resource_set::active_resource_set::ActiveResourceSet;
use mcrs_minecraft_resource_set::atlas::SpriteMark;
use mcrs_minecraft_resource_set::resource_set::ResourceSet;

#[derive(Resource)]
pub struct BlockCatalog {
    catalog: Option<Catalog>,
    blocks: Arc<Vec<BlockInfo>>,
    baked: Vec<bool>,
    to_bake: Vec<u16>,
    baking: Option<Task<Baked>>,
    foreign_states: bool,
    failures: usize,
    sprite_mark: SpriteMark,
    items_baked: bool,
}

struct Baked {
    catalog: Catalog,
    blocks: Vec<BlockInfo>,
    sprites: Option<Upload>,
    items: ItemBake,
}

enum ItemBake {
    Skipped,
    Baked(Box<ItemModels>),
    Failed(ItemBakeError),
}

pub fn load_gui_atlas(
    pack: Res<ActiveResourceSet>,
    requests: Res<StitchRequests>,
    mut failed: Local<bool>,
    mut commands: Commands,
) {
    if *failed {
        return;
    }
    if let Err(reason) = load_gui(&pack, &requests, commands.reborrow()) {
        *failed = true;
        error!("cannot load the GUI, so it stays off: {reason}");
    }
}

fn load_gui(
    pack: &ResourceSet,
    requests: &StitchRequests,
    mut commands: Commands,
) -> Result<(), String> {
    let pack = pack.files();
    let loaded = Font::load(pack, FontOptions::default(), inflate_zip).map_err(|failure| {
        for notice in &failure.notices {
            warn!("{notice}");
        }
        format!("the font: {}", failure.error)
    })?;
    for notice in &loaded.notices {
        warn!("{notice}");
    }
    let font = loaded.font;
    mcrs_minecraft_gui_atlas::load_gui_atlas(pack, &font, requests, commands.reborrow())
        .map_err(|error| error.to_string())?;
    let translations =
        ClientLanguage::load(pack).map_err(|error| format!("the translations: {error}"))?;
    for error in &translations.skipped {
        warn!("{error}");
    }
    commands.insert_resource(font);
    commands.insert_resource(translations.language);
    Ok(())
}

impl BlockCatalog {
    pub(crate) fn new() -> Self {
        Self {
            catalog: Some(block_catalog::empty()),
            blocks: Arc::new(Vec::new()),
            baked: Vec::new(),
            to_bake: Vec::new(),
            baking: None,
            foreign_states: false,
            failures: 0,
            sprite_mark: SpriteMark::default(),
            items_baked: false,
        }
    }

    #[must_use]
    pub(crate) fn idle(&self) -> bool {
        self.to_bake.is_empty() && self.baking.is_none()
    }

    #[must_use]
    pub(crate) fn shared_blocks(&self) -> Arc<Vec<BlockInfo>> {
        self.blocks.clone()
    }

    #[cfg(test)]
    pub(crate) fn catch_up(&mut self) {
        self.blocks = Arc::new(vec![BlockInfo::default()]);
        self.to_bake.clear();
    }

    pub(crate) fn caught_up(&self) -> bool {
        self.to_bake.is_empty() && self.baking.is_none() && !self.blocks.is_empty()
    }

    pub(crate) fn cover(&mut self, definitions: &BlockDefinitions) {
        if self.baked.len() < definitions.state_count() {
            self.baked.resize(definitions.state_count(), false);
        }
    }

    pub(crate) fn owe(&mut self, state: u16) {
        match self.baked.get_mut(state as usize) {
            Some(true) => {}
            Some(seen) => {
                *seen = true;
                self.to_bake.push(state);
            }
            None if self.foreign_states => {}
            None => {
                self.foreign_states = true;
                error!(
                    state,
                    "the server names block states this corpus has no \
                     definition for; they are drawn as air"
                );
            }
        }
    }

    fn start_baking(
        &mut self,
        pack: &ActiveResourceSet,
        definitions: &Blocks,
        pool: &'static AsyncComputeTaskPool,
    ) {
        let Some(mut catalog) = self.catalog.take() else {
            return;
        };
        let states = std::mem::take(&mut self.to_bake);
        let sprite_mark = self.sprite_mark.clone();
        let definitions = definitions.clone();
        let pack = pack.clone();
        let bake_items_too = !self.items_baked;
        self.items_baked = true;
        self.baking = Some(pool.spawn(async move {
            if bake_items_too {
                catalog.sprites.load_atlases(&pack);
            }
            block_catalog::extend(&pack, &mut catalog, &definitions, &states);
            let items = if bake_items_too {
                let started = bevy::platform::time::Instant::now();
                match bake_items(&pack, &mut catalog.sprites) {
                    Ok(BakedItems {
                        models: items,
                        problems,
                        content_errors,
                        colormap_errors,
                    }) => {
                        for problem in &problems {
                            warn!("{problem}");
                        }
                        for error in &content_errors {
                            warn!("content error: {error}");
                        }
                        for error in &colormap_errors {
                            warn!("{error}");
                        }
                        info!(items = items.by_id.len(), elapsed = ?started.elapsed(), "baked the item models");
                        ItemBake::Baked(Box::new(items))
                    }
                    Err(reason) => ItemBake::Failed(reason),
                }
            } else {
                ItemBake::Skipped
            };
            for notice in catalog.sprites.take_notices() {
                warn!("{notice}");
            }
            let blocks = catalog.blocks.clone();
            let sprites = catalog
                .sprites
                .delta(&sprite_mark)
                .map(|delta| {
                    Upload::Sprites(SpriteUpload {
                        atlases: delta
                            .arrays
                            .into_iter()
                            .map(|array| AtlasUpdate {
                                size: array.size,
                                layers: array.layers,
                                first: array.first,
                                mips: array.mips,
                            })
                            .collect(),
                        table_from: delta.first_sprite,
                        table: delta
                            .sprites
                            .iter()
                            .map(|sprite| SpriteEntry {
                                array_layer: u32::from(sprite.array) << 16
                                    | u32::from(sprite.layer),
                                animation: sprite.animation.map_or(STILL, u32::from),
                            })
                            .collect(),
                        animations: delta
                            .animations
                            .iter()
                            .map(|animation| Animation {
                                first_layer: u32::from(animation.first_layer),
                                count: animation.count,
                                frametime: animation.frametime,
                                interpolate: u32::from(animation.interpolate),
                            })
                            .collect(),
                    })
                });
            Baked {
                catalog,
                blocks,
                sprites,
                items,
            }
        }));
    }

    fn publish(&mut self, baked: Baked, uploads: &Uploads) -> Option<ItemModels> {
        if let Some(sprites) = baked.sprites {
            self.sprite_mark = baked.catalog.sprites.mark();
            uploads.push(sprites);
        }
        for failure in baked.catalog.failures.iter().skip(self.failures) {
            if let CatalogFailure::Texture(_) = failure {
                warn!("{failure}");
            } else {
                warn!("no model for {failure}");
            }
        }
        self.failures = baked.catalog.failures.len();
        self.catalog = Some(baked.catalog);
        self.blocks = Arc::new(baked.blocks);
        match baked.items {
            ItemBake::Skipped => None,
            ItemBake::Baked(items) => Some(*items),
            ItemBake::Failed(reason) => {
                error!("cannot bake the item models, so items are not drawn: {reason}");
                None
            }
        }
    }
}

#[cfg_attr(
    mcrs_lint,
    expect(
        mcrs::alloc_in_tick,
        reason = "allocates only on the frame that starts a bake for new block states or publishes its result"
    )
)]
#[cfg_attr(mcrs_lint, mcrs::alloc_sites(1))]
pub(crate) fn bake_catalog(
    mut catalog: ResMut<BlockCatalog>,
    uploads: Res<Uploads>,
    pack: Res<ActiveResourceSet>,
    definitions: Res<Blocks>,
    mut commands: Commands,
) {
    let catalog = &mut *catalog;
    if let Some(task) = catalog.baking.as_mut()
        && let Some(baked) = check_ready(task)
    {
        catalog.baking = None;
        if let Some(items) = catalog.publish(baked, &uploads) {
            commands.insert_resource(items);
        }
    }
    if catalog.baking.is_none() && (!catalog.to_bake.is_empty() || !catalog.items_baked) {
        catalog.start_baking(&pack, &definitions, AsyncComputeTaskPool::get());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_section_is_meshed_before_the_catalog_reaches_the_states_it_holds() {
        let mut catalog = BlockCatalog::new();
        assert!(!catalog.caught_up(), "nothing has been baked yet");

        catalog.blocks = Arc::new(vec![BlockInfo::default()]);
        assert!(catalog.caught_up());

        catalog.to_bake.push(7);
        assert!(
            !catalog.caught_up(),
            "a state the catalog still owes holds the mesher back"
        );
    }
}
