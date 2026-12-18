use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_resource::ExtractResource;
use mcrs_minecraft_fog::CameraMedium;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, ExtractResource)]
#[extract_app(RenderApp)]
pub struct ActiveCameraMedium(pub CameraMedium);
