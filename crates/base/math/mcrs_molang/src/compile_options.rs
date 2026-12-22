use crate::resource::ResourceSet;
use crate::value::Milestone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompileOptions<'a> {
    pub milestone: Milestone,
    pub optimize: bool,
    pub resources: Option<&'a ResourceSet>,
    pub random: bool,
}

impl Default for CompileOptions<'_> {
    fn default() -> Self {
        Self {
            milestone: Milestone::default(),
            optimize: true,
            resources: None,
            random: false,
        }
    }
}
