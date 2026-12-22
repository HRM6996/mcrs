use fancy_regex::Regex;
use mcrs_minecraft_codec::ObjectOnly;
use serde::Deserialize;

use crate::lenient::Lenient;
use crate::pattern_error::PatternError;

#[derive(Debug)]
pub(crate) struct Filter {
    patterns: Vec<Pattern>,
}

#[derive(Debug, Deserialize)]
#[serde(try_from = "ObjectOnly<PatternSource>")]
pub struct Pattern {
    namespace: Option<Regex>,
    path: Option<Regex>,
}

#[derive(Deserialize)]
pub(crate) struct FilterSection {
    block: Vec<ObjectOnly<PatternSource>>,
}

#[derive(Clone, Deserialize)]
struct PatternSource {
    namespace: Option<String>,
    path: Option<String>,
}

fn compile(pattern: Option<String>) -> Result<Option<Regex>, PatternError> {
    pattern
        .map(|pattern| {
            Regex::new(&pattern).map_err(|error| PatternError::Syntax {
                reason: error.to_string(),
                pattern,
            })
        })
        .transpose()
}

fn matches(pattern: Option<&Regex>, text: &str) -> Result<bool, PatternError> {
    match pattern {
        None => Ok(true),
        Some(regex) => regex
            .is_match(text)
            .map_err(|error| PatternError::Evaluation {
                pattern: regex.as_str().to_owned(),
                text: text.to_owned(),
                reason: error.to_string(),
            }),
    }
}

fn any_matches<'p>(
    mut patterns: impl Iterator<Item = Option<&'p Regex>>,
    text: &str,
) -> Result<bool, PatternError> {
    patterns.try_fold(false, |found, pattern| Ok(found || matches(pattern, text)?))
}

impl TryFrom<ObjectOnly<PatternSource>> for Pattern {
    type Error = PatternError;

    fn try_from(ObjectOnly(source): ObjectOnly<PatternSource>) -> Result<Self, PatternError> {
        Ok(Self {
            namespace: compile(source.namespace)?,
            path: compile(source.path)?,
        })
    }
}

impl Pattern {
    pub fn matches(&self, namespace: &str, path: &str) -> Result<bool, PatternError> {
        Ok(matches(self.namespace.as_ref(), namespace)? && matches(self.path.as_ref(), path)?)
    }
}

impl Filter {
    pub(crate) fn compile(section: &Lenient<ObjectOnly<FilterSection>>) -> Result<Self, String> {
        let Lenient::Valid(ObjectOnly(section)) = section else {
            return Err("the filter section is malformed".to_owned());
        };
        let patterns = section
            .block
            .iter()
            .map(|source| Pattern::try_from(source.clone()))
            .collect::<Result<_, _>>()
            .map_err(|error| error.to_string())?;
        Ok(Self { patterns })
    }

    pub(crate) fn hides(&self, namespace: &str, path: &str) -> Result<bool, PatternError> {
        let namespaces = self.patterns.iter().map(|p| p.namespace.as_ref());
        let paths = self.patterns.iter().map(|p| p.path.as_ref());
        Ok(any_matches(namespaces, namespace)? && any_matches(paths, path)?)
    }
}
