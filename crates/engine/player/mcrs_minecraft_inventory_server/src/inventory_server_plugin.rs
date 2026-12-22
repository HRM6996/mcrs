use bevy_app::App;
use bevy_app::Plugin;
use mcrs_minecraft_engine_inventory_click::MenuClickPlugin;
use mcrs_minecraft_engine_inventory_menu::MenuPlugin;
use mcrs_minecraft_engine_item_commit::CommitPlugin;
use mcrs_minecraft_engine_tick::BirthClock;
use mcrs_minecraft_player_holders::PlayerInventoryAction;

use crate::InventoryInput;
use crate::refuse_menu_of_dead::refuse_menu_of_dead;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InventoryServerPlugin;

impl Plugin for InventoryServerPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<MenuPlugin>() {
            app.add_plugins(MenuPlugin);
        }
        if !app.is_plugin_added::<MenuClickPlugin>() {
            app.add_plugins(MenuClickPlugin);
        }
        if !app.is_plugin_added::<CommitPlugin>() {
            app.add_plugins(CommitPlugin);
        }
        app.add_message::<InventoryInput>()
            .add_message::<PlayerInventoryAction>()
            .init_resource::<BirthClock>()
            .add_observer(refuse_menu_of_dead);
    }
}
