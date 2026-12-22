use std::collections::HashMap;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::deprecated_language::DeprecatedKeys;

pub const EN_US: &str = "minecraft/lang/en_us.json";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Language(HashMap<String, String>);

struct Template(String);

impl<'de> Deserialize<'de> for Template {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = <&RawValue>::deserialize(deserializer)?.get();
        match value.as_bytes().first() {
            Some(b'"') => serde_json::from_str(value)
                .map(Self)
                .map_err(D::Error::custom),
            Some(b'[' | b'{' | b'n') | None => Err(D::Error::custom(
                "a translation is a string, a number or a boolean",
            )),
            Some(_) => Ok(Self(value.to_owned())),
        }
    }
}

impl Language {
    pub fn from_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let entries: HashMap<String, Template> = serde_json::from_slice(bytes)?;
        Ok(Self(
            entries
                .into_iter()
                .map(|(key, Template(template))| (key, template))
                .collect(),
        ))
    }

    pub fn extend(&mut self, above: Self) {
        self.0.extend(above.0);
    }

    pub fn retain_keys(&mut self, keeps: impl Fn(&str) -> bool) {
        self.0.retain(|key, _| keeps(key));
    }

    pub fn retire(&mut self, deprecated: &DeprecatedKeys) {
        for key in &deprecated.removed {
            self.0.remove(key);
        }
        for (old, new) in &deprecated.renamed {
            match self.0.remove(old) {
                Some(template) => {
                    self.0.insert(new.clone(), template);
                }
                None => {
                    self.0.remove(new);
                }
            }
        }
    }

    #[must_use]
    pub fn contains(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    #[must_use]
    pub fn find(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    #[must_use]
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.0.get(key).map_or(key, String::as_str)
    }
}
