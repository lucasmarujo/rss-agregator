//! Busca nas notícias guardadas das fontes de uma conta.

use std::collections::HashSet;

use rusqlite::{Connection, params};
use serde_json::json;

use super::StorageError;
use super::reading::{ReadStory, picked_stories};
use crate::pipeline::SearchTerms;

/// O que procurar. Os filtros vazios deixam passar tudo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub terms: SearchTerms,
    /// Só as notícias desta data em diante.
    pub since: Option<i64>,
    pub topic_id: Option<i64>,
    pub source_id: Option<i64>,
}

/// Procura no título, no resumo, no autor e no nome da fonte. Devolve as mais novas primeiro.
///
/// Cada notícia aparece uma vez, com o artigo mais novo entre os que combinam. Assim, quem
/// filtra por uma fonte vê o artigo dela.
/// As palavras são comparadas aqui, e não no SQLite, que não sabe ignorar acentos.
pub fn search_stories(
    connection: &Connection,
    account_id: i64,
    search: &Search,
    limit: usize,
) -> Result<Vec<ReadStory>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT article.id, story_id,
                concat_ws(' ', article.title, summary, author, coalesce(own.name, source.name)),
                coalesce(published_at, first_seen_at) AS date
         FROM account_source AS own
         JOIN source ON source.id = own.source_id
         JOIN article ON article.source_id = own.source_id
         JOIN story ON story.id = story_id
         WHERE own.account_id = ?1 AND removed = 0 AND paused = 0
           AND NOT (hide_shorts AND canonical_url LIKE '%youtube.com/shorts/%')
           AND (?2 IS NULL OR own.source_id = ?2)
           AND (?3 IS NULL OR coalesce(published_at, first_seen_at) >= ?3)
           AND (?4 IS NULL
                OR EXISTS (SELECT 1 FROM story_topic
                           WHERE story_topic.story_id = article.story_id AND topic_id = ?4)
                OR EXISTS (SELECT 1 FROM account_source_topic AS linked
                           WHERE linked.account_id = ?1 AND linked.source_id = own.source_id
                             AND topic_id = ?4))
         ORDER BY date DESC, trust DESC, article.id DESC",
    )?;
    let mut rows = statement.query(params![
        account_id,
        search.source_id,
        search.since,
        search.topic_id
    ])?;
    let mut stories = HashSet::new();
    let mut articles: Vec<i64> = Vec::new();
    while articles.len() < limit
        && let Some(row) = rows.next()?
    {
        let story_id: i64 = row.get(1)?;
        if !stories.contains(&story_id) && search.terms.matches(&row.get::<_, String>(2)?) {
            stories.insert(story_id);
            articles.push(row.get(0)?);
        }
    }
    picked_stories(
        connection,
        account_id,
        "SELECT story_id, article.id AS article_id, key AS place
         FROM json_each(?3) JOIN article ON article.id = value",
        json!(articles).to_string(),
    )
}
