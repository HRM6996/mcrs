use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use mcrs_minecraft_client_jar::sha1_hex;
use serde::Deserialize;

use crate::corpus;
use crate::error::UpdateError;
use crate::fixtures;
use crate::release;

const GENERATOR: &str = "-DbundlerMainClass=net.minecraft.data.Main";
const CACHE: &str = "target/update-reports";

#[derive(Debug, Deserialize)]
pub struct JarVersion {
    pub id: String,
    pub world_version: i32,
    pub protocol_version: i32,
}

#[derive(Debug)]
pub struct ServerJar {
    pub version: JarVersion,
    pub sha1: String,
    pub size: u64,
    pub path: PathBuf,
}

pub fn releases(
    root: &Path,
    lowest_protocol: i32,
) -> Result<BTreeMap<i32, Vec<String>>, UpdateError> {
    let manifest = crate::get(release::MANIFEST_URL)?;
    let mut found: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for listing in release::releases(&manifest)? {
        let protocol = fetch(root, &listing.id)?.version.protocol_version;
        if protocol < lowest_protocol {
            break;
        }
        found.entry(protocol).or_default().push(listing.id);
    }
    for names in found.values_mut() {
        names.reverse();
    }
    Ok(found)
}

pub fn fetch(root: &Path, id: &str) -> Result<ServerJar, UpdateError> {
    let manifest = crate::get(release::MANIFEST_URL)?;
    let listing = release::resolve(&manifest, id)?;
    let package = crate::get(&listing.url)?;
    release::check(&listing.url, &listing.sha1, None, &package)?;
    let download = release::server(&package)?;
    let path = root.join(CACHE).join(&listing.id).join("server.jar");
    let jar = release::cached(&path, &download, crate::get)?;
    let version: JarVersion = serde_json::from_slice(&corpus::version_from_jar(&jar)?)
        .map_err(UpdateError::NotAVersion)?;
    if version.id != listing.id {
        return Err(UpdateError::VersionMismatch {
            found: version.id,
            requested: listing.id,
        });
    }
    Ok(ServerJar {
        version,
        sha1: sha1_hex(&jar),
        size: jar.len() as u64,
        path,
    })
}

impl ServerJar {
    pub fn generate_reports(&self, out: &Path) -> Result<(), UpdateError> {
        std::fs::create_dir_all(out).map_err(|error| UpdateError::io(out, error))?;
        let out = std::path::absolute(out).map_err(|error| UpdateError::io(out, error))?;
        let jar =
            std::path::absolute(&self.path).map_err(|error| UpdateError::io(&self.path, error))?;
        fixtures::with_scratch("generator", |work| {
            let status = Command::new("java")
                .arg(GENERATOR)
                .arg("-jar")
                .arg(&jar)
                .arg("--reports")
                .arg("--output")
                .arg(&out)
                .current_dir(work)
                .stdout(Stdio::null())
                .status()
                .map_err(UpdateError::GeneratorSpawn)?;
            if status.success() {
                Ok(())
            } else {
                Err(UpdateError::GeneratorFailed(status))
            }
        })
    }
}
