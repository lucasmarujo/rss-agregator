//! De onde vêm as notícias. As páginas só conhecem o contrato [`FeedRepository`].

mod sample;

use std::error::Error;
use std::fmt;

use crate::domain::{Article, Source, Topic};

pub use sample::SampleFeed;

pub trait FeedRepository: Send + Sync {
    /// Notícias da mais importante para a menos importante.
    fn articles(&self) -> Result<Vec<Article>, RepositoryError>;
    fn article(&self, id: u64) -> Result<Option<Article>, RepositoryError> {
        Ok(self.articles()?.into_iter().find(|item| item.id == id))
    }

    /// Fontes que o leitor acompanha.
    fn sources(&self) -> Result<Vec<Source>, RepositoryError>;
    fn source(&self, id: u64) -> Result<Option<Source>, RepositoryError> {
        Ok(self.sources()?.into_iter().find(|item| item.id == id))
    }

    /// Temas, na ordem em que aparecem para escolher.
    fn topics(&self) -> Result<Vec<Topic>, RepositoryError>;
}

/// As notícias não puderam ser lidas.
#[derive(Debug)]
pub struct RepositoryError(pub String);

impl fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "não foi possível ler as notícias: {}", self.0)
    }
}

impl Error for RepositoryError {}
