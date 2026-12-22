use std::mem;
use std::sync::Arc;

use bevy::asset::io::memory::Dir;
use bevy::prelude::*;
use bevy::tasks::{IoTaskPool, Task, futures::check_ready};
use mcrs_minecraft_datapack::Level;

use crate::resource_pack::ResourcePack;
use crate::resource_set::{LoadedResourceSet, PackLoadError, ResourceSet};

#[derive(Resource, Clone, Debug, Deref)]
pub struct ActiveResourceSet(pub Arc<ResourceSet>);

#[derive(Resource)]
struct PackSources {
    base: Dir,
    packs: Vec<ResourcePack>,
}

#[derive(Resource)]
struct PackLoad(Task<Result<LoadedResourceSet, PackLoadError>>);

pub fn load_on_enter<S: States>(app: &mut App, ready: S, base: Dir, packs: Vec<ResourcePack>) {
    app.insert_resource(PackSources { base, packs })
        .add_systems(
            OnEnter(ready),
            start_load.run_if(resource_exists::<PackSources>),
        )
        .add_systems(Update, finish_load.run_if(resource_exists::<PackLoad>));
}

fn start_load(mut sources: ResMut<PackSources>, assets: Res<AssetServer>, mut commands: Commands) {
    let base = mem::take(&mut sources.base);
    let packs = mem::take(&mut sources.packs);
    commands.remove_resource::<PackSources>();
    let assets = assets.clone();
    commands.insert_resource(PackLoad(
        IoTaskPool::get().spawn(async move { ResourceSet::load(&assets, base, packs).await }),
    ));
}

fn finish_load(mut load: ResMut<PackLoad>, mut commands: Commands) {
    let Some(loaded) = check_ready(&mut load.0) else {
        return;
    };
    commands.remove_resource::<PackLoad>();
    match loaded {
        Ok(loaded) => {
            log_loaded(&loaded);
            commands.insert_resource(ActiveResourceSet(Arc::new(loaded.set)));
        }
        Err(reason) => {
            error!("cannot read the resource pack, so no terrain is drawn: {reason}");
        }
    }
}

fn log_loaded(loaded: &LoadedResourceSet) {
    for diagnostic in &loaded.diagnostics {
        match diagnostic.level() {
            Level::Info => info!("{diagnostic}"),
            Level::Warning => warn!("{diagnostic}"),
            Level::Error => error!("{diagnostic}"),
        }
    }
    for id in &loaded.empty_packs {
        warn!(
            "the resource pack {id} supplies no resource file: its root must hold assets/<namespace>/..."
        );
    }
    for error in &loaded.block_entity_errors {
        warn!("block entity content error: {error}");
    }
    info!(files = loaded.set.len(), "read the resource pack");
}
