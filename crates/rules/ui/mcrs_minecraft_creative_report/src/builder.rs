use std::collections::BTreeMap;

use mcrs_minecraft_nbt::nbt_tag::NbtCompound;
use mcrs_minecraft_resource::ResourceLocationBuf;

use crate::{CreativeReport, ItemsTab, ListKind, ReportError, StackList};

#[derive(Clone, Debug, Default)]
pub struct CreativeReportBuilder {
    item_features: BTreeMap<ResourceLocationBuf, Vec<ResourceLocationBuf>>,
    tabs: BTreeMap<ResourceLocationBuf, CreativeTabBuilder>,
    order: Vec<ResourceLocationBuf>,
}

impl CreativeReportBuilder {
    pub(crate) fn from_parts(
        item_features: BTreeMap<ResourceLocationBuf, Vec<ResourceLocationBuf>>,
        items_tabs: Vec<ItemsTab>,
    ) -> Self {
        let mut tabs = BTreeMap::new();
        let mut order = Vec::with_capacity(items_tabs.len());
        for tab in items_tabs {
            let id = tab.id.clone();
            order.push(id.clone());
            tabs.insert(
                id,
                CreativeTabBuilder {
                    id: tab.id,
                    needs_operator: tab.needs_operator,
                    tab_list: tab.tab_list.into_stacks(),
                    search_list: tab.search_list.into_stacks(),
                },
            );
        }
        Self {
            item_features,
            tabs,
            order,
        }
    }

    pub fn tab(&mut self, id: ResourceLocationBuf) -> &mut CreativeTabBuilder {
        self.tabs.entry(id.clone()).or_insert_with(|| {
            self.order.push(id.clone());
            CreativeTabBuilder {
                id,
                needs_operator: false,
                tab_list: Vec::new(),
                search_list: Vec::new(),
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
            let tab_list =
                StackList::locate(tab.id.as_location(), ListKind::TabList, tab.tab_list)?;
            let search_list =
                StackList::locate(tab.id.as_location(), ListKind::SearchList, tab.search_list)?;
            tabs.push(ItemsTab {
                id: tab.id,
                needs_operator: tab.needs_operator,
                tab_list,
                search_list,
            });
        }
        Ok(CreativeReport::from_parts(self.item_features, tabs))
    }
}

#[derive(Clone, Debug)]
pub struct CreativeTabBuilder {
    id: ResourceLocationBuf,
    needs_operator: bool,
    tab_list: Vec<NbtCompound>,
    search_list: Vec<NbtCompound>,
}

impl CreativeTabBuilder {
    pub fn needs_operator(&mut self, needs_operator: bool) -> &mut Self {
        self.needs_operator = needs_operator;
        self
    }

    pub fn push_tab_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.push(stack);
        self
    }

    pub fn push_search_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.search_list.push(stack);
        self
    }

    pub fn push_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.push(stack.clone());
        self.search_list.push(stack);
        self
    }

    pub fn prepend_tab_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.insert(0, stack);
        self
    }

    pub fn prepend_search_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.search_list.insert(0, stack);
        self
    }

    pub fn prepend_stack(&mut self, stack: NbtCompound) -> &mut Self {
        self.tab_list.insert(0, stack.clone());
        self.search_list.insert(0, stack);
        self
    }
}
