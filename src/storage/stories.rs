//! Notícias para as telas.

use rusqlite::{Connection, params};

use super::StorageError;
use crate::pipeline::MIN_COUNTED_SCORE;

/// Por quanto tempo uma notícia conta como nova: 24 horas, em segundos.
pub(super) const NEW_FOR: i64 = 24 * 60 * 60;

/// Uma notícia, como aparece na lista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedStory {
    pub title: String,
    /// Link e nome da fonte mais confiável entre as que falam dela.
    pub link: String,
    pub source: String,
    /// Quantas fontes diferentes falam dela, contando a principal.
    pub sources: u32,
    /// Data do artigo mais novo.
    pub date: i64,
    /// Segue a mesma regra de [`count_new_stories`].
    pub is_new: bool,
}

/// Conta as notícias das últimas 24 horas que têm nota para o contador e ainda não foram abertas.
///
/// Vale a data do artigo mais novo, como na nota. Assim, a primeira busca não conta tudo
/// o que os feeds guardam há semanas.
pub fn count_new_stories(connection: &Connection, now: i64) -> Result<u32, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT count(*) FROM story
         WHERE state = 'nova' AND score >= ?1
           AND EXISTS (SELECT 1 FROM article
                       WHERE story_id = story.id
                         AND coalesce(published_at, first_seen_at) > ?2)",
    )?;
    Ok(statement.query_row(params![MIN_COUNTED_SCORE, now - NEW_FOR], |row| row.get(0))?)
}

/// Lista as notícias mais recentes, de qualquer nota, com a mais nova primeiro.
pub fn latest_stories(
    connection: &Connection,
    limit: u32,
    now: i64,
) -> Result<Vec<ListedStory>, StorageError> {
    let mut statement = connection.prepare_cached(
        "WITH latest AS (
             SELECT story.id, story.title, state, score,
                    min(count(DISTINCT source_id), count(DISTINCT canonical_url)) AS sources,
                    max(coalesce(published_at, first_seen_at)) AS date
             FROM story JOIN article ON story_id = story.id
             GROUP BY story.id
             ORDER BY date DESC, story.id DESC
             LIMIT ?1
         )
         SELECT latest.title, canonical_url, source.name, sources, date,
                state = 'nova' AND score >= ?2 AND date > ?3
         FROM latest
         JOIN article ON article.id = (
             SELECT article.id FROM article JOIN source ON source.id = source_id
             WHERE story_id = latest.id
             ORDER BY trust DESC, article.id
             LIMIT 1)
         JOIN source ON source.id = source_id
         ORDER BY date DESC, latest.id DESC",
    )?;
    let stories = statement.query_map(params![limit, MIN_COUNTED_SCORE, now - NEW_FOR], |row| {
        Ok(ListedStory {
            title: row.get(0)?,
            link: row.get(1)?,
            source: row.get(2)?,
            sources: row.get(3)?,
            date: row.get(4)?,
            is_new: row.get(5)?,
        })
    })?;
    Ok(stories.collect::<Result<_, _>>()?)
}

/// Marca como aberta a notícia que tem este link. Uma notícia salva continua salva.
pub fn mark_opened(connection: &Connection, link: &str) -> Result<(), StorageError> {
    connection.execute(
        "UPDATE story SET state = 'aberta'
         WHERE state = 'nova'
           AND id = (SELECT story_id FROM article WHERE canonical_url = ?1)",
        [link],
    )?;
    Ok(())
}
