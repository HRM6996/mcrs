use crate::asset::read_whole;
use bevy_app::App;
use bevy_asset::AssetApp;
use bevy_asset::io::{
    AssetReader, AssetReaderError, AssetSource, AssetSourceBuilder, AssetSourceId,
    ErasedAssetReader, PathStream, Reader, VecReader,
};
use bevy_ecs::resource::Resource;
use bevy_tasks::futures_lite::StreamExt;
use mcrs_minecraft_datapack::{PACKS_ROOT, VANILLA_ROOT, below_vanilla_root};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub async fn pack_names(reader: &dyn ErasedAssetReader) -> Vec<String> {
    let Ok(mut listing) = reader.read_directory(Path::new(PACKS_ROOT)).await else {
        return Vec::new();
    };
    let mut names = Vec::new();
    while let Some(path) = listing.next().await {
        if is_local_pack(reader, &path).await
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    names
}

pub async fn is_directory(reader: &dyn ErasedAssetReader, path: &Path) -> bool {
    match reader.is_directory(path).await {
        Ok(directory) => directory,
        Err(AssetReaderError::NotFound(_)) => false,
        Err(error) => {
            tracing::warn!(path = %path.display(), "cannot tell whether this is a directory: {error}");
            false
        }
    }
}

async fn is_local_pack(reader: &dyn ErasedAssetReader, pack: &Path) -> bool {
    is_directory(reader, pack).await
        && reader.read(&pack.join("pack.mcmeta")).await.is_ok()
        && !is_directory(reader, &pack.join("data")).await
}

#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct PackRoots {
    pub assets: String,
    pub vanilla: PathBuf,
}

pub struct VanillaRoot {
    assets: Box<dyn ErasedAssetReader>,
    vanilla: Box<dyn ErasedAssetReader>,
}

impl VanillaRoot {
    pub fn new(assets: Box<dyn ErasedAssetReader>, vanilla: Box<dyn ErasedAssetReader>) -> Self {
        Self { assets, vanilla }
    }

    fn route<'a>(&'a self, path: &'a Path) -> (&'a dyn ErasedAssetReader, &'a Path) {
        match below_vanilla_root(path) {
            Some(below) => (&*self.vanilla, below),
            None => (&*self.assets, path),
        }
    }
}

impl AssetReader for VanillaRoot {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<Box<dyn Reader + 'a>, AssetReaderError> {
        let (reader, path) = self.route(path);
        reader.read(path).await
    }

    async fn read_meta<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<dyn Reader + 'a>, AssetReaderError> {
        let (reader, path) = self.route(path);
        reader.read_meta(path).await
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        match below_vanilla_root(path) {
            Some(below) => {
                let listing = self.vanilla.read_directory(below).await?;
                Ok(Box::new(
                    listing.map(|path| Path::new(VANILLA_ROOT).join(path)),
                ))
            }
            None => self.assets.read_directory(path).await,
        }
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        let (reader, path) = self.route(path);
        reader.is_directory(path).await
    }
}

pub fn pack_files_reader(
    roots: &PackRoots,
) -> impl FnMut() -> Box<dyn ErasedAssetReader> + Send + Sync + use<> {
    let mut assets = AssetSource::get_default_reader(roots.assets.clone());
    let vanilla = roots.vanilla.clone();
    move || Box::new(VanillaRoot::new(assets(), directory_reader(&vanilla)))
}

#[cfg(not(target_arch = "wasm32"))]
fn directory_reader(path: &Path) -> Box<dyn ErasedAssetReader> {
    Box::new(bevy_asset::io::file::FileAssetReader::new(path))
}

#[cfg(target_arch = "wasm32")]
fn directory_reader(path: &Path) -> Box<dyn ErasedAssetReader> {
    AssetSource::get_default_reader(path.to_string_lossy().into_owned())()
}

pub struct PackLayers {
    inner: Box<dyn ErasedAssetReader>,
    packs: OnceLock<Vec<String>>,
    builtin: Option<BuiltinAsset>,
    overlays: Vec<Box<dyn ErasedAssetReader>>,
}

impl PackLayers {
    pub fn new(inner: Box<dyn ErasedAssetReader>) -> Self {
        PackLayers {
            inner,
            packs: OnceLock::new(),
            builtin: None,
            overlays: Vec::new(),
        }
    }

    pub fn with_overlay(mut self, overlay: Box<dyn ErasedAssetReader>) -> Self {
        self.overlays.push(overlay);
        self
    }

    pub fn push_overlay(&mut self, overlay: Box<dyn ErasedAssetReader>) {
        self.overlays.push(overlay);
    }

