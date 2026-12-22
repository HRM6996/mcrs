use std::sync::LazyLock;

use mcrs_minecraft_client_jar::{is_resource, resolve};
use mcrs_minecraft_resource_set::resource_set::ResourceSet;

pub fn client_pack() -> &'static ResourceSet {
    static SET: LazyLock<ResourceSet> =
        LazyLock::new(|| ResourceSet::from_files(resolve(is_resource).unwrap()).unwrap());
    &SET
}
