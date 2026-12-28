use alloc::borrow::ToOwned;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use mcrs_minecraft_block::definition::BlockDefinitions;
use mcrs_minecraft_item::definition::FORMAT_VERSION;
use mcrs_minecraft_item::{ItemDefinitions, ItemEntry, ItemTableError};
use mcrs_minecraft_item_key::item_keys::Item;
use mcrs_minecraft_item_stack::SavedError;
use mcrs_minecraft_item_stack_saved::read_saved_template;
use mcrs_minecraft_item_table::ItemDefinitionFile;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_registries::{Registries, Resolver};
use mcrs_minecraft_resource::{ResourceKeyBuf, ResourceLocationBuf};

use crate::registry_names::RegistryNames;

pub fn corpus_with_extra(
    files: Vec<(String, Vec<u8>)>,
    registries: &Registries,
    extra_items: &[ResourceLocationBuf],
) -> Result<Vec<(String, Vec<u8>)>, ItemCorpusError> {
    let Some(registry) = registries.entries::<Item>() else {
        return Ok(files);
    };
    let active: BTreeMap<&str, usize> = registry
        .names()
        .iter()
        .enumerate()
        .map(|(index, name)| (name.as_str(), index))
        .collect();
    let mut filtered = Vec::with_capacity(files.len() + extra_items.len());
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (path, bytes) in files {
        if bytes.is_empty() {
            return Err(ItemCorpusError::Empty { path });
        }
        let file: ItemDefinitionFile =
            serde_json::from_slice(&bytes).map_err(|source| ItemCorpusError::Parse {
                path: path.clone(),
                source,
            })?;
        let name = file.item.description.identifier.as_str();
        if !active.contains_key(name) {
            continue;
        }
        seen.insert(name.to_owned());
        filtered.push((path, bytes));
    }
    for identifier in extra_items {
        let name = identifier.as_str();
        if seen.contains(name) {
            continue;
        }
        let Some(&index) = active.get(name) else {
            continue;
        };
        let protocol_id = u16::try_from(index).map_err(|_| ItemCorpusError::ProtocolIds {
            expected: u16::MAX,
            found: u16::MAX,
            file: name.to_owned(),
        })?;
        seen.insert(name.to_owned());
        filtered.push(extra_item_file(identifier, protocol_id));
    }
    Ok(filtered)
}

fn extra_item_file(identifier: &ResourceLocationBuf, protocol_id: u16) -> (String, Vec<u8>) {
    let name = identifier.as_str();
    let body = format!(
        "{{\"format_version\":\"{FORMAT_VERSION}\",\"minecraft:item\":{{\"description\":{{\"identifier\":\"{name}\",\"protocol_id\":{protocol_id}}},\"components\":{{\"minecraft:max_stack_size\":64}}}}}}"
    );
    (format!("{name}.json"), body.into_bytes())
}

pub fn from_files(
    files: impl IntoIterator<Item = (String, Vec<u8>)>,
    registries: &Registries,
    table: &ItemTable,
    blocks: &BlockDefinitions,
) -> Result<ItemDefinitions, ItemCorpusError> {
    let names = RegistryNames::new(registries, table);
    let items: Vec<ResourceLocationBuf> = registries
        .entries::<Item>()
        .ok_or(ItemCorpusError::NoItemRegistry)?
        .names()
        .iter()
        .cloned()
        .collect();
    let mut entries = Vec::new();
    let mut paths = Vec::new();
    for (path, bytes) in files {
        if bytes.is_empty() {
            return Err(ItemCorpusError::Empty { path });
        }
        let file: ItemDefinitionFile =
            serde_json::from_slice(&bytes).map_err(|source| ItemCorpusError::Parse {
                path: path.clone(),
                source,
            })?;
        if file.format_version != FORMAT_VERSION {
            return Err(ItemCorpusError::FormatVersion {
                path,
                found: file.format_version,
            });
        }
        let item = file.item;
        let found = item.description.protocol_id;
        let reported = Resolver::id::<Item>(
            registries,
            &ResourceKeyBuf::from_location(item.description.identifier.clone()),
        )
        .map_err(|_| ItemTableError::Unknown(item.description.identifier.clone()))?;
        if found != reported.number() {
            return Err(ItemCorpusError::ProtocolIds {
                expected: reported.number(),
                found,
                file: path,
            });
        }
        let placed = item
            .block_placer
            .map(|block| {
                blocks
                    .block(block.as_str())
                    .ok_or_else(|| ItemCorpusError::UnknownBlock {
                        item: item.description.identifier.as_str().to_owned(),
                        block: block.as_str().to_owned(),
                    })
            })
            .transpose()?;
        let crafting_remainder = item
            .crafting_remainder
            .map(|remainder| read_saved_template(&remainder, &names))
            .transpose()
            .map_err(|source| ItemCorpusError::Resolve {
                path: path.clone(),
                source,
            })?;
        entries.push(ItemEntry {
            identifier: item.description.identifier,
            id: Item::Air.id(),
            block_placer: placed.map(|block| block.default_state_id),
            container_slots: placed.and_then(|block| block.container_slots),
            crafting_remainder,
        });
        paths.push(path);
    }
    ItemDefinitions::from_entries(&items, entries).map_err(|error| match error {
        ItemTableError::Duplicate(duplicate) => match paths.get(duplicate.second) {
            Some(file) => ItemCorpusError::DuplicateIdentifier {
                item: duplicate.identifier.as_str().to_owned(),
                file: file.clone(),
            },
            None => ItemCorpusError::Table(ItemTableError::Duplicate(duplicate)),
        },
        other => ItemCorpusError::Table(other),
    })
}

#[derive(Debug, thiserror::Error)]
pub enum ItemCorpusError {
    #[error("the registries hold no item registry")]
    NoItemRegistry,
    #[error("`{path}` read as zero bytes")]
    Empty { path: String },
    #[error("failed to parse `{path}`: {source}")]
    Parse {
        path: String,
        source: serde_json::Error,
    },
    #[error("`{path}`: {source}")]
    Resolve { path: String, source: SavedError },
    #[error("`{path}` has format_version `{found}`, expected `{FORMAT_VERSION}`")]
    FormatVersion { path: String, found: String },
    #[error("`{file}` has protocol_id {found} where {expected} was expected")]
    ProtocolIds {
        expected: u16,
        found: u16,
        file: String,
    },
    #[error(transparent)]
    Table(#[from] ItemTableError),
    #[error("`{item}` places `{block}`, which the block corpus lacks")]
    UnknownBlock { item: String, block: String },
    #[error("`{file}` redefines `{item}`")]
    DuplicateIdentifier { item: String, file: String },
}
