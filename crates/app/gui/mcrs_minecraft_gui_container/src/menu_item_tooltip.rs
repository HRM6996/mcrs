use bevy::prelude::*;
use mcrs_minecraft_container_click::Clicked;
use mcrs_minecraft_enchantment::file::EnchantmentFile;
use mcrs_minecraft_enchantment_key::registry_keys::Enchantment;
use mcrs_minecraft_engine_inventory_menu::{MenuParts, Menus};
use mcrs_minecraft_engine_item::Stacks;
use mcrs_minecraft_engine_slots::{SlotRef, Slots};
use mcrs_minecraft_entity::attribute_bases;
use mcrs_minecraft_entity_attribute::AttributeInstances;
use mcrs_minecraft_entity_type_key::entity_type_keys::EntityType;
use mcrs_minecraft_gui_geometry::{GuiExtent, GuiPoint, GuiRect, TOOLTIP_WRAP_WIDTH};
use mcrs_minecraft_inventory_menu::MenuLayout;
use mcrs_minecraft_item::ItemHoverMap;
use mcrs_minecraft_item_registries::registry_names::RegistryNames;
use mcrs_minecraft_item_stack::ItemStack;
use mcrs_minecraft_item_table::ItemTable;
use mcrs_minecraft_item_tooltip::{
    AttackBases, EnchantmentClass, EnchantmentEntry, TooltipDetail, TooltipInputs, TooltipView,
    append_tooltip_parts, splits_lines,
};
use mcrs_minecraft_menu_geometry::MenuGeometry;
use mcrs_minecraft_player_holders::PlayerHolders;
use mcrs_minecraft_registries::CurrentRegistries;
use mcrs_minecraft_resource::{TagKey, rl};
use mcrs_minecraft_resource_id::{Id, Resolve};
use mcrs_minecraft_text::Text;
use mcrs_minecraft_widget_kernel::{TooltipAnchor, TooltipRequest, WidgetId};

use crate::container_draw::ContainerLayer;
use crate::menu_screen_kind::MenuScreens;
use mcrs_minecraft_font::{ClientLanguage, Font, Span, Wrap, text_spans, wrap};
use mcrs_minecraft_gui_atlas::GuiAtlasLayout;
use mcrs_minecraft_gui_primitives::{LineGap, Tooltip};
use mcrs_minecraft_gui_scene::GuiConfig;
use mcrs_minecraft_gui_scene::GuiPointer;
use mcrs_minecraft_gui_scene::GuiSize;
use mcrs_minecraft_gui_scene::WHITE;

const GRID_WIDGETS: u32 = 1 << 16;
const CURSE_TAG: TagKey<'static, Enchantment> = TagKey::new(rl!("minecraft:curse"));
const TOOLTIP_ORDER_TAG: TagKey<'static, Enchantment> = TagKey::new(rl!("minecraft:tooltip_order"));

struct OwnedEnchantment {
    description: Text,
    max_level: u8,
    class: EnchantmentClass,
}

#[derive(Default)]
struct CachedEnchantments {
    entries: Vec<OwnedEnchantment>,
    tooltip_order: Vec<Id<Enchantment>>,
}

