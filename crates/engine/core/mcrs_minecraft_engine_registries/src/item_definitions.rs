use bevy_asset::AssetServer;
use bevy_asset::io::AssetSourceId;
use mcrs_minecraft_assets::asset::{CorpusReadError, read_json_corpus};
use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_item::ItemDefinitions;
use mcrs_minecraft_item::definition::{CORPUS_DIRECTORY, FORMAT_VERSION};
use mcrs_minecraft_item_registries::item_definitions::{ItemCorpusError, from_files};
use mcrs_minecraft_item_registries::loaded_items::{
    LoadedItems, LoadedItemsError, items_from_files,
};
use mcrs_minecraft_item_table::{BakeError, ItemTable};
use mcrs_minecraft_registries::Registries;
use mcrs_minecraft_resource::ResourceLocationBuf;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ItemLoadError {
    #[error("no default asset source")]
    NoAssetSource,
    #[error(transparent)]
    Corpus(#[from] CorpusReadError),
    #[error(transparent)]
    Definitions(#[from] ItemCorpusError),
    #[error(transparent)]
    Table(#[from] BakeError),
    #[error("item {id} of the item corpus is not item {id} of the item registry")]
    ItemIdMismatch { id: u16 },
}

impl From<LoadedItemsError> for ItemLoadError {
    fn from(error: LoadedItemsError) -> Self {
        match error {
            LoadedItemsError::Definitions(error) => Self::Definitions(error),
            LoadedItemsError::Table(error) => Self::Table(error),
            LoadedItemsError::ItemIdMismatch { id } => Self::ItemIdMismatch { id },
        }
    }
}

fn read_corpus(asset_server: &AssetServer) -> Result<Vec<(String, Vec<u8>)>, ItemLoadError> {
    let source = asset_server
        .get_source(AssetSourceId::Default)
        .map_err(|_| ItemLoadError::NoAssetSource)?;
    Ok(read_json_corpus(source.reader(), CORPUS_DIRECTORY)?)
}

pub fn load_item_definitions(
    asset_server: &AssetServer,
    registries: &Registries,
    table: &ItemTable,
    blocks: &BlockDefinitions,
) -> Result<ItemDefinitions, ItemLoadError> {
    Ok(from_files(
        read_corpus(asset_server)?,
        registries,
        table,
        blocks,
    )?)
}

pub fn load_items(
    asset_server: &AssetServer,
    registries: &Registries,
    blocks: &BlockDefinitions,
) -> Result<LoadedItems, ItemLoadError> {
    load_items_with_extra(asset_server, registries, blocks, &[])
}

pub fn load_items_with_extra(
    asset_server: &AssetServer,
    registries: &Registries,
    blocks: &BlockDefinitions,
    extra_items: &[ResourceLocationBuf],
) -> Result<LoadedItems, ItemLoadError> {
    let mut corpus = read_corpus(asset_server)?;
    let base = corpus.len();
    for (offset, identifier) in extra_items.iter().enumerate() {
        let id = u16::try_from(base.saturating_add(offset))
            .map_err(|_| ItemLoadError::ItemIdMismatch { id: u16::MAX })?;
        corpus.push(extra_item_file(identifier, id));
    }
    Ok(items_from_files(corpus, registries, blocks)?)
}

fn extra_item_file(identifier: &ResourceLocationBuf, protocol_id: u16) -> (String, Vec<u8>) {
    let name = identifier.as_str();
    let body = format!(
        "{{\"format_version\":\"{FORMAT_VERSION}\",\"minecraft:item\":{{\"description\":{{\"identifier\":\"{name}\",\"protocol_id\":{protocol_id}}},\"components\":{{\"minecraft:max_stack_size\":64}}}}}}"
    );
    (format!("{name}.json"), body.into_bytes())
}
