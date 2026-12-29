//! De onde vêm as notícias. As páginas só conhecem o contrato [`FeedRepository`].

mod choices;
mod sample;
mod stored;

use std::collections::HashSet;
use std::error::Error;
use std::fmt;

use crate::domain::{Article, ReadySource, Search, Source, Topic};

pub use choices::{AccountChoices, TestError};
pub use sample::SampleFeed;
pub use stored::StoredFeed;

/// Quantas notícias a busca mostra, no máximo.
pub const MAX_RESULTS: usize = 50;

/// `account` é o número da conta de quem está lendo.
pub trait FeedRepository: Send + Sync {
    /// Notícias da mais importante para a menos importante.
    fn articles(&self, account: i64) -> Result<Vec<Article>, RepositoryError>;
    fn article(&self, account: i64, id: u64) -> Result<Option<Article>, RepositoryError> {
        Ok(self
            .articles(account)?
            .into_iter()
            .find(|item| item.id == id))
    }

    fn articles_by_topic(
        &self,
        account: i64,
        topic_id: u64,
    ) -> Result<Vec<Article>, RepositoryError> {
        let mut articles = self.articles(account)?;
        articles.retain(|item| {
            item.topic
                .as_ref()
                .is_some_and(|topic| topic.id == topic_id)
        });
        Ok(articles)
    }

    /// O que combina com a busca, do mais novo para o mais antigo.
    ///
    /// Traz até uma notícia a mais que [`MAX_RESULTS`], para a página saber que há outras.
    fn search(&self, account: i64, search: &Search) -> Result<Vec<Article>, RepositoryError>;

    /// O que o leitor salvou, do mais recente para o mais antigo.
    fn saved(&self, account: i64) -> Result<Vec<Article>, RepositoryError>;

    /// Números das notícias que o leitor salvou, para as listas.
    fn saved_ids(&self, account: i64) -> Result<HashSet<u64>, RepositoryError> {
        Ok(self.saved(account)?.iter().map(|item| item.id).collect())
    }

    /// Diz se o leitor salvou a notícia.
    fn is_saved(&self, account: i64, id: u64) -> Result<bool, RepositoryError>;

    /// Fontes que o leitor acompanha, inclusive as pausadas.
    fn sources(&self, account: i64) -> Result<Vec<Source>, RepositoryError>;
    fn source(&self, account: i64, id: u64) -> Result<Option<Source>, RepositoryError> {
        Ok(self
            .sources(account)?
            .into_iter()
            .find(|item| item.id == id))
    }

    /// Fontes prontas que ele ainda não acompanha.
    fn ready_sources(&self, account: i64) -> Result<Vec<ReadySource>, RepositoryError>;

    /// Temas, na ordem em que aparecem para escolher. Os desligados também vêm.
    fn topics(&self, account: i64) -> Result<Vec<Topic>, RepositoryError>;

    fn topic(&self, account: i64, id: u64) -> Result<Option<Topic>, RepositoryError> {
        Ok(self.topics(account)?.into_iter().find(|item| item.id == id))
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
