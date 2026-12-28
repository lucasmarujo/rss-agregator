//! Temas de cada notícia.

use rusqlite::{Connection, Transaction, params};

use super::StorageError;
use crate::pipeline::TopicMatcher;

/// Lê as palavras de todos os temas, inclusive dos desligados: assim, ligar um tema de
/// novo já mostra as notícias dele.
pub(super) fn matcher(connection: &Connection) -> Result<TopicMatcher, StorageError> {
    let mut statement = connection.prepare_cached("SELECT topic_id, keyword FROM topic_keyword")?;
    let terms = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TopicMatcher::new(terms))
}

/// Marca uma notícia com os temas do título e do resumo de um artigo.
///
/// Se ela tem vários artigos, basta a palavra estar no título de um deles.
pub(super) fn tag(
    transaction: &Transaction<'_>,
    matcher: &TopicMatcher,
    story_id: i64,
    title: &str,
    summary: &str,
) -> Result<(), StorageError> {
    let mut insert = transaction.prepare_cached(
        "INSERT INTO story_topic (story_id, topic_id, in_title) VALUES (?1, ?2, ?3)
         ON CONFLICT (story_id, topic_id) DO UPDATE SET in_title = max(in_title, excluded.in_title)",
    )?;
    for (text, in_title) in [(title, true), (summary, false)] {
        for topic_id in matcher.find(&[text]) {
            insert.execute(params![story_id, topic_id, in_title])?;
        }
    }
    Ok(())
}

/// Refaz os temas de todas as notícias. Chame quando as palavras dos temas mudarem.
pub fn retag_stories(connection: &mut Connection) -> Result<(), StorageError> {
    let transaction = connection.transaction()?;
    transaction.execute("DELETE FROM story_topic", [])?;
    {
        let matcher = matcher(&transaction)?;
        let mut statement = transaction.prepare("SELECT story_id, title, summary FROM article")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let title = row.get_ref(1)?.as_str().map_err(rusqlite::Error::from)?;
            let summary = row
                .get_ref(2)?
                .as_str_or_null()
                .map_err(rusqlite::Error::from)?;
            let summary = summary.unwrap_or_default();
            tag(&transaction, &matcher, row.get(0)?, title, summary)?;
        }
    }
    transaction.commit()?;
    Ok(())
}
