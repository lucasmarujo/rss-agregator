//! De onde vêm as notícias. As páginas só conhecem o contrato [`FeedRepository`].

mod sample;
mod stored;

use std::error::Error;
use std::fmt;

use crate::domain::{Article, Source, Topic};

pub use sample::SampleFeed;
pub use stored::StoredFeed;

pub trait FeedRepository: Send + Sync {
    /// Notícias da mais importante para a menos importante.
    fn articles(&self) -> Result<Vec<Article>, RepositoryError>;
    fn article(&self, id: u64) -> Result<Option<Article>, RepositoryError> {
        Ok(self.articles()?.into_iter().find(|item| item.id == id))
    }

    fn articles_by_topic(&self, topic_id: u64) -> Result<Vec<Article>, RepositoryError> {
        let mut articles = self.articles()?;
        articles.retain(|item| {
            item.topic
                .as_ref()
                .is_some_and(|topic| topic.id == topic_id)
        });
        Ok(articles)
    }

    /// Fontes que o leitor acompanha.
    fn sources(&self) -> Result<Vec<Source>, RepositoryError>;
    fn source(&self, id: u64) -> Result<Option<Source>, RepositoryError> {
        Ok(self.sources()?.into_iter().find(|item| item.id == id))
    }

    /// Temas, na ordem em que aparecem para escolher.
    fn topics(&self) -> Result<Vec<Topic>, RepositoryError>;

    fn topic(&self, id: u64) -> Result<Option<Topic>, RepositoryError> {
        Ok(self.topics()?.into_iter().find(|item| item.id == id))
    }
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
