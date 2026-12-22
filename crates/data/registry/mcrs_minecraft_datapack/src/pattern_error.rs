use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatternError {
    Syntax {
        pattern: String,
        reason: String,
    },
    Evaluation {
        pattern: String,
        text: String,
        reason: String,
    },
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { pattern, reason } => write!(f, "pattern {pattern:?}: {reason}"),
            Self::Evaluation {
                pattern,
                text,
                reason,
            } => write!(f, "pattern {pattern:?} on {text:?}: {reason}"),
        }
    }
}

impl Error for PatternError {}
