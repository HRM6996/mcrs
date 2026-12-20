use crate::{ItemsTab, ListKind, ReportError, StackList};
use mcrs_minecraft_keys::creative_mode_tab;
use mcrs_minecraft_nbt::nbt_tag::NbtCompound;
use mcrs_minecraft_resource::{ResourceLocation, ResourceLocationBuf, rl};
use serde::Deserialize;
use std::collections::{BTreeMap, VecDeque};

const VANILLA: ResourceLocation<'static> = rl!("minecraft:vanilla");

const OTHER_TABS: [ResourceLocation<'static>; 3] = [
    creative_mode_tab::HOTBAR,
    creative_mode_tab::SEARCH,
    creative_mode_tab::INVENTORY,
];

#[derive(Clone, Debug)]
pub struct CreativeReport {
    item_features: BTreeMap<ResourceLocationBuf, Vec<ResourceLocationBuf>>,
    tabs: Vec<ItemsTab>,
}

impl CreativeReport {
    pub fn read(json: &[u8]) -> Result<Self, ReportError> {
        let mut raw: RawReport = serde_json::from_slice(json).map_err(ReportError::Malformed)?;
        let mut tabs: Vec<ItemsTab> = Vec::new();
        for &id in creative_mode_tab::ENTRIES {
            if OTHER_TABS.contains(&id) {
                continue;
            }
            let buf = id.to_buf();
            let Some(tab) = raw.tabs.remove(&buf) else {
                return Err(ReportError::MissingTab(buf));
            };
            tabs.push(ItemsTab {
                needs_operator: tab.needs_operator,
                tab_list: StackList::locate(id, ListKind::TabList, tab.tab_list)?,
                search_list: StackList::locate(id, ListKind::SearchList, tab.search_list)?,
                id: buf,
            });
        }
        if let Some(unknown) = raw.tabs.into_keys().next() {
            return Err(ReportError::UnknownTab(unknown));
        }
        Ok(Self {
            item_features: raw.item_features,
            tabs,
        })
    }

    pub fn builder() -> CreativeReportBuilder {
        CreativeReportBuilder::default()
    }

    pub fn into_builder(self) -> CreativeReportBuilder {
        let mut tabs = BTreeMap::new();
        let mut order = Vec::with_capacity(self.tabs.len());
        for tab in self.tabs {
            let id = tab.id.clone();
            order.push(id.clone());
            tabs.insert(
                id,
                CreativeTabBuilder {
                    id: tab.id,
                    needs_operator: tab.needs_operator,
                    tab_list: VecDeque::from(tab.tab_list.into_stacks()),
                    search_list: VecDeque::from(tab.search_list.into_stacks()),
                },
            );
        }
        CreativeReportBuilder {
            item_features: self.item_features,
            tabs,
            order,
        }
    }

    pub fn tabs(&self) -> impl ExactSizeIterator<Item = &ItemsTab> {
        self.tabs.iter()
    }

    #[must_use]
    pub fn tab(&self, id: ResourceLocation<'_>) -> Option<&ItemsTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn item_features(
        &self,
        item: ResourceLocation<'_>,
    ) -> impl Iterator<Item = ResourceLocation<'_>> {
        let listed = self
            .item_features
            .iter()
            .find(|(listed_item, _)| **listed_item == item)
            .map(|(_, flags)| flags.as_slice());
        listed
            .unwrap_or_default()
            .iter()
            .map(|flag| flag.as_location())
            .chain(listed.is_none().then_some(VANILLA))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawReport {
    pub(crate) item_features: BTreeMap<ResourceLocationBuf, Vec<ResourceLocationBuf>>,
    pub(crate) tabs: BTreeMap<ResourceLocationBuf, RawTab>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTab {
    pub(crate) needs_operator: bool,
    pub(crate) tab_list: Vec<NbtCompound>,
    pub(crate) search_list: Vec<NbtCompound>,
}

#[derive(Clone, Debug, Default)]
pub struct CreativeReportBuilder {
    item_features: BTreeMap<ResourceLocationBuf, Vec<ResourceLocationBuf>>,
    tabs: BTreeMap<ResourceLocationBuf, CreativeTabBuilder>,
    order: Vec<ResourceLocationBuf>,
}

impl CreativeReportBuilder {
    pub fn tab(&mut self, id: ResourceLocationBuf) -> &mut CreativeTabBuilder {
        self.tabs.entry(id.clone()).or_insert_with(|| {
            self.order.push(id.clone());
            CreativeTabBuilder {
                id,
                needs_operator: false,
                tab_list: VecDeque::new(),
                search_list: VecDeque::new(),
            }
        })
    }

    pub fn item_features(
        &mut self,
        item: ResourceLocationBuf,
        features: impl IntoIterator<Item = ResourceLocationBuf>,
    ) -> &mut Self {
        self.item_features
            .insert(item, features.into_iter().collect());
        self
    }

    pub fn build(mut self) -> Result<CreativeReport, ReportError> {
        let mut tabs = Vec::with_capacity(self.order.len());
        for id in self.order {
            let Some(tab) = self.tabs.remove(&id) else {
                continue;
            };
            let tab_list = StackList::locate(
                tab.id.as_location(),
                ListKind::TabList,
                Vec::from(tab.tab_list),
            )?;
            let search_list = StackList::locate(
                tab.id.as_location(),
                ListKind::SearchList,
                Vec::from(tab.search_list),
            )?;
            tabs.push(ItemsTab {
                id: tab.id,
                needs_operator: tab.needs_operator,
                tab_list,
                search_list,
            });
        }
        Ok(CreativeReport {
            item_features: self.item_features,
            tabs,
        })
    }
}

#[derive(Clone, Debug)]
pub struct CreativeTabBuilder {
    id: ResourceLocationBuf,
    needs_operator: bool,
    tab_list: VecDeque<NbtCompound>,
    search_list: VecDeque<NbtCompound>,
}

impl CreativeTabBuilder {
    pub fn needs_operator(&mut self, needs_operator: bool) -> &mut Self {
        self.needs_operator = needs_operator;
        self
    }

    pub fn push_tab_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.push_back(stack);
        self
    }

    pub fn push_search_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.search_list.push_back(stack);
        self
    }

    pub fn push_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.push_back(stack.clone());
        self.search_list.push_back(stack);
        self
    }

    pub fn prepend_tab_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.push_front(stack);
        self
    }

    pub fn prepend_search_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.search_list.push_front(stack);
        self
    }

    pub fn prepend_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.push_front(stack.clone());
        self.search_list.push_front(stack);
        self
    }
}
