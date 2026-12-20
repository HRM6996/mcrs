use bevy_app::App;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use mcrs_minecraft_nbt::nbt_tag::NbtCompound;
use mcrs_minecraft_nbt::nbt_tag::NbtTag;
use mcrs_minecraft_nbt_serde::tag_deserializer::from_tag;
use mcrs_minecraft_nbt_serde::tag_serializer::to_nbt_tag;
use mcrs_minecraft_save::PlayerDat;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersistScope {
    Persisted,
    TravelOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CaptureCause {
    Autosave,
    Leave,
    DimensionChange,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PersistedSnapshot {
    fields: BTreeMap<&'static str, NbtTag>,
    unreadable: bool,
}

impl IntoIterator for PersistedSnapshot {
    type Item = (&'static str, NbtTag);
    type IntoIter = std::collections::btree_map::IntoIter<&'static str, NbtTag>;

    fn into_iter(self) -> Self::IntoIter {
        self.fields.into_iter()
    }
}

impl PersistedSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_dat(
        dat: &PlayerDat,
        registry: &PersistedRegistry,
        path: &Path,
    ) -> Result<Self, PersistedError> {
        let mut snapshot = Self::default();
        for (key, tag) in &dat.root.child_tags {
            let claimed =
                registry
                    .file_key(key)
                    .ok_or_else(|| PersistedError::UnclaimedFileKey {
                        path: path.display().to_string(),
                        key: key.clone(),
                    })?;
            snapshot.insert(claimed, tag.clone());
        }
        Ok(snapshot)
    }

    #[must_use]
    pub fn into_compound(self) -> NbtCompound {
        let mut root = NbtCompound::new();
        for (key, tag) in self {
            root.put(key, tag);
        }
        root
    }

    #[must_use]
    pub fn unreadable() -> Self {
        Self {
            unreadable: true,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn is_unreadable(&self) -> bool {
        self.unreadable
    }

    pub fn insert(&mut self, key: &'static str, tag: NbtTag) -> Option<NbtTag> {
        self.fields.insert(key, tag)
    }

    pub fn remove(&mut self, key: &str) -> Option<NbtTag> {
        self.fields.remove(key)
    }

    pub fn get(&self, key: &str) -> Option<&NbtTag> {
        self.fields.get(key)
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &NbtTag)> {
        self.fields.iter().map(|(key, tag)| (*key, tag))
    }

    pub fn get_as<T: DeserializeOwned>(
        &self,
        keys: &[&'static str],
    ) -> Result<Option<T>, PersistedError> {
        let Some(tag) = self.joined(keys) else {
            return Ok(None);
        };
        decode(keys.first().copied().unwrap_or_default(), tag).map(Some)
    }

    pub fn put<T: Serialize>(
        &mut self,
        keys: &[&'static str],
        value: &T,
    ) -> Result<(), PersistedError> {
        let key = keys.first().copied().unwrap_or_default();
        let tag = to_nbt_tag(value).map_err(|source| PersistedError::Encode { key, source })?;
        self.put_tag(keys, tag)
    }

    fn put_tag(&mut self, keys: &[&'static str], tag: NbtTag) -> Result<(), PersistedError> {
        match (keys, tag) {
            ([key], tag) => {
                self.fields.insert(key, tag);
            }
            (keys, NbtTag::Compound(compound)) => {
                for (name, tag) in compound.child_tags {
                    let key = keys
                        .iter()
                        .copied()
                        .find(|key| *key == name)
                        .ok_or(PersistedError::UnknownKey(name))?;
                    self.fields.insert(key, tag);
                }
            }
            _ => return Err(PersistedError::NotACompound(keys.join(","))),
        }
        Ok(())
    }

    fn joined(&self, keys: &[&'static str]) -> Option<NbtTag> {
        match keys {
            [] => None,
            [key] => self.fields.get(key).cloned(),
            keys => {
                let mut compound = NbtCompound::new();
                for key in keys {
                    if let Some(tag) = self.fields.get(key) {
                        compound.put(key, tag.clone());
                    }
                }
                (!compound.child_tags.is_empty()).then_some(NbtTag::Compound(compound))
            }
        }
    }
}

fn decode<T: DeserializeOwned>(key: &'static str, tag: NbtTag) -> Result<T, PersistedError> {
    from_tag(tag).map_err(|source| PersistedError::Decode { key, source })
}

pub trait PersistedForm<T>: Serialize + DeserializeOwned {
    fn from_value(value: &T) -> Self;

    fn into_value(self) -> Result<T, String>;
}

type Capture = fn(&World, Entity, CaptureCause) -> Result<Option<NbtTag>, PersistedError>;
type Apply = fn(&mut World, Entity, &NbtTag) -> Result<(), PersistedError>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum CodecOrigin {
    Local,
    Imported,
}

#[derive(Clone, Copy)]
struct PersistedCodec {
    keys: &'static [&'static str],
    scope: PersistScope,
    capture: Capture,
    apply: Apply,
    origin: CodecOrigin,
}

#[derive(Default, Resource)]
pub struct PersistedRegistry {
    codecs: Vec<PersistedCodec>,
}

impl PersistedRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn check_overlap(&self, keys: &'static [&'static str]) -> Result<(), PersistedError> {
        for codec in &self.codecs {
            let overlaps = codec.keys.iter().any(|key| keys.contains(key));
            if overlaps && codec.keys != keys {
                return Err(PersistedError::OverlappingKeys {
                    keys,
                    existing: codec.keys,
                });
            }
        }
        Ok(())
    }

    pub fn register_codec(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
        capture: Capture,
        apply: Apply,
    ) -> Result<(), PersistedError> {
        self.check_overlap(keys)?;
        self.codecs.retain(|codec| codec.keys != keys);
        self.codecs.push(PersistedCodec {
            keys,
            scope,
            capture,
            apply,
            origin: CodecOrigin::Local,
        });
        Ok(())
    }

    pub fn import_registered(&mut self, source: &Self) -> Result<(), PersistedError> {
        let local = || {
            source
                .codecs
                .iter()
                .filter(|codec| codec.origin == CodecOrigin::Local)
        };
        for codec in local() {
            self.check_overlap(codec.keys)?;
        }
        for codec in local() {
            self.codecs.retain(|existing| existing.keys != codec.keys);
            self.codecs.push(PersistedCodec {
                origin: CodecOrigin::Imported,
                ..*codec
            });
        }
        Ok(())
    }

    pub fn import_missing(&mut self, source: &Self) -> Result<(), PersistedError> {
        for codec in source
            .codecs
            .iter()
            .filter(|codec| codec.origin == CodecOrigin::Local)
        {
            if !self
                .codecs
                .iter()
                .any(|existing| existing.keys == codec.keys)
            {
                self.check_overlap(codec.keys)?;
            }
        }
        for codec in source
            .codecs
            .iter()
            .filter(|codec| codec.origin == CodecOrigin::Local)
        {
            if !self
                .codecs
                .iter()
                .any(|existing| existing.keys == codec.keys)
            {
                self.codecs.push(PersistedCodec {
                    origin: CodecOrigin::Imported,
                    ..*codec
                });
            }
        }
        Ok(())
    }

    pub fn register<T>(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
    ) -> Result<(), PersistedError>
    where
        T: Component + Serialize + DeserializeOwned,
    {
        self.register_codec(keys, scope, capture_component::<T>, apply_component::<T>)
    }

    pub fn register_as<T, F>(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
    ) -> Result<(), PersistedError>
    where
        T: Component,
        F: PersistedForm<T>,
    {
        self.register_codec(keys, scope, capture_form::<T, F>, apply_form::<T, F>)
    }

    pub fn file_keys(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.codecs
            .iter()
            .filter(|codec| codec.scope == PersistScope::Persisted)
            .flat_map(|codec| codec.keys.iter().copied())
    }

    pub fn file_key(&self, key: &str) -> Option<&'static str> {
        self.file_keys().find(|claimed| *claimed == key)
    }

    pub fn capture(
        &self,
        world: &World,
        entity: Entity,
        cause: CaptureCause,
    ) -> Result<PersistedSnapshot, PersistedError> {
        self.capture_scoped(world, entity, cause, |_| true)
    }

    pub fn capture_file(
        &self,
        world: &World,
        entity: Entity,
        cause: CaptureCause,
    ) -> Result<PersistedSnapshot, PersistedError> {
        self.capture_scoped(world, entity, cause, |scope| {
            scope == PersistScope::Persisted
        })
    }

    fn capture_scoped(
        &self,
        world: &World,
        entity: Entity,
        cause: CaptureCause,
        wanted: impl Fn(PersistScope) -> bool,
    ) -> Result<PersistedSnapshot, PersistedError> {
        let mut snapshot = PersistedSnapshot::new();
        for codec in self.codecs.iter().filter(|codec| wanted(codec.scope)) {
            if let Some(tag) = (codec.capture)(world, entity, cause)? {
                snapshot.put_tag(codec.keys, tag)?;
            }
        }
        Ok(snapshot)
    }

    pub fn apply(
        &self,
        world: &mut World,
        entity: Entity,
        snapshot: &PersistedSnapshot,
    ) -> Result<(), PersistedError> {
        for key in snapshot.fields.keys() {
            if !self.codecs.iter().any(|codec| codec.keys.contains(key)) {
                return Err(PersistedError::UnknownKey((*key).to_owned()));
            }
        }
        for codec in &self.codecs {
            let Some(tag) = snapshot.joined(codec.keys) else {
                continue;
            };
            (codec.apply)(world, entity, &tag)?;
        }
        Ok(())
    }
}

pub trait PersistedAppExt {
    fn register_persisted<T>(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
    ) -> &mut Self
    where
        T: Component + Serialize + DeserializeOwned;

    fn register_persisted_as<T, F>(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
    ) -> &mut Self
    where
        T: Component,
        F: PersistedForm<T>;

    fn register_persisted_codec(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
        capture: Capture,
        apply: Apply,
    ) -> &mut Self;
}

impl PersistedAppExt for App {
    fn register_persisted<T>(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
    ) -> &mut Self
    where
        T: Component + Serialize + DeserializeOwned,
    {
        self.world_mut()
            .get_resource_or_init::<PersistedRegistry>()
            .register::<T>(keys, scope)
            .unwrap_or_else(|err| tracing::error!("persisted codec not registered: {err}"));
        self
    }

    fn register_persisted_as<T, F>(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
    ) -> &mut Self
    where
        T: Component,
        F: PersistedForm<T>,
    {
        self.world_mut()
            .get_resource_or_init::<PersistedRegistry>()
            .register_as::<T, F>(keys, scope)
            .unwrap_or_else(|err| tracing::error!("persisted codec not registered: {err}"));
        self
    }

    fn register_persisted_codec(
        &mut self,
        keys: &'static [&'static str],
        scope: PersistScope,
        capture: Capture,
        apply: Apply,
    ) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<PersistedRegistry>()
            .register_codec(keys, scope, capture, apply)
            .unwrap_or_else(|err| tracing::error!("persisted codec not registered: {err}"));
        self
    }
}

fn capture_component<T>(
    world: &World,
    entity: Entity,
    _: CaptureCause,
) -> Result<Option<NbtTag>, PersistedError>
where
    T: Component + Serialize,
{
    let Some(component) = world.get::<T>(entity) else {
        return Ok(None);
    };
    to_nbt_tag(component)
        .map(Some)
        .map_err(|source| PersistedError::Encode {
            key: std::any::type_name::<T>(),
            source,
        })
}

fn apply_component<T>(world: &mut World, entity: Entity, tag: &NbtTag) -> Result<(), PersistedError>
where
    T: Component + DeserializeOwned,
{
    let component: T = decode(std::any::type_name::<T>(), tag.clone())?;
    insert(world, entity, component)
}

fn capture_form<T, F>(
    world: &World,
    entity: Entity,
    _: CaptureCause,
) -> Result<Option<NbtTag>, PersistedError>
where
    T: Component,
    F: PersistedForm<T>,
{
    let Some(component) = world.get::<T>(entity) else {
        return Ok(None);
    };
    to_nbt_tag(&F::from_value(component))
        .map(Some)
        .map_err(|source| PersistedError::Encode {
            key: std::any::type_name::<T>(),
            source,
        })
}

fn apply_form<T, F>(world: &mut World, entity: Entity, tag: &NbtTag) -> Result<(), PersistedError>
where
    T: Component,
    F: PersistedForm<T>,
{
    let key = std::any::type_name::<T>();
    let form: F = decode(key, tag.clone())?;
    let component = form
        .into_value()
        .map_err(|message| PersistedError::Decode {
            key,
            source: mcrs_minecraft_nbt::Error::SerdeError(message),
        })?;
    insert(world, entity, component)
}

fn insert<T: Component>(
    world: &mut World,
    entity: Entity,
    component: T,
) -> Result<(), PersistedError> {
    world
        .get_entity_mut(entity)
        .map_err(|_| PersistedError::NoEntity(entity))?
        .insert(component);
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum PersistedError {
    #[error("no entity {0:?}")]
    NoEntity(Entity),
    #[error("the key {0} is not registered")]
    UnknownKey(String),
    #[error("the value over the keys {0} is not a compound")]
    NotACompound(String),
    #[error("no persisted-component registry")]
    NoRegistry,
    #[error("{path}: no component claims the key `{key}`")]
    UnclaimedFileKey { path: String, key: String },
    #[error(
        "the codec over {keys:?} shares some keys, but not all, with the codec over {existing:?}"
    )]
    OverlappingKeys {
        keys: &'static [&'static str],
        existing: &'static [&'static str],
    },
    #[error("the player has no {0}")]
    Incomplete(&'static str),
    #[error("encoding {key}: {source}")]
    Encode {
        key: &'static str,
        source: mcrs_minecraft_nbt::Error,
    },
    #[error("decoding {key}: {source}")]
    Decode {
        key: &'static str,
        source: mcrs_minecraft_nbt::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::world::World;
    use serde::{Deserialize, Serialize};

    #[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Counter(u32);

    #[test]
    fn a_codec_that_shares_some_keys_with_another_is_refused_and_changes_nothing() {
        let mut registry = PersistedRegistry::new();
        registry
            .register::<Counter>(&["X", "Y"], PersistScope::Persisted)
            .unwrap();
        let refused = registry.register::<Counter>(&["X"], PersistScope::Persisted);

        assert!(matches!(
            refused,
            Err(PersistedError::OverlappingKeys {
                keys: ["X"],
                existing: ["X", "Y"]
            })
        ));
        assert_eq!(registry.file_keys().collect::<Vec<_>>(), ["X", "Y"]);
    }

    #[test]
    fn a_codec_over_the_same_keys_replaces_the_first() {
        let mut registry = PersistedRegistry::new();
        registry
            .register::<Counter>(&["X", "Y"], PersistScope::TravelOnly)
            .unwrap();
        registry
            .register::<Counter>(&["X", "Y"], PersistScope::Persisted)
            .unwrap();
        assert_eq!(registry.file_keys().collect::<Vec<_>>(), ["X", "Y"]);
    }

    #[test]
    fn a_registered_component_survives_a_snapshot_round_trip() {
        let mut world = World::new();
        let entity = world.spawn(Counter(7)).id();
        let mut registry = PersistedRegistry::new();
        registry
            .register::<Counter>(&["test:counter"], PersistScope::Persisted)
            .unwrap();

        let snapshot = registry
            .capture(&world, entity, CaptureCause::Autosave)
            .unwrap();
        world.despawn(entity);
        let entity = world.spawn_empty().id();
        registry.apply(&mut world, entity, &snapshot).unwrap();

        assert_eq!(world.get::<Counter>(entity), Some(&Counter(7)));
    }

    #[test]
    fn a_component_that_is_not_there_is_not_saved() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let mut registry = PersistedRegistry::new();
        registry
            .register::<Counter>(&["test:counter"], PersistScope::Persisted)
            .unwrap();

        let snapshot = registry
            .capture(&world, entity, CaptureCause::Autosave)
            .unwrap();

        assert!(snapshot.is_empty());
    }

    #[test]
    fn an_unknown_snapshot_key_is_an_error() {
        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let registry = PersistedRegistry::new();
        let mut snapshot = PersistedSnapshot::new();
        snapshot.insert("test:unknown", NbtTag::Int(1));

        let error = registry.apply(&mut world, entity, &snapshot).unwrap_err();

        assert!(matches!(error, PersistedError::UnknownKey(key) if key == "test:unknown"));
    }

    #[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Spot {
        #[serde(rename = "X")]
        x: i32,
        #[serde(rename = "Y")]
        y: i32,
    }

    #[test]
    fn a_component_over_two_keys_is_stored_under_each_key() {
        let mut world = World::new();
        let entity = world.spawn(Spot { x: 1, y: 2 }).id();
        let mut registry = PersistedRegistry::new();
        registry
            .register::<Spot>(&["X", "Y"], PersistScope::Persisted)
            .unwrap();

        let snapshot = registry
            .capture(&world, entity, CaptureCause::Autosave)
            .unwrap();
        assert_eq!(snapshot.get("X"), Some(&NbtTag::Int(1)));
        assert_eq!(snapshot.get("Y"), Some(&NbtTag::Int(2)));

        let other = world.spawn_empty().id();
        registry.apply(&mut world, other, &snapshot).unwrap();
        assert_eq!(world.get::<Spot>(other), Some(&Spot { x: 1, y: 2 }));
    }

    #[test]
    fn a_travel_only_component_is_not_in_the_file_capture() {
        let mut world = World::new();
        let entity = world.spawn(Counter(7)).id();
        let mut registry = PersistedRegistry::new();
        registry
            .register::<Counter>(&["test:counter"], PersistScope::TravelOnly)
            .unwrap();

        assert!(
            registry
                .capture_file(&world, entity, CaptureCause::Autosave)
                .unwrap()
                .is_empty()
        );
        assert!(
            !registry
                .capture(&world, entity, CaptureCause::DimensionChange)
                .unwrap()
                .is_empty()
        );
        assert_eq!(registry.file_key("test:counter"), None);
    }

    fn capture_const<const V: i32>(
        _: &World,
        _: Entity,
        _: CaptureCause,
    ) -> Result<Option<NbtTag>, PersistedError> {
        Ok(Some(NbtTag::Int(V)))
    }

    fn apply_counter_const<const V: u32>(
        world: &mut World,
        entity: Entity,
        _: &NbtTag,
    ) -> Result<(), PersistedError> {
        insert(world, entity, Counter(V))
    }

    #[test]
    fn import_registered_copies_only_local_codecs_and_is_atomic_on_overlap() {
        let mut donor = PersistedRegistry::new();
        donor
            .register::<Counter>(&["I"], PersistScope::Persisted)
            .unwrap();

        let mut source = PersistedRegistry::new();
        source.import_registered(&donor).unwrap();
        source
            .register::<Counter>(&["Z"], PersistScope::Persisted)
            .unwrap();
        source
            .register::<Counter>(&["X", "Y"], PersistScope::TravelOnly)
            .unwrap();

        let mut target = PersistedRegistry::new();
        target
            .register::<Counter>(&["X", "Y"], PersistScope::Persisted)
            .unwrap();
        target.import_registered(&source).unwrap();
        assert_eq!(target.file_keys().collect::<Vec<_>>(), ["Z"]);
        assert_eq!(target.file_key("I"), None);
        assert_eq!(target.file_key("X"), None);

        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let mut replace_check = PersistedRegistry::new();
        replace_check
            .register_codec(
                &["R"],
                PersistScope::Persisted,
                capture_const::<1>,
                apply_counter_const::<1>,
            )
            .unwrap();
        let mut replacer = PersistedRegistry::new();
        replacer
            .register_codec(
                &["R"],
                PersistScope::TravelOnly,
                capture_const::<2>,
                apply_counter_const::<2>,
            )
            .unwrap();
        replace_check.import_registered(&replacer).unwrap();
        assert_eq!(replace_check.file_key("R"), None);
        assert_eq!(
            replace_check
                .capture(&world, entity, CaptureCause::Autosave)
                .unwrap()
                .get("R"),
            Some(&NbtTag::Int(2))
        );

        let mut downstream = PersistedRegistry::new();
        downstream.import_registered(&target).unwrap();
        assert_eq!(downstream.file_keys().count(), 0);

        let mut atomic_target = PersistedRegistry::new();
        atomic_target
            .register::<Counter>(&["X", "Y"], PersistScope::Persisted)
            .unwrap();
        let mut overlapping = PersistedRegistry::new();
        overlapping
            .register::<Counter>(&["W"], PersistScope::Persisted)
            .unwrap();
        overlapping
            .register::<Counter>(&["X"], PersistScope::Persisted)
            .unwrap();
        let refused = atomic_target.import_registered(&overlapping);
        assert!(matches!(
            refused,
            Err(PersistedError::OverlappingKeys {
                keys: ["X"],
                existing: ["X", "Y"]
            })
        ));
        assert_eq!(atomic_target.file_keys().collect::<Vec<_>>(), ["X", "Y"]);
    }

    #[test]
    fn import_missing_keeps_existing_codecs_skips_imported_and_is_atomic_on_overlap() {
        let mut donor = PersistedRegistry::new();
        donor
            .register::<Counter>(&["I"], PersistScope::Persisted)
            .unwrap();

        let mut source = PersistedRegistry::new();
        source.import_registered(&donor).unwrap();
        source
            .register::<Counter>(&["Z"], PersistScope::Persisted)
            .unwrap();
        source
            .register_codec(
                &["K"],
                PersistScope::TravelOnly,
                capture_const::<2>,
                apply_counter_const::<2>,
            )
            .unwrap();

        let mut target = PersistedRegistry::new();
        target
            .register_codec(
                &["K"],
                PersistScope::Persisted,
                capture_const::<1>,
                apply_counter_const::<1>,
            )
            .unwrap();
        target.import_missing(&source).unwrap();
        assert_eq!(target.file_keys().collect::<Vec<_>>(), ["K", "Z"]);
        assert_eq!(target.file_key("I"), None);

        let mut world = World::new();
        let entity = world.spawn_empty().id();
        let captured = target
            .capture_file(&world, entity, CaptureCause::Autosave)
            .unwrap();
        assert_eq!(captured.get("K"), Some(&NbtTag::Int(1)));
        target.apply(&mut world, entity, &captured).unwrap();
        assert_eq!(world.get::<Counter>(entity), Some(&Counter(1)));

        let mut downstream = PersistedRegistry::new();
        downstream.import_registered(&target).unwrap();
        assert_eq!(downstream.file_keys().collect::<Vec<_>>(), ["K"]);
        assert_eq!(downstream.file_key("Z"), None);

        let mut atomic_target = PersistedRegistry::new();
        atomic_target
            .register::<Counter>(&["X", "Y"], PersistScope::Persisted)
            .unwrap();
        let mut overlapping = PersistedRegistry::new();
        overlapping
            .register::<Counter>(&["W"], PersistScope::Persisted)
            .unwrap();
        overlapping
            .register::<Counter>(&["X"], PersistScope::Persisted)
            .unwrap();
        let refused = atomic_target.import_missing(&overlapping);
        assert!(matches!(
            refused,
            Err(PersistedError::OverlappingKeys {
                keys: ["X"],
                existing: ["X", "Y"]
            })
        ));
        assert_eq!(atomic_target.file_keys().collect::<Vec<_>>(), ["X", "Y"]);
    }
}
