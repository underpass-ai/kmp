use std::fmt;

/// Why a chosen table gave no words. An absent file and a broken one are kept
/// apart because only the caller knows which of them its operator must hear.
#[derive(Debug)]
pub enum LexicalBridgeFault {
    /// The file could not be read; absent is `ErrorKind::NotFound`.
    Unreadable(std::io::Error),
    /// The file was read and is not a table this kernel accepts.
    Malformed(String),
}

impl LexicalBridgeFault {
    /// Whether there is simply no file there.
    pub fn is_absent(&self) -> bool {
        matches!(self, Self::Unreadable(error) if error.kind() == std::io::ErrorKind::NotFound)
    }
}

impl fmt::Display for LexicalBridgeFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(error) => error.fmt(formatter),
            Self::Malformed(reason) => reason.fmt(formatter),
        }
    }
}

impl std::error::Error for LexicalBridgeFault {}
