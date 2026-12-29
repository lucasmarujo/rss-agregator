//! O que cada pessoa muda nas suas fontes e temas. Tudo fica na conta dela.

use std::sync::{Mutex, PoisonError};

use rss_agregator::feed::{FeedError, Fetcher};
use rss_agregator::pipeline::{self, Preview};
use rss_agregator::scheduler::unix_now;
use rss_agregator::storage::{
    self, LoweredTopic, NewSource, SavedSource, SavedStory, SavedTopic, SourceChoices, StorageError,
};
use rusqlite::Connection;
use tokio::sync::Semaphore;

use super::RepositoryError;
use crate::domain::{Notify, SourceForm, TopicForm};

/// Quantos testes de fonte o site faz ao mesmo tempo, somando todas as contas.
const MAX_TESTS: usize = 4;

pub struct AccountChoices {
    connection: Mutex<Connection>,
    fetcher: Fetcher,
    tests: Semaphore,
}

/// Por que o teste de uma fonte não deu certo.
#[derive(Debug)]
pub enum TestError {
    /// Já há testes demais agora.
    Busy,
    Feed(FeedError),
}

impl AccountChoices {
    pub fn new(connection: Connection, fetcher: Fetcher) -> Self {
        Self {
            connection: Mutex::new(connection),
            fetcher,
            tests: Semaphore::new(MAX_TESTS),
        }
    }

    /// Abre o link uma vez e mostra o que ele traz. Nada é salvo.
    pub async fn test(&self, link: &str) -> Result<Preview, TestError> {
        let _place = self.tests.try_acquire().map_err(|_| TestError::Busy)?;
        pipeline::preview(&self.fetcher, link, unix_now())
            .await
            .map_err(TestError::Feed)
    }

    pub fn follows(&self, account: i64, url: &str) -> Result<bool, RepositoryError> {
        self.with(|connection| {
            let sources = storage::followed_sources(connection, account)?;
            Ok(sources.iter().any(|source| source.url == url))
        })
    }

    pub fn add_source(
        &self,
        account: i64,
        source: &NewSource,
        form: SourceForm,
    ) -> Result<SavedSource, RepositoryError> {
        self.with(|connection| {
            storage::follow_new_source(connection, account, source, &form.into())
        })
    }

    pub fn follow_source(&self, account: i64, id: i64) -> Result<SavedSource, RepositoryError> {
        self.with(|connection| storage::follow_source(connection, account, id))
    }

    pub fn change_source(
        &self,
        account: i64,
        id: i64,
        form: SourceForm,
    ) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::change_source(connection, account, id, &form.into()))
    }

    pub fn pause_source(
        &self,
        account: i64,
        id: i64,
        paused: bool,
    ) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::pause_source(connection, account, id, paused))
    }

    pub fn remove_source(&self, account: i64, id: i64) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::remove_source(connection, account, id))
    }

    pub fn create_topic(
        &self,
        account: i64,
        form: &TopicForm,
    ) -> Result<SavedTopic, RepositoryError> {
        self.with(|connection| {
            storage::create_topic(connection, account, &form.name, &form.keywords, form.weight)
        })
    }

    pub fn change_topic(
        &self,
        account: i64,
        id: i64,
        form: &TopicForm,
    ) -> Result<SavedTopic, RepositoryError> {
        self.with(|connection| {
            let TopicForm {
                name,
                keywords,
                weight,
            } = form;
            storage::change_topic(connection, account, id, name, keywords, *weight)
        })
    }

    pub fn weigh_topic(&self, account: i64, id: i64, weight: u8) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::weigh_topic(connection, account, id, weight))
    }

    pub fn lower_topic(
        &self,
        account: i64,
        id: i64,
    ) -> Result<Option<LoweredTopic>, RepositoryError> {
        self.with(|connection| storage::lower_topic(connection, account, id))
    }

    pub fn use_topic(&self, account: i64, id: i64, enabled: bool) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::use_topic(connection, account, id, enabled))
    }

    pub fn remove_topic(
        &self,
        account: i64,
        id: i64,
        removed: bool,
    ) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::remove_topic(connection, account, id, removed))
    }

    pub fn save_story(&self, account: i64, id: i64) -> Result<SavedStory, RepositoryError> {
        self.with(|connection| storage::save_story(connection, account, id, unix_now()))
    }

    pub fn unsave_story(&self, account: i64, id: i64) -> Result<bool, RepositoryError> {
        self.with(|connection| storage::unsave_story(connection, account, id))
    }

    fn with<T>(
        &self,
        action: impl FnOnce(&mut Connection) -> Result<T, StorageError>,
    ) -> Result<T, RepositoryError> {
        // Cada gravação é uma transação, então um pânico anterior não deixa nada pela metade.
        let mut connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(action(&mut connection)?)
    }
}

impl From<SourceForm> for SourceChoices {
    fn from(form: SourceForm) -> Self {
        Self {
            name: form.name,
            notify_level: match form.notify {
                Notify::All => "tudo",
                Notify::Important => "importante",
                Notify::Never => "nunca",
            }
            .into(),
            hide_shorts: !form.shorts,
            topic_ids: form.topics,
        }
    }
}
