//! Banco SQLite e suas migrações.

mod account_topics;
mod accounts;
mod articles;
mod cards;
mod catalog;
mod error;
mod follows;
mod migrations;
mod pages;
mod preferences;
mod reading;
mod saved;
mod scores;
mod search;
mod sources;
mod stories;
mod topics;

use std::path::Path;

use rusqlite::Connection;

pub use account_topics::{
    LoweredTopic, MAX_TOPICS, SavedTopic, change_topic, create_topic, lower_topic, remove_topic,
    use_topic, weigh_topic,
};
pub use accounts::{
    Account, GoogleProfile, account_of_session, close_session, desktop_account, local_account,
    sign_in,
};
pub use articles::{delete_old_stories, save_articles, save_filtered};
pub use cards::{CardAction, CardStory, act_on_card, mark_shown, next_card};
pub use catalog::add_catalog;
pub use error::StorageError;
pub use follows::{
    MAX_SOURCES, SavedSource, SourceChoices, change_source, follow_new_source, follow_source,
    pause_source, remove_source, use_source,
};
pub use pages::{IncompleteArticle, PageVisit, article_digest, incomplete_articles, save_page};
pub use preferences::{pill_position, save_pill_position};
pub use reading::{
    FollowedSource, FollowedTopic, ListedSource, ReadStory, ReadySource, StoryFilter,
    followed_sources, followed_topics, listed_sources, ready_sources, saved_sources, top_stories,
};
pub use saved::{MAX_SAVED, SavedStory, save_story, saved_stories, unsave_story};
pub use scores::update_scores;
pub use search::{Search, search_stories};
pub use sources::{
    DueSource, NewSource, add_source, due_sources, mark_failed, mark_fetched, mark_unchanged,
};
pub use stories::{ListedStory, count_new_stories, latest_stories, mark_opened};
pub use topics::retag_stories;

/// Abre o banco em `path`, cria o arquivo se ele não existir e aplica as migrações.
///
/// Toda conexão do programa deve sair daqui: o SQLite só confere as chaves
/// estrangeiras nas conexões que pedem isso.
pub fn open(path: &Path) -> Result<Connection, StorageError> {
    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    // WAL deixa ler enquanto outra conexão grava.
    connection.pragma_update(None, "journal_mode", "wal")?;
    // Com WAL, uma queda de energia pode perder a última gravação, mas não estraga o banco.
    connection.pragma_update(None, "synchronous", "normal")?;

    migrations::apply(&mut connection)?;
    Ok(connection)
}

/// Abre o banco em `path` com as fontes prontas e os temas em dia, para começar a coleta.
pub fn open_for_collecting(path: &Path) -> Result<Connection, StorageError> {
    let mut connection = open(path)?;
    add_catalog(&mut connection)?;
    retag_stories(&mut connection)?;
    Ok(connection)
}
