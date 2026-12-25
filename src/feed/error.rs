//! Erros da coleta.

use std::error::Error;
use std::fmt;

use feed_rs::parser::ParseFeedError;

/// O que pode dar errado ao ler uma fonte.
#[derive(Debug)]
pub enum FeedError {
    /// O conteúdo recebido não é um feed que sabemos ler.
    InvalidFeed(ParseFeedError),
}

impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFeed(_) => f.write_str("o conteúdo não é um feed válido"),
        }
    }
}

impl Error for FeedError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidFeed(error) => Some(error),
        }
    }
}

impl From<ParseFeedError> for FeedError {
    fn from(error: ParseFeedError) -> Self {
        Self::InvalidFeed(error)
    }
}
