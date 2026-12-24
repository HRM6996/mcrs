use mcrs_minecraft_client_options::ClientOptions;
use mcrs_minecraft_client_widget::{Widget, WidgetKind};
use mcrs_minecraft_font::ClientLanguage;
use mcrs_minecraft_gui_geometry::GuiRect;
use mcrs_minecraft_gui_menu::option_caption;
use mcrs_minecraft_widget_kernel::{CycleButton, WidgetId};

pub(crate) struct OptionToggle {
    pub(crate) id: WidgetId,
    pub(crate) name_key: &'static str,
    pub(crate) on_key: &'static str,
    pub(crate) option: fn(&mut ClientOptions) -> &mut bool,
}

impl OptionToggle {
    pub(crate) const fn new(
        id: WidgetId,
        name_key: &'static str,
        option: fn(&mut ClientOptions) -> &mut bool,
    ) -> Self {
        Self {
            id,
            name_key,
            on_key: "options.on",
            option,
        }
    }

    fn button(&self, language: &ClientLanguage, mut options: ClientOptions) -> Widget {
        let value = *(self.option)(&mut options);
        let value_key = if value { self.on_key } else { "options.off" };
        Widget::new(
            self.id,
            GuiRect::default(),
            option_caption(
                language,
                "options.generic_value",
                self.name_key,
                language.get(value_key),
            ),
            WidgetKind::CycleButton(CycleButton::boolean(value)),
        )
    }
}

pub(crate) fn toggle_button(
    toggles: &[OptionToggle],
    language: &ClientLanguage,
    options: &ClientOptions,
    id: WidgetId,
) -> Option<Widget> {
    let toggle = toggles.iter().find(|toggle| toggle.id == id)?;
    Some(toggle.button(language, *options))
}

pub(crate) fn flip_toggle(
    toggles: &[OptionToggle],
    options: &mut ClientOptions,
    id: WidgetId,
) -> bool {
    let Some(toggle) = toggles.iter().find(|toggle| toggle.id == id) else {
        return false;
    };
    let value = (toggle.option)(options);
    *value = !*value;
    true
}