    async fn packs(&self) -> &[String] {
        if let Some(packs) = self.packs.get() {
            packs
        } else {
            let found = pack_names(&*self.inner).await;
            self.packs.get_or_init(|| found)
        }
    }

    fn read_builtin(&self, path: &Path) -> Option<Vec<u8>> {
        self.builtin
            .zip(path.to_str())
            .and_then(|(builtin, path)| builtin(path))
    }

    async fn read_from_packs(&self, path: &Path) -> Result<Option<Vec<u8>>, AssetReaderError> {
        for pack in self.packs().await.iter().rev() {
            if let Some(bytes) = read_optional(&*self.inner, &pack_path(pack, path)).await? {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }

    async fn read_lang(&self, path: &Path) -> Result<Vec<u8>, AssetReaderError> {
        let normalized = normalize_curdir(path);
        let lookup = normalized.as_path();
        let mut layers = Vec::new();
        if let Some(bytes) = read_optional(&*self.inner, lookup).await? {
            layers.push(bytes);
        }
        if let Some(bytes) = self.read_builtin(lookup) {
            layers.push(bytes);
        }
        for pack in self.packs().await {
            if let Some(bytes) = read_optional(&*self.inner, &pack_path(pack, lookup)).await? {
                layers.push(bytes);
            }
        }
        for overlay in &self.overlays {
            if let Some(bytes) = read_optional(&**overlay, lookup).await? {
                layers.push(bytes);
            }
        }
        merge_lang_layers(path, layers)
    }
}

fn normalize_curdir(path: &Path) -> PathBuf {
    path.components()
        .filter(|part| !matches!(part, Component::CurDir))
        .collect()
}

fn is_lang_file(path: &Path) -> bool {
    if path
        .to_str()
        .is_none_or(|s| s.ends_with('/') || s.ends_with('\\'))
    {
        return false;
    }
    let mut parts = path
        .components()
        .filter(|part| !matches!(part, Component::CurDir));
    matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (
            Some(Component::Normal(_)),
            Some(Component::Normal(dir)),
            Some(Component::Normal(file)),
            None,
        ) if dir == "lang" && Path::new(file).extension().is_some_and(|ext| ext == "json")
    )
}

fn pack_path(pack: &str, path: &Path) -> PathBuf {
    let mut out = Path::new(PACKS_ROOT).join(pack);
    for part in path.components() {
        if !matches!(part, Component::CurDir) {
            out.push(part);
        }
    }
    out
}

fn invalid_data(path: &Path, error: serde_json::Error) -> AssetReaderError {
    AssetReaderError::Io(Arc::new(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{}: {error}", path.display()),
    )))
}

fn merge_lang_layers(path: &Path, layers: Vec<Vec<u8>>) -> Result<Vec<u8>, AssetReaderError> {
    let mut iter = layers.into_iter();
    let Some(first) = iter.next() else {
        return Err(AssetReaderError::NotFound(path.to_path_buf()));
    };
    let Some(second) = iter.next() else {
        return Ok(first);
    };
    let mut merged: BTreeMap<String, serde_json::Value> =
        serde_json::from_slice(&first).map_err(|error| invalid_data(path, error))?;
    for bytes in std::iter::once(second).chain(iter) {
        let layer: BTreeMap<String, serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|error| invalid_data(path, error))?;
        merged.extend(layer);
    }
    serde_json::to_vec(&merged).map_err(|error| invalid_data(path, error))
}

