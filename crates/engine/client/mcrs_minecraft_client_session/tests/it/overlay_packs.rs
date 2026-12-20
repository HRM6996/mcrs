use std::path::{Path, PathBuf};

use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::{AssetReader, AssetReaderError};
use bevy::tasks::block_on;
use bevy::tasks::futures_lite::StreamExt;
use mcrs_minecraft_assets::asset::read_whole;
use mcrs_minecraft_assets::packs::PackLayers;

fn dir_with(files: &[(&str, &str)]) -> Dir {
    let dir = Dir::default();
    for (path, text) in files {
        dir.insert_asset_text(Path::new(path), text);
    }
    dir
}

fn read_text(layers: &PackLayers, path: &str) -> Result<String, AssetReaderError> {
    let bytes = block_on(read_whole(layers, Path::new(path)))?;
    Ok(String::from_utf8(bytes).unwrap())
}

#[test]
fn lang_files_merge_base_and_overlays_in_priority_order() {
    let base = dir_with(&[(
        "minecraft/lang/en_us.json",
        r#"{"a":"base","b":"base","c":"base"}"#,
    )]);
    let overlay_a = dir_with(&[(
        "minecraft/lang/en_us.json",
        r#"{"b":"overlay_a","c":"overlay_a","d":"overlay_a"}"#,
    )]);
    let overlay_b = dir_with(&[(
        "minecraft/lang/en_us.json",
        r#"{"c":"overlay_b","e":"overlay_b"}"#,
    )]);

    let mut layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay_a }));
    layers.push_overlay(Box::new(MemoryAssetReader { root: overlay_b }));

    assert_eq!(
        read_text(&layers, "minecraft/lang/en_us.json").unwrap(),
        r#"{"a":"base","b":"overlay_a","c":"overlay_b","d":"overlay_a","e":"overlay_b"}"#
    );
}