fn load_enchantments(registries: &CurrentRegistries) -> CachedEnchantments {
    let tags = registries.tags::<Enchantment>();
    let curse = tags.as_ref().and_then(|tags| tags.id(CURSE_TAG));
    let tooltip_order = tags
        .as_ref()
        .and_then(|tags| {
            let tag = tags.id(TOOLTIP_ORDER_TAG)?;
            Some(tags.members(tag).collect())
        })
        .unwrap_or_default();
    let entries = registries
        .registry::<EnchantmentFile>()
        .map(|registry| {
            registry
                .iter()
                .map(|(id, name, file)| {
                    let description = match file
                        .description
                        .clone()
                        .name(&**registries)
                        .and_then(|text| text.map(&ItemHoverMap))
                    {
                        Ok(text) => text,
                        Err(error) => {
                            bevy::log::warn!(
                                %error,
                                enchantment = %name,
                                "enchantment description failed to resolve; using its id"
                            );
                            Text::text(name.to_string())
                        }
                    };
                    let class = match (tags.as_ref(), curse) {
                        (Some(tags), Some(tag)) if tags.contains(tag, id) => {
                            EnchantmentClass::Curse
                        }
                        _ => EnchantmentClass::Other,
                    };
                    OwnedEnchantment {
                        description,
                        max_level: u8::try_from(file.max_level).unwrap_or(u8::MAX),
                        class,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    CachedEnchantments {
        entries,
        tooltip_order,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipSlot {
    Entry(u16),
    Grid(u16),
}

impl TooltipSlot {
    fn widget(self) -> WidgetId {
        match self {
            Self::Entry(entry) => WidgetId(u32::from(entry)),
            Self::Grid(slot) => WidgetId(GRID_WIDGETS + u32::from(slot)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum HoveredStack<'a> {
    Entity(Entity),
    Value(&'a ItemStack),
}

#[derive(Clone, Copy, Debug)]
pub struct HoveredItem<'a> {
    pub menu: Entity,
    pub slot: TooltipSlot,
    pub stack: HoveredStack<'a>,
    pub bounds: GuiRect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipStyle {
    pub view: TooltipView,
    pub detail: TooltipDetail,
    pub attack: AttackBases,
}

#[derive(Clone, Debug)]
struct ShownStack {
    menu: Entity,
    slot: TooltipSlot,
    stack: Option<Entity>,
    value: ItemStack,
    style: TooltipStyle,
}

#[derive(Default)]
pub struct MenuItemTooltip {
    shown: Option<ShownStack>,
    enchantments: Option<CachedEnchantments>,
    gap_rows: usize,
    parts: Vec<Text>,
    added: Vec<Text>,
    spans: Vec<Span>,
    lines: Vec<Vec<Span>>,
}

pub struct LineSources<'a> {
    pub items: &'a ItemTable,
    pub registries: &'a CurrentRegistries,
    pub language: &'a ClientLanguage,
    pub font: &'a Font,
}

impl MenuItemTooltip {
    pub fn forget(&mut self) {
        self.shown = None;
    }

    pub fn forget_enchantments(&mut self) {
        self.enchantments = None;
    }

    pub fn follow(
        &mut self,
        hovered: HoveredItem,
        style: TooltipStyle,
        stacks: &mut Stacks,
        sources: &LineSources,
        added: impl FnOnce(&ItemStack, &mut Vec<Text>),
    ) {
        let current = self.shown.as_ref().is_some_and(|shown| {
            shown.menu == hovered.menu
                && shown.slot == hovered.slot
                && shown.style == style
                && match hovered.stack {
                    HoveredStack::Entity(stack) => {
                        shown.stack == Some(stack) && stacks.equals_value(stack, &shown.value)
                    }
                    HoveredStack::Value(value) => shown.stack.is_none() && &shown.value == value,
                }
        });
        if current {
            return;
        }
        self.lines.clear();
        let (stack, value) = match hovered.stack {
            HoveredStack::Entity(stack) => (Some(stack), stacks.to_value(stack)),
            HoveredStack::Value(value) => (None, Some(value.clone())),
        };
        let shown = value.map(|value| ShownStack {
            menu: hovered.menu,
            slot: hovered.slot,
            stack,
            value,
            style,
        });
        if let Some(shown) = &shown {
            self.write(&shown.value, style, sources, added);
        }
        self.shown = shown;
    }

    fn write(
        &mut self,
        stack: &ItemStack,
        style: TooltipStyle,
        sources: &LineSources,
        added: impl FnOnce(&ItemStack, &mut Vec<Text>),
    ) {
        let items = sources.items;
        let cached = self
            .enchantments
            .get_or_insert_with(|| load_enchantments(sources.registries));
        let enchantments: Vec<EnchantmentEntry<'_>> = cached
            .entries
            .iter()
            .map(|entry| EnchantmentEntry {
                description: &entry.description,
                max_level: entry.max_level,
                class: entry.class,
            })
            .collect();
        let mut inputs = TooltipInputs::new(style.attack);
        inputs.view = style.view;
        inputs.detail = style.detail;
        inputs.enchantments = &enchantments;
        inputs.tooltip_order = &cached.tooltip_order;
        self.parts.clear();
        let names = RegistryNames::new(sources.registries, items);
        append_tooltip_parts(stack, items, &names, &inputs, &mut self.parts);
        if !self.parts.is_empty() {
            self.added.clear();
            added(stack, &mut self.added);
            let after_first = 1..1;
            self.parts.splice(after_first, self.added.drain(..));
        }
        self.lines.clear();
        if splits_lines(stack, items) {
            self.write_split(sources);
        } else {
            self.write_unwrapped(sources);
        }
    }

    fn part_spans(part: &Text, sources: &LineSources, spans: &mut Vec<Span>) {
        match part.map(&ItemHoverMap) {
            Ok(part) => spans.extend(text_spans(&part, sources.language, WHITE)),
            Err(_) => spans.push(Span::new(sources.language.plain_text(part), WHITE)),
        }
    }

    fn write_split(&mut self, sources: &LineSources) {
        self.spans.clear();
        if let Some(title) = self.parts.first() {
            Self::part_spans(title, sources, &mut self.spans);
        }
        wrap(
            &self.spans,
            TOOLTIP_WRAP_WIDTH,
            Wrap::Tooltip,
            sources.font,
            &mut self.lines,
        );
        self.gap_rows = self.lines.len();
        self.spans.clear();
        for (index, part) in self.parts.iter().enumerate().skip(1) {
            if index > 1 {
                self.spans.push(Span::new("\n", WHITE));
            }
            Self::part_spans(part, sources, &mut self.spans);
        }
        wrap(
            &self.spans,
            TOOLTIP_WRAP_WIDTH,
            Wrap::Tooltip,
            sources.font,
            &mut self.lines,
        );
    }

    fn write_unwrapped(&mut self, sources: &LineSources) {
        self.gap_rows = 1;
        for part in &self.parts {
            let mut row = Vec::new();
            Self::part_spans(part, sources, &mut row);
            self.lines.push(row);
        }
    }

    pub fn request(
        &mut self,
        hovered: HoveredItem,
        pointer: GuiPoint,
        size: GuiSize,
        request: &mut Tooltip,
    ) {
        if self.lines.is_empty() {
            return;
        }
        let screen = GuiExtent::new(size.width, size.height);
        request.request_widget_lines(
            TooltipRequest {
                widget: hovered.slot.widget(),
                bounds: hovered.bounds,
                screen,
                anchor: TooltipAnchor::Mouse(pointer),
            },
            None,
            LineGap::After(self.gap_rows),
            &self.lines,
        );
    }
}

pub fn tooltip_detail(config: &GuiConfig) -> TooltipDetail {
    if config.advanced_tooltips {
        TooltipDetail::Advanced
    } else {
        TooltipDetail::Basic
    }
}

fn hovered_entry<'a>(
    size: GuiSize,
    pointer: GuiPoint,
    menu: Entity,
    layout: &MenuLayout,
    parts: &MenuParts,
    occupant: impl Fn(SlotRef) -> Option<Entity>,
) -> Option<HoveredItem<'a>> {
    let geometry = MenuGeometry::of_layout(layout)?;
    let corner = geometry.window(size.width, size.height);
    let Clicked::Entry(entry) = geometry.clicked_at(corner, pointer) else {
        return None;
    };
    let area = geometry.entry_area(entry)?;
    let stack = layout
        .entry(entry)
        .and_then(|slot| parts.slot(slot))
        .and_then(occupant)?;
    Some(HoveredItem {
        menu,
        slot: TooltipSlot::Entry(entry),
        stack: HoveredStack::Entity(stack),
        bounds: GuiRect::new(
            corner.x.saturating_add(area.x),
            corner.y.saturating_add(area.y),
            area.width,
            area.height,
        ),
    })
}

#[cfg_attr(mcrs_lint, mcrs::alloc_sites(12))]
pub(crate) fn request_menu_item_tooltip(
    player: Query<(&PlayerHolders, &Menus, Option<&AttributeInstances>)>,
    menus: Query<(&MenuLayout, &MenuParts)>,
    holders: Query<&Slots>,
    mut stacks: Stacks,
    items: Res<ItemTable>,
    registries: Option<Res<CurrentRegistries>>,
    language: Option<Res<ClientLanguage>>,
    atlas: Option<Res<GuiAtlasLayout>>,
    font: Option<Res<Font>>,
    config: Res<GuiConfig>,
    screens: MenuScreens,
    size: Res<GuiSize>,
    pointer: Res<GuiPointer>,
    mut request: Single<&mut Tooltip, With<ContainerLayer>>,
    mut tooltip: Local<MenuItemTooltip>,
) {
    if registries.as_ref().is_some_and(DetectChanges::is_changed) {
        tooltip.forget_enchantments();
    }
    if language.as_ref().is_some_and(DetectChanges::is_changed)
        || items.is_changed()
        || registries.as_ref().is_some_and(DetectChanges::is_changed)
        || atlas.as_ref().is_some_and(DetectChanges::is_changed)
        || font.as_ref().is_some_and(DetectChanges::is_changed)
    {
        tooltip.forget();
    }
    let shown = (player.single().ok()).and_then(|(_, menus, _)| screens.on_top(menus));
    let (Some(language), Some(_), Some(font), Some(registries), Some(_)) =
        (language, atlas, font, registries, shown)
    else {
        return;
    };
    let occupant = |slot: SlotRef| holders.get(slot.holder).ok()?.get(usize::from(slot.index));
    let pointer = pointer.point();
    let player = player.single().ok();
    let attack = AttackBases::of(
        player.and_then(|(_, _, instances)| instances),
        attribute_bases(EntityType::Player),
    );
    let hovered = player.and_then(|(player, player_menus, _)| {
        let cursor = SlotRef {
            holder: player.cursor,
            index: 0,
        };
        if occupant(cursor).is_some() {
            return None;
        }
        let menu = player_menus.open()?;
        let (layout, parts) = menus.get(menu).ok()?;
        hovered_entry(*size, pointer, menu, layout, parts, occupant)
    });
    let Some(hovered) = hovered else {
        return;
    };
    let style = TooltipStyle {
        view: TooltipView::Standard,
        detail: tooltip_detail(&config),
        attack,
    };
    let sources = LineSources {
        items: &items,
        registries: &registries,
        language: &language,
        font: &font,
    };
    tooltip.follow(hovered, style, &mut stacks, &sources, |_, _| {});
    tooltip.request(hovered, pointer, *size, &mut request);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mcrs_minecraft_attribute_key::attribute_keys::Attribute;
    use mcrs_minecraft_engine_inventory_menu::{MenuButtons, MenuCommandsExt};
    use mcrs_minecraft_engine_item::{ItemCommandsExt, ItemPlugin, StackCommandsExt};
    use mcrs_minecraft_entity_attribute::InstanceEdit;
    use mcrs_minecraft_inventory_file::PlayerItems;
    use mcrs_minecraft_item_shape::NameLookup;
    use mcrs_minecraft_item_shape::NameTable;
    use mcrs_minecraft_item_stack::{Count, Kind};
    use mcrs_minecraft_item_stack_wire::read_wire;
    use mcrs_minecraft_menu_key::menu_keys::MenuType;
    use mcrs_minecraft_player_holders::{PlayerHoldersPlugin, restore_holders};
    use mcrs_minecraft_registry_fixtures::{test_item_table, test_registries};
    use mcrs_minecraft_resource::ResourceLocation;
    use mcrs_minecraft_resource_set::resource_set::ResourceSet;
    use mcrs_test_alloc::CountingAllocator;

    use super::*;
    use crate::container_test_app::insert_gui_assets;
    use crate::menu_screen_kind::ContainerScreen;
    use mcrs_minecraft_gui_primitives::gui_test_assets::GUI;
    use mcrs_minecraft_gui_screen::GuiScreenPlugin;

    fn stack(items: &ItemTable, item: &str) -> ItemStack {
        let name = ResourceLocation::read(item).unwrap();
        let kind = Kind(items.id(NameTable::Item, name).unwrap());
        ItemStack::new(kind, Count::new(1).unwrap())
    }

    fn renamed_stone(items: &ItemTable) -> ItemStack {
        const CUSTOM_NAME: u8 = 6;
        let kind = stack(items, "minecraft:stone").kind();
        let kind = u8::try_from(kind.0).unwrap();
        let wire = [
            1,
            kind,
            1,
            0,
            CUSTOM_NAME,
            0x08,
            0,
            4,
            b'R',
            b'o',
            b'c',
            b'k',
        ];
        let names = RegistryNames::new(test_registries(), items);
        let template = read_wire(&mut wire.as_slice(), &names).unwrap().unwrap();
        ItemStack::normalize(template, items)
    }

    fn chest_app() -> (App, Entity) {
        let items = test_item_table();
        let renamed = renamed_stone(&items);
        let plain = stack(&items, "minecraft:stone");
        let mut app = App::new();
        insert_gui_assets(app.world_mut());
        app.insert_resource(items)
            .insert_resource(CurrentRegistries::new(test_registries().clone()))
            .insert_resource(ClientLanguage::load(ResourceSet::corpus().unwrap().files()).unwrap())
            .insert_resource(GuiConfig {
                scale: 1,
                cursor: None,
                frozen_ticks: None,
                advanced_tooltips: false,
            })
            .insert_resource(GuiSize {
                width: GUI.width,
                height: GUI.height,
                scale: 1,
                framebuffer: UVec2::new(GUI.width.unsigned_abs(), GUI.height.unsigned_abs()),
            })
            .insert_resource(GuiPointer::default())
            .init_resource::<Time<Real>>()
            .add_plugins((GuiScreenPlugin, ItemPlugin, PlayerHoldersPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(
                Update,
                (
                    |mut tooltips: Query<&mut Tooltip>| {
                        for mut tooltip in &mut tooltips {
                            tooltip.clear();
                        }
                    },
                    request_menu_item_tooltip,
                )
                    .chain()
                    .run_if(resource_exists::<ItemTable>),
            );
        let world = app.world_mut();
        world.spawn(ContainerLayer);
        let player = world.spawn_empty().id();
        world
            .run_system_cached_with(restore_holders, (player, PlayerItems::default()))
            .unwrap();
        world.flush();
        let chest = world.spawn(Slots::new(27)).id();
        let mut commands = world.commands();
        commands.entity(player).open_menu(
            MenuLayout::of(MenuType::Generic9x3).unwrap(),
            MenuParts::new([chest, player]).unwrap(),
            MenuButtons::default(),
        );
        commands.spawn_stack(renamed).put_at(chest, 0);
        commands.spawn_stack(plain).put_at(chest, 1);
        world.flush();
        let menu = open_menu(&mut app, player);
        app.world_mut().entity_mut(menu).insert(ContainerScreen);
        (app, player)
    }

    fn open_menu(app: &mut App, player: Entity) -> Entity {
        app.world().get::<Menus>(player).unwrap().open().unwrap()
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;

    fn frame(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .update_with_duration(Duration::from_millis(5));
        app.update();
    }

    fn shown_lines(app: &App) -> Vec<String> {
        let request = app
            .world()
            .try_query::<&Tooltip>()
            .unwrap()
            .single(app.world())
            .unwrap();
        let lines = request.lines().unwrap_or_default();
        lines
            .iter()
            .map(|line| line.iter().map(|span| span.text.as_str()).collect())
            .collect()
    }

    fn hover(app: &mut App, entry: u16) -> Option<String> {
        let layout = MenuLayout::of(MenuType::Generic9x3).unwrap();
        let geometry = MenuGeometry::of_layout(&layout).unwrap();
        let corner = geometry.window(GUI.width, GUI.height);
        let at = geometry.entry(entry).unwrap();
        app.world_mut()
            .resource_mut::<GuiPointer>()
            .set_if_neq(GuiPointer::new(
                IVec2::new(corner.x + at.x + 8, corner.y + at.y + 8).as_dvec2(),
            ));
        frame(app);
        frame(app);
        shown_lines(app).into_iter().next()
    }

    #[test]
    fn the_hovered_entry_shows_the_name_of_its_stack_unless_the_cursor_holds_one() {
        let (mut app, player) = chest_app();
        assert_eq!(hover(&mut app, 0).as_deref(), Some("Rock"));
        assert_eq!(hover(&mut app, 1).as_deref(), Some("Stone"));
        assert_eq!(hover(&mut app, 2), None);
        let cursor = app.world().get::<PlayerHolders>(player).unwrap().cursor;
        let carried = stack(app.world().resource::<ItemTable>(), "minecraft:dirt");
        let world = app.world_mut();
        world.commands().spawn_stack(carried).put_at(cursor, 0);
        world.flush();
        assert_eq!(hover(&mut app, 1), None);
    }

    #[test]
    fn a_weapon_adds_the_attack_base_of_the_local_player() {
        let (mut app, player) = chest_app();
        let sword = stack(app.world().resource::<ItemTable>(), "minecraft:iron_sword");
        let mut instances = AttributeInstances::new(attribute_bases(EntityType::Player).unwrap());
        let _change = instances
            .apply(Attribute::AttackDamage, &InstanceEdit::SetBase(3.0))
            .unwrap();
        let world = app.world_mut();
        let chest = world.get::<Menus>(player).unwrap().open().unwrap();
        let first = MenuLayout::of(MenuType::Generic9x3)
            .unwrap()
            .entry(0)
            .unwrap();
        let chest = world
            .get::<MenuParts>(chest)
            .unwrap()
            .slot(first)
            .unwrap()
            .holder;
        world.entity_mut(player).insert(instances);
        world.commands().spawn_stack(sword).put_at(chest, 3);
        world.flush();
        hover(&mut app, 3);
        assert!(
            shown_lines(&app).contains(&String::from(" 8 Attack Damage")),
            "{:?}",
            shown_lines(&app)
        );
    }

    fn shown_rows(app: &App) -> Vec<(String, Vec<u32>)> {
        let request = app
            .world()
            .try_query::<&Tooltip>()
            .unwrap()
            .single(app.world())
            .unwrap();
        let lines = request.lines().unwrap_or_default();
        lines
            .iter()
            .map(|line| {
                let text = line.iter().map(|span| span.text.as_str()).collect();
                let colors = line.iter().map(|span| span.color).collect();
                (text, colors)
            })
            .collect()
    }

    fn empty_registries() -> CurrentRegistries {
        use mcrs_minecraft_registries::{
            Coverage, Declaration, Entry, RegistriesBuilder, RegistryInput,
        };
        struct Empty;
        impl<'s> RegistryInput<'s> for Empty {
            const COVERAGE: Coverage = Coverage::Synced;
            fn entries(&mut self, _declaration: &Declaration) -> Vec<Entry<'s>> {
                Vec::new()
            }
        }
        let (registries, _) = RegistriesBuilder::new(Vec::new())
            .unwrap()
            .build(Empty)
            .unwrap();
        CurrentRegistries::new(registries)
    }

    fn enchanted_sword(
        items: &ItemTable,
        registries: &CurrentRegistries,
        entries: &[(&str, u8)],
    ) -> ItemStack {
        let registry = registries.registry::<EnchantmentFile>().unwrap();
        let levels: Vec<mcrs_minecraft_enchantment::EnchantmentLevel> = entries
            .iter()
            .map(
                |(name, level)| mcrs_minecraft_enchantment::EnchantmentLevel {
                    enchantment: registry
                        .by_name(ResourceLocation::read(name).unwrap())
                        .unwrap(),
                    level: std::num::NonZeroU8::new(*level).unwrap(),
                },
            )
            .collect();
        let names = RegistryNames::new(registries, items);
        stack(items, "minecraft:diamond_sword")
            .set_typed(
                mcrs_minecraft_enchantment::Enchantments::new(&levels).unwrap(),
                &names,
                items,
            )
            .unwrap()
    }

    fn enchantment_label(
        registries: &CurrentRegistries,
        language: &ClientLanguage,
        id: Id<Enchantment>,
    ) -> String {
        let desc = registries
            .registry::<EnchantmentFile>()
            .unwrap()
            .get(id)
            .unwrap()
            .description
            .clone()
            .name(&**registries)
            .unwrap()
            .map(&ItemHoverMap)
            .unwrap();
        language.plain_text(&desc)
    }

    fn chest_holder(world: &World, player: Entity) -> Entity {
        let chest = world.get::<Menus>(player).unwrap().open().unwrap();
        let first = MenuLayout::of(MenuType::Generic9x3)
            .unwrap()
            .entry(0)
            .unwrap();
        world
            .get::<MenuParts>(chest)
            .unwrap()
            .slot(first)
            .unwrap()
            .holder
    }

    #[test]
    fn enchanted_items_show_sharpness_curses_and_tooltip_order() {
        let (mut app, player) = chest_app();
        let items = *app.world().resource::<ItemTable>();
        let registries = app.world().resource::<CurrentRegistries>().clone();
        let language = ClientLanguage::load(ResourceSet::corpus().unwrap().files()).unwrap();
        let sharp_sword = enchanted_sword(&items, &registries, &[("minecraft:sharpness", 5)]);
        let cursed_sword = enchanted_sword(&items, &registries, &[("minecraft:binding_curse", 1)]);
        let tags = registries.tags::<Enchantment>().unwrap();
        let order_tag = tags.id(TOOLTIP_ORDER_TAG).unwrap();
        let registry = registries.registry::<EnchantmentFile>().unwrap();
        let order: Vec<_> = tags.members(order_tag).collect();
        let (first_id, second_id) = order
            .iter()
            .enumerate()
            .find_map(|(i, &first)| {
                order[i + 1..]
                    .iter()
                    .copied()
                    .find(|&second| first.index() > second.index())
                    .map(|second| (first, second))
            })
            .expect("tooltip_order should contain a pair opposing registry id order");
        let first_name = registry.name(first_id).unwrap().to_string();
        let second_name = registry.name(second_id).unwrap().to_string();
        let first_label = enchantment_label(&registries, &language, first_id);
        let second_label = enchantment_label(&registries, &language, second_id);
        let ordered_sword = enchanted_sword(
            &items,
            &registries,
            &[(second_name.as_str(), 1), (first_name.as_str(), 1)],
        );

        let world = app.world_mut();
        let chest = chest_holder(world, player);
        world.commands().spawn_stack(sharp_sword).put_at(chest, 3);
        world.commands().spawn_stack(cursed_sword).put_at(chest, 4);
        world.commands().spawn_stack(ordered_sword).put_at(chest, 5);
        world.flush();

        hover(&mut app, 3);
        let sharp_rows = shown_rows(&app);
        let (_, sharp_colors) = sharp_rows
            .iter()
            .find(|(text, _)| text == "Sharpness V")
            .expect("expected Sharpness V line");
        assert!(
            !sharp_colors.is_empty() && sharp_colors.iter().all(|&c| c == 0xFFAA_AAAA),
            "{sharp_rows:?}"
        );

        hover(&mut app, 4);
        let cursed_rows = shown_rows(&app);
        let (_, cursed_colors) = cursed_rows
            .iter()
            .find(|(text, _)| text == "Curse of Binding")
            .expect("expected Curse of Binding line");
        assert!(
            !cursed_colors.is_empty() && cursed_colors.iter().all(|&c| c == 0xFFFF_5555),
            "{cursed_rows:?}"
        );

        hover(&mut app, 5);
        let ordered_rows = shown_rows(&app);
        let row_of = |label: &str| {
            ordered_rows
                .iter()
                .position(|(text, _)| text == label || text.starts_with(&format!("{label} ")))
                .unwrap_or_else(|| panic!("missing {label} in {ordered_rows:?}"))
        };
        assert!(
            row_of(&first_label) < row_of(&second_label),
            "expected {first_label} before {second_label} in {ordered_rows:?}"
        );
    }

    #[test]
    fn enchantment_cache_invalidates_across_an_early_return_frame() {
        let (mut app, player) = chest_app();
        let items = *app.world().resource::<ItemTable>();
        let registries = app.world().resource::<CurrentRegistries>().clone();
        let sharp_sword = enchanted_sword(&items, &registries, &[("minecraft:sharpness", 5)]);
        let world = app.world_mut();
        let chest = chest_holder(world, player);
        world.commands().spawn_stack(sharp_sword).put_at(chest, 3);
        world.flush();

        hover(&mut app, 3);
        assert!(
            shown_rows(&app)
                .iter()
                .any(|(text, _)| text == "Sharpness V")
        );

        let menu = open_menu(&mut app, player);
        app.world_mut().entity_mut(menu).remove::<ContainerScreen>();
        app.insert_resource(empty_registries());
        frame(&mut app);
        app.world_mut().entity_mut(menu).insert(ContainerScreen);
        hover(&mut app, 3);
        let invalidated_rows = shown_rows(&app);
        assert!(
            invalidated_rows
                .iter()
                .all(|(text, _)| text != "Sharpness V"),
            "cache stayed stale across early return: {invalidated_rows:?}"
        );
    }

    #[test]
    fn a_steady_hover_frame_allocates_nothing() {
        let (mut app, player) = chest_app();
        let items = *app.world().resource::<ItemTable>();
        let registries = app.world().resource::<CurrentRegistries>().clone();
        let sharp_sword = enchanted_sword(&items, &registries, &[("minecraft:sharpness", 5)]);
        let world = app.world_mut();
        let menu = world.get::<Menus>(player).unwrap().open().unwrap();
        let first = MenuLayout::of(MenuType::Generic9x3)
            .unwrap()
            .entry(0)
            .unwrap();
        let chest = world
            .get::<MenuParts>(menu)
            .unwrap()
            .slot(first)
            .unwrap()
            .holder;
        world.commands().spawn_stack(sharp_sword).put_at(chest, 3);
        world.flush();
        assert_eq!(hover(&mut app, 0).as_deref(), Some("Rock"));
        let world = app.world_mut();
        let system = world.register_system(request_menu_item_tooltip);
        let mut tooltips = world.query::<&mut Tooltip>();
        let mut run = |world: &mut World| {
            for mut tooltip in tooltips.iter_mut(world) {
                tooltip.clear();
            }
            world
                .resource_mut::<Time<Real>>()
                .update_with_duration(Duration::from_millis(5));
            world.run_system(system).unwrap();
        };
        run(world);
        run(world);
        let before = mcrs_test_alloc::allocations();
        run(world);
        let allocations = mcrs_test_alloc::allocations() - before;
        assert_eq!(
            allocations, 0,
            "the hovered entry and its stack did not change"
        );
        assert_eq!(shown_lines(&app).first().map(String::as_str), Some("Rock"));

        hover(&mut app, 3);
        assert!(
            shown_lines(&app).contains(&String::from("Sharpness V")),
            "{:?}",
            shown_lines(&app)
        );
        let world = app.world_mut();
        let system = world.register_system(request_menu_item_tooltip);
        let mut tooltips = world.query::<&mut Tooltip>();
        let mut run = |world: &mut World| {
            for mut tooltip in tooltips.iter_mut(world) {
                tooltip.clear();
            }
            world
                .resource_mut::<Time<Real>>()
                .update_with_duration(Duration::from_millis(5));
            world.run_system(system).unwrap();
        };
        run(world);
        run(world);
        let before = mcrs_test_alloc::allocations();
        run(world);
        let allocations = mcrs_test_alloc::allocations() - before;
        assert_eq!(
            allocations, 0,
            "the hovered enchanted entry and its stack did not change"
        );
    }
}
