//! Temas de cada notícia.

use rusqlite::{Connection, Transaction, TransactionBehavior, params};

use super::StorageError;
use crate::pipeline::TopicMatcher;

/// Quantos artigos, dos mais novos, um tema recém-criado confere.
const MAX_TAGGED: u32 = 20_000;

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

/// Marca com um tema só as notícias que já estão no banco e falam dele.
///
/// Chame depois de gravar as palavras: o que chegar no meio já é marcado pela coleta.
pub(super) fn tag_topic(
    connection: &mut Connection,
    topic_id: i64,
    keywords: &[String],
) -> Result<(), StorageError> {
    let matcher = TopicMatcher::new(keywords.iter().map(|word| (topic_id, word.clone())));
    let mut found = Vec::new();
    {
        // A leitura é a parte demorada e fica fora da transação, para não segurar a coleta.
        let mut statement = connection.prepare_cached(
            "SELECT story_id, title, summary FROM article ORDER BY id DESC LIMIT ?1",
        )?;
        let mut rows = statement.query([MAX_TAGGED])?;
        while let Some(row) = rows.next()? {
            let title = row.get_ref(1)?.as_str().map_err(rusqlite::Error::from)?;
            let summary = row
                .get_ref(2)?
                .as_str_or_null()
                .map_err(rusqlite::Error::from)?;
            let in_title = !matcher.find(&[title]).is_empty();
            if in_title || !matcher.find(&[summary.unwrap_or_default()]).is_empty() {
                found.push((row.get::<_, i64>(0)?, in_title));
            }
        }
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    {
        // A notícia ou o tema podem ter sido apagados desde a leitura.
        let mut insert = transaction.prepare_cached(
            "INSERT INTO story_topic (story_id, topic_id, in_title)
             SELECT story.id, topic.id, ?3 FROM story JOIN topic
             WHERE story.id = ?1 AND topic.id = ?2
             ON CONFLICT (story_id, topic_id) DO UPDATE SET in_title = max(in_title, excluded.in_title)",
        )?;
        for (story_id, in_title) in found {
            insert.execute(params![story_id, topic_id, in_title])?;
        }
    }
    transaction.commit()?;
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
