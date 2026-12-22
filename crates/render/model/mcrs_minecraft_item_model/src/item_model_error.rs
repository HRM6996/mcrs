use core::error::Error;
use core::fmt;

use mcrs_minecraft_core::Direction;
use mcrs_minecraft_model_file::face_bake_error::FaceBakeError;
use mcrs_minecraft_resource::InvalidResourceLocation;
use mcrs_minecraft_resource_set::sprite_error::SpriteError;

use crate::model_id::ModelId;

#[derive(Debug)]
#[non_exhaustive]
pub enum ClientItemError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ClientItemError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "{error}"),
            Self::Invalid(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl Error for ClientItemError {}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ModelBakeError {
    Sprite(SpriteError),
    Face(FaceBakeError),
    NotBaked(ModelId),
    NoTextureArray(String),
    NoFace(Direction),
    TooManyModels,
}

impl fmt::Display for ModelBakeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sprite(error) => write!(formatter, "{error}"),
            Self::Face(error) => write!(formatter, "{error}"),
            Self::NotBaked(model) => write!(formatter, "{model:?} is not baked"),
            Self::NoTextureArray(sprite) => write!(formatter, "{sprite} names no texture array"),
            Self::NoFace(side) => write!(
                formatter,
                "a {} side of an item layer draws no face",
                side.name()
            ),
            Self::TooManyModels => write!(formatter, "the item models outnumber a u32 id"),
        }
    }
}

impl Error for ModelBakeError {}

impl From<SpriteError> for ModelBakeError {
    fn from(error: SpriteError) -> Self {
        Self::Sprite(error)
    }
}

impl From<FaceBakeError> for ModelBakeError {
    fn from(error: FaceBakeError) -> Self {
        Self::Face(error)
    }
}

#[derive(Debug)]
#[non_exhaustive]
pub enum ItemBakeError {
    Colormap(SpriteError),
    Missing(ModelBakeError),
}

impl fmt::Display for ItemBakeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Colormap(error) => write!(formatter, "{error}"),
            Self::Missing(error) => write!(formatter, "the missing model: {error}"),
        }
    }
}

impl Error for ItemBakeError {}

#[derive(Debug)]
pub struct ItemProblem {
    pub id: String,
    pub cause: ItemProblemCause,
}

#[derive(Debug)]
#[non_exhaustive]
pub enum ItemProblemCause {
    InvalidId(InvalidResourceLocation),
    File(ClientItemError),
    Model(ModelBakeError),
    Texture(SpriteError),
}

impl fmt::Display for ItemProblemCause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(error) => error.fmt(formatter),
            Self::File(error) => error.fmt(formatter),
            Self::Model(error) => error.fmt(formatter),
            Self::Texture(error) => error.fmt(formatter),
        }
    }
}

impl fmt::Display for ItemProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { id, cause } = self;
        let outcome = match cause {
            ItemProblemCause::Texture(_) => "draws the missing sprite",
            _ => "is not loaded",
        };
        write!(formatter, "items/{id} {outcome}: {cause}")
    }
}

impl Error for ItemProblem {}
