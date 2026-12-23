use bevy::prelude::*;
use mcrs_minecraft_client_options::ClientOptions;
use mcrs_minecraft_client_widget::{GuiInput, Widget, WidgetKind, WidgetValue};
use mcrs_minecraft_gui_geometry::{BUTTON_HEIGHT, DONE_BUTTON_WIDTH, GuiExtent, GuiRect};
use mcrs_minecraft_gui_screen::ScreenEntry;
use mcrs_minecraft_gui_screen::WorldPause;
use mcrs_minecraft_widget_kernel::WidgetId;

use crate::mouse_settings_screen::MouseSettingsScreen;
use crate::option_screen::{OptionInput, OptionLayout, OptionScreen};
use crate::option_sub_screen::{self, OptionList, boolean_button, option_sub_screen};
use mcrs_minecraft_font::{ClientLanguage, Font};
use mcrs_minecraft_gui_menu::Menu;
use mcrs_minecraft_gui_menu::widgets_of;
use mcrs_minecraft_gui_menu_draw::MenuLayer;

pub(crate) const MOUSE_SETTINGS: WidgetId = WidgetId(3);
pub(crate) const OPERATOR_ITEMS_TAB: WidgetId = WidgetId(4);

#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[require(ScreenEntry, MenuLayer, WorldPause = WorldPause::Pause)]
pub(crate) struct ControlsScreen;

pub(crate) fn controls_screen(
    screen: GuiExtent,
    language: &ClientLanguage,
    font: &Font,
    options: &ClientOptions,
) -> Option<[Widget; 5]> {
    let [title, done] = option_sub_screen(
        screen,
        language,
        font,
        "controls.title",
        GuiExtent::new(DONE_BUTTON_WIDTH, BUTTON_HEIGHT),
    )?;
    let mut list = OptionList::new(screen);
    let [mouse_settings] = list.option_row([Widget::new(
        MOUSE_SETTINGS,
        GuiRect::default(),
        language.get("options.mouse_settings").to_owned(),
        WidgetKind::Button,
    )])?;
    let [operator_items_tab] = list.option_row([boolean_button(
        language,
        OPERATOR_ITEMS_TAB,
        "options.operatorItemsTab",
        options.operator_items_tab,
    )])?;
    Some([
        title,
        list.into_widget(),
        mouse_settings,
        operator_items_tab,
        done,
    ])
}

impl OptionScreen for ControlsScreen {
    const DONE: WidgetId = option_sub_screen::DONE;

    fn menu(layout: OptionLayout, extent: GuiExtent, input: GuiInput) -> Option<Menu> {
        let widgets = controls_screen(extent, layout.language, layout.font, layout.options)?;
        Some(Menu::new(widgets_of(extent, input, widgets)?))
    }

    fn write_option(options: &mut ClientOptions, widget: &Widget, _input: OptionInput) {
        if widget.id() == OPERATOR_ITEMS_TAB
            && let Some(WidgetValue::Choice(_)) = widget.value()
        {
            options.operator_items_tab = !options.operator_items_tab;
        }
    }

    fn open(widget: WidgetId, mut commands: Commands) -> bool {
        if widget != MOUSE_SETTINGS {
            return false;
        }
        commands.spawn(MouseSettingsScreen);
        true
    }
}
