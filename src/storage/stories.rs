//! Leitura das notícias para as telas.

use rusqlite::{Connection, params};

use super::StorageError;
use crate::pipeline::MIN_COUNTED_SCORE;

/// Por quanto tempo uma notícia conta como nova: 24 horas, em segundos.
const NEW_FOR: i64 = 24 * 60 * 60;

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
