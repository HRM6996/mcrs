use std::io;

use mcrs_minecraft_protocol::PacketError;
use mcrs_minecraft_text::Text;
use thiserror::Error;

use crate::packet_io_error::PacketIoError;
use crate::session_end::SendError;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ConfigurationError {
    #[error("the server refused the player: {0}")]
    Refused(Text),
    #[error(transparent)]
    PacketIo(#[from] PacketIoError),
    #[error(transparent)]
    Send(#[from] SendError),
}

impl From<io::Error> for ConfigurationError {
    fn from(error: io::Error) -> Self {
        Self::PacketIo(error.into())
    }
}

impl From<PacketError> for ConfigurationError {
    fn from(error: PacketError) -> Self {
        Self::PacketIo(error.into())
    }
}

impl From<mcrs_minecraft_protocol::Error> for ConfigurationError {
    fn from(error: mcrs_minecraft_protocol::Error) -> Self {
        Self::PacketIo(error.into())
    }
}