#[test]
fn overlay_files_and_directories_are_visible_alongside_base() {
    let base = dir_with(&[("minecraft/models/item/apple.json", "{}")]);
    let overlay = dir_with(&[("example/models/item/widget.json", r#"{"widget":true}"#)]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    assert_eq!(
        read_text(&layers, "example/models/item/widget.json").unwrap(),
        r#"{"widget":true}"#
    );
    assert!(block_on(layers.is_directory(Path::new("example"))).unwrap());

    let listed: Vec<PathBuf> = block_on(async {
        let stream = layers.read_directory(Path::new("")).await.unwrap();
        stream.collect().await
    });
    assert!(listed.contains(&PathBuf::from("minecraft")));
    assert!(listed.contains(&PathBuf::from("example")));
}

#[test]
fn non_lang_file_in_overlay_replaces_base_verbatim() {
    let base = dir_with(&[("minecraft/models/item/apple.json", r#"{"a":1,"b":2}"#)]);
    let overlay = dir_with(&[("minecraft/models/item/apple.json", r#"{"b":3}"#)]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    assert_eq!(
        read_text(&layers, "minecraft/models/item/apple.json").unwrap(),
        r#"{"b":3}"#
    );
}

#[test]
fn local_pack_lang_merges_with_base_and_yields_to_overlay() {
    let base = dir_with(&[
        (
            "minecraft/lang/en_us.json",
            r#"{"base_only":"base","pack_wins":"base","overlay_wins":"base"}"#,
        ),
        ("mcrs/datapacks/pack_a/pack.mcmeta", "{}"),
        (
            "mcrs/datapacks/pack_a/minecraft/lang/en_us.json",
            r#"{"pack_wins":"pack","overlay_wins":"pack","pack_only":"pack"}"#,
        ),
    ]);
    let overlay = dir_with(&[(
        "minecraft/lang/en_us.json",
        r#"{"overlay_wins":"overlay","overlay_only":"overlay"}"#,
    )]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    assert_eq!(
        read_text(&layers, "minecraft/lang/en_us.json").unwrap(),
        r#"{"base_only":"base","overlay_only":"overlay","overlay_wins":"overlay","pack_only":"pack","pack_wins":"pack"}"#
    );
}

#[test]
fn invalid_json_in_overlay_lang_returns_error() {
    let base = dir_with(&[("minecraft/lang/en_us.json", r#"{"a":"base"}"#)]);
    let overlay = dir_with(&[("minecraft/lang/en_us.json", "{not json")]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    assert!(read_text(&layers, "minecraft/lang/en_us.json").is_err());
}

#[test]
fn missing_file_returns_not_found() {
    let base = dir_with(&[("minecraft/lang/en_us.json", r#"{"a":"base"}"#)]);
    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }));

    assert!(matches!(
        read_text(&layers, "minecraft/lang/missing.json"),
        Err(AssetReaderError::NotFound(_))
    ));
}

fn dir_with_meta(files: &[(&str, &str)], metas: &[(&str, &str)]) -> Dir {
    let dir = dir_with(files);
    for (path, text) in metas {
        dir.insert_meta_text(Path::new(path), text);
    }
    dir
}

fn read_meta_text(layers: &PackLayers, path: &str) -> Result<String, AssetReaderError> {
    let bytes = block_on(async {
        let mut reader = layers.read_meta(Path::new(path)).await?;
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok::<_, AssetReaderError>(bytes)
    })?;
    Ok(String::from_utf8(bytes).unwrap())
}

#[test]
fn read_meta_resolves_overlay_then_local_pack_then_base() {
    let base = dir_with_meta(
        &[("mcrs/datapacks/pack_a/pack.mcmeta", "{}")],
        &[
            ("minecraft/a.png", "base-a"),
            ("minecraft/b.png", "base-b"),
            ("mcrs/datapacks/pack_a/minecraft/b.png", "pack-b"),
            ("minecraft/c.png", "base-c"),
        ],
    );
    let overlay = dir_with_meta(&[], &[("minecraft/a.png", "overlay-a")]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    assert_eq!(
        read_meta_text(&layers, "minecraft/a.png").unwrap(),
        "overlay-a"
    );
    assert_eq!(
        read_meta_text(&layers, "minecraft/b.png").unwrap(),
        "pack-b"
    );
    assert_eq!(
        read_meta_text(&layers, "minecraft/c.png").unwrap(),
        "base-c"
    );
    assert!(matches!(
        read_meta_text(&layers, "minecraft/missing.png"),
        Err(AssetReaderError::NotFound(_))
    ));
}

#[test]
fn non_object_json_root_in_lang_merge_errors_with_path() {
    let base = dir_with(&[("minecraft/lang/en_us.json", r#"["not","an","object"]"#)]);
    let overlay = dir_with(&[("minecraft/lang/en_us.json", r#"{"b":"overlay"}"#)]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    let error = read_text(&layers, "minecraft/lang/en_us.json").unwrap_err();
    assert!(
        error.to_string().contains("minecraft/lang/en_us.json"),
        "expected path in error: {error}"
    );
}

#[test]
fn missing_directory_reports_false_and_not_found() {
    let base = dir_with(&[("minecraft/models/item/apple.json", "{}")]);
    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }));

    assert!(!block_on(layers.is_directory(Path::new("minecraft/missing"))).unwrap());
    assert!(matches!(
        block_on(layers.read_directory(Path::new("minecraft/missing"))),
        Err(AssetReaderError::NotFound(_))
    ));
}

#[test]
fn curdir_prefixed_lang_path_still_merges() {
    let base = dir_with(&[("minecraft/lang/en_us.json", r#"{"a":"base"}"#)]);
    let overlay = dir_with(&[("minecraft/lang/en_us.json", r#"{"b":"overlay"}"#)]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    assert_eq!(
        read_text(&layers, "./minecraft/lang/en_us.json").unwrap(),
        r#"{"a":"base","b":"overlay"}"#
    );
}

#[test]
fn read_directory_deduplicates_shared_entries() {
    let base = dir_with(&[
        ("minecraft/models/item/apple.json", "{}"),
        ("minecraft/models/item/bread.json", "{}"),
    ]);
    let overlay = dir_with(&[
        ("minecraft/models/item/apple.json", r#"{"override":true}"#),
        ("minecraft/models/item/carrot.json", "{}"),
    ]);

    let layers = PackLayers::new(Box::new(MemoryAssetReader { root: base }))
        .with_overlay(Box::new(MemoryAssetReader { root: overlay }));

    let listed: Vec<PathBuf> = block_on(async {
        let stream = layers
            .read_directory(Path::new("minecraft/models/item"))
            .await
            .unwrap();
        stream.collect().await
    });
    assert_eq!(
        listed,
        vec![
            PathBuf::from("minecraft/models/item/apple.json"),
            PathBuf::from("minecraft/models/item/bread.json"),
            PathBuf::from("minecraft/models/item/carrot.json"),
        ]
    );
}