async fn read_optional(
    reader: &dyn ErasedAssetReader,
    path: &Path,
) -> Result<Option<Vec<u8>>, AssetReaderError> {
    match read_whole(reader, path).await {
        Ok(bytes) => Ok(Some(bytes)),
        Err(AssetReaderError::NotFound(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn read_meta_optional(
    reader: &dyn ErasedAssetReader,
    path: &Path,
) -> Result<Option<Vec<u8>>, AssetReaderError> {
    match reader.read_meta(path).await {
        Ok(mut meta) => {
            let mut bytes = Vec::new();
            meta.read_to_end(&mut bytes).await?;
            Ok(Some(bytes))
        }
        Err(AssetReaderError::NotFound(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

async fn is_dir_optional(
    reader: &dyn ErasedAssetReader,
    path: &Path,
) -> Result<bool, AssetReaderError> {
    match reader.is_directory(path).await {
        Ok(directory) => Ok(directory),
        Err(AssetReaderError::NotFound(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

async fn collect_dir(
    reader: &dyn ErasedAssetReader,
    path: &Path,
    strip_prefix: Option<&Path>,
    entries: &mut BTreeSet<PathBuf>,
) -> Result<bool, AssetReaderError> {
    let mut stream = match reader.read_directory(path).await {
        Ok(stream) => stream,
        Err(AssetReaderError::NotFound(_)) => return Ok(false),
        Err(error) => return Err(error),
    };
    while let Some(entry) = stream.next().await {
        let entry = match strip_prefix {
            Some(prefix) => match entry.strip_prefix(prefix) {
                Ok(rel) => rel.to_path_buf(),
                Err(_) => continue,
            },
            None => entry,
        };
        entries.insert(entry);
    }
    Ok(true)
}

pub type BuiltinAsset = fn(&str) -> Option<Vec<u8>>;

#[derive(Resource, Clone, Debug)]
pub struct PackLayering {
    pub local_packs: Vec<String>,
    pub builtin: BuiltinAsset,
}

pub fn layered_reader(
    inner: Box<dyn ErasedAssetReader>,
    layering: &PackLayering,
) -> Box<dyn ErasedAssetReader> {
    let mut packs = layering.local_packs.clone();
    packs.sort();
    Box::new(PackLayers {
        inner,
        packs: OnceLock::from(packs),
        builtin: Some(layering.builtin),
        overlays: Vec::new(),
    })
}

pub fn layered_file_source(roots: &PackRoots, layering: &PackLayering) -> AssetSourceBuilder {
    let mut files = pack_files_reader(roots);
    let layering = layering.clone();
    AssetSourceBuilder::platform_default(&roots.assets, None)
        .with_reader(move || layered_reader(files(), &layering))
}

pub const PACK_FILES: &str = "pack_files";

pub fn register_pack_sources(app: &mut App, roots: &PackRoots, layering: PackLayering) {
    app.register_asset_source(
        AssetSourceId::Default,
        layered_file_source(roots, &layering),
    );
    app.register_asset_source(
        PACK_FILES,
        AssetSourceBuilder::platform_default(&roots.assets, None)
            .with_reader(pack_files_reader(roots)),
    );
    app.insert_resource(roots.clone());
    app.insert_resource(layering);
}

impl AssetReader for PackLayers {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<Box<dyn Reader + 'a>, AssetReaderError> {
        if is_lang_file(path) {
            return Ok(Box::new(VecReader::new(self.read_lang(path).await?)));
        }
        for overlay in self.overlays.iter().rev() {
            if let Some(bytes) = read_optional(&**overlay, path).await? {
                return Ok(Box::new(VecReader::new(bytes)));
            }
        }
        if let Some(bytes) = self.read_from_packs(path).await? {
            return Ok(Box::new(VecReader::new(bytes)));
        }
        match self.read_builtin(path) {
            Some(bytes) => Ok(Box::new(VecReader::new(bytes))),
            None => self.inner.read(path).await,
        }
    }

    async fn read_meta<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<dyn Reader + 'a>, AssetReaderError> {
        for overlay in self.overlays.iter().rev() {
            if let Some(bytes) = read_meta_optional(&**overlay, path).await? {
                return Ok(Box::new(VecReader::new(bytes)));
            }
        }
        for pack in self.packs().await.iter().rev() {
            if let Some(bytes) = read_meta_optional(&*self.inner, &pack_path(pack, path)).await? {
                return Ok(Box::new(VecReader::new(bytes)));
            }
        }
        self.inner.read_meta(path).await
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        let mut entries = BTreeSet::new();
        let mut found = collect_dir(&*self.inner, path, None, &mut entries).await?;
        for pack in self.packs().await {
            let prefix = Path::new(PACKS_ROOT).join(pack);
            found |= collect_dir(
                &*self.inner,
                &pack_path(pack, path),
                Some(&prefix),
                &mut entries,
            )
            .await?;
        }
        for overlay in &self.overlays {
            found |= collect_dir(&**overlay, path, None, &mut entries).await?;
        }
        if found {
            Ok(Box::new(bevy_tasks::futures_lite::stream::iter(entries)))
        } else {
            Err(AssetReaderError::NotFound(path.to_path_buf()))
        }
    }

    async fn is_directory<'a>(&'a self, path: &'a Path) -> Result<bool, AssetReaderError> {
        if is_dir_optional(&*self.inner, path).await? {
            return Ok(true);
        }
        for pack in self.packs().await {
            if is_dir_optional(&*self.inner, &pack_path(pack, path)).await? {
                return Ok(true);
            }
        }
        for overlay in &self.overlays {
            if is_dir_optional(&**overlay, path).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_asset::io::memory::{Dir, MemoryAssetReader};

    fn layered(files: &[(&str, &str)]) -> PackLayers {
        let root = Dir::default();
        for (path, text) in files {
            root.insert_asset_text(Path::new(path), text);
        }
        PackLayers::new(Box::new(MemoryAssetReader { root }))
    }

    fn read(layers: &dyn ErasedAssetReader, path: &str) -> Result<String, AssetReaderError> {
        let bytes = bevy_tasks::block_on(read_whole(layers, Path::new(path)))?;
        Ok(String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn a_built_in_replaces_a_vanilla_file_and_yields_to_a_named_pack() {
        let root = Dir::default();
        root.insert_asset_text(Path::new("minecraft/in_root.json"), "root");
        root.insert_asset_text(Path::new("minecraft/root_only.json"), "root");
        root.insert_asset_text(Path::new("mcrs/datapacks/a/pack.mcmeta"), "{}");
        root.insert_asset_text(Path::new("mcrs/datapacks/a/minecraft/in_pack.json"), "pack");
        root.insert_asset_text(Path::new("mcrs/datapacks/unnamed/pack.mcmeta"), "{}");
        root.insert_asset_text(
            Path::new("mcrs/datapacks/unnamed/minecraft/root_only.json"),
            "unnamed",
        );
        let layering = PackLayering {
            local_packs: vec!["a".to_owned()],
            builtin: |path| {
                (path != "minecraft/root_only.json")
                    .then(|| format!("built-in {path}").into_bytes())
            },
        };
        let reader = layered_reader(Box::new(MemoryAssetReader { root }), &layering);

        assert_eq!(
            read(&*reader, "minecraft/in_root.json").unwrap(),
            "built-in minecraft/in_root.json"
        );
        assert_eq!(read(&*reader, "minecraft/in_pack.json").unwrap(), "pack");
        assert_eq!(read(&*reader, "minecraft/root_only.json").unwrap(), "root");
        assert_eq!(
            read(&*reader, "minecraft/absent.json").unwrap(),
            "built-in minecraft/absent.json"
        );
    }

    #[test]
    fn the_vanilla_root_answers_for_its_directory_and_lists_under_it() {
        let (assets, vanilla) = (Dir::default(), Dir::default());
        assets.insert_asset_text(Path::new("mcrs/reports/a.json"), "assets");
        assets.insert_asset_text(Path::new("minecraft/shadowed.json"), "assets");
        vanilla.insert_asset_text(Path::new("shadowed.json"), "vanilla");
        vanilla.insert_asset_text(Path::new("structure/house.nbt"), "vanilla");
        let reader = VanillaRoot::new(
            Box::new(MemoryAssetReader { root: assets }),
            Box::new(MemoryAssetReader { root: vanilla }),
        );

        assert_eq!(read(&reader, "mcrs/reports/a.json").unwrap(), "assets");
        assert_eq!(read(&reader, "minecraft/shadowed.json").unwrap(), "vanilla");
        let listed: Vec<_> = bevy_tasks::block_on(async {
            let listing = AssetReader::read_directory(&reader, Path::new("minecraft/structure"))
                .await
                .unwrap();
            listing.collect().await
        });
        assert_eq!(listed, [Path::new("minecraft/structure/house.nbt")]);
        assert!(
            bevy_tasks::block_on(AssetReader::is_directory(&reader, Path::new("minecraft")))
                .unwrap()
        );
    }

    #[test]
    fn a_name_reads_from_the_last_layer_that_holds_it() {
        let layers = layered(&[
            ("minecraft/root_only.json", "root"),
            ("minecraft/shared.json", "root"),
            ("mcrs/datapacks/a/pack.mcmeta", "{}"),
            ("mcrs/datapacks/a/minecraft/shared_packs.json", "a"),
            ("mcrs/datapacks/b/pack.mcmeta", "{}"),
            ("mcrs/datapacks/b/minecraft/pack_only.json", "b"),
            ("mcrs/datapacks/b/minecraft/shared.json", "b"),
            ("mcrs/datapacks/b/minecraft/shared_packs.json", "b"),
            ("mcrs/datapacks/c_no_metadata/minecraft/shared.json", "c"),
            ("mcrs/datapacks/d_data_directory/pack.mcmeta", "{}"),
            (
                "mcrs/datapacks/d_data_directory/data/minecraft/shared.json",
                "d",
            ),
            ("mcrs/datapacks/d_data_directory/minecraft/shared.json", "d"),
        ]);

        for (path, held_by) in [
            ("minecraft/root_only.json", "root"),
            ("minecraft/pack_only.json", "b"),
            ("minecraft/shared.json", "b"),
            ("minecraft/shared_packs.json", "b"),
        ] {
            assert_eq!(read(&layers, path).unwrap(), held_by, "{path}");
        }

        assert!(matches!(
            read(&layers, "minecraft/absent.json"),
            Err(AssetReaderError::NotFound(_))
        ));
    }
}
