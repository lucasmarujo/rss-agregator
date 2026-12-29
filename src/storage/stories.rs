//! Notícias para a pílula, a lista e o cartão, com as escolhas da conta deste computador.

use rusqlite::{Connection, params};

use super::StorageError;
use crate::pipeline::MIN_COUNTED_SCORE;

/// Os artigos que a conta `?1` vê: os das fontes que ela segue, com as escolhas dela.
pub(super) const VISIBLE: &str = "visible AS MATERIALIZED (
         SELECT article.id, story_id, article.source_id, canonical_url, article.title, published_at,
                coalesce(own.name, source.name) AS source, trust, own.notify_level, first_fetch_at,
                row_number() OVER (PARTITION BY story_id ORDER BY trust DESC, article.id) AS place
         FROM account_source AS own
         JOIN source ON source.id = own.source_id
         JOIN article ON article.source_id = own.source_id
         WHERE own.account_id = ?1 AND removed = 0 AND paused = 0
           AND NOT (hide_shorts AND canonical_url LIKE '%youtube.com/shorts/%')
     )";

/// Os temas ligados de cada notícia e os pontos que dão, com a `SUMMARY_PENALTY` em `?2`.
/// Vem depois de [`VISIBLE`].
pub(super) const TAGGED: &str = "tagged AS (
         SELECT story_id, topic_id, weight - iif(in_title, 0, ?2) AS points
         FROM story_topic JOIN account_topic USING (topic_id)
         WHERE account_id = ?1 AND enabled = 1 AND removed = 0
         UNION ALL
         SELECT story_id, linked.topic_id, weight
         FROM visible
         JOIN account_source_topic AS linked
             ON linked.account_id = ?1 AND linked.source_id = visible.source_id
         JOIN account_topic AS own
             ON own.account_id = ?1 AND own.topic_id = linked.topic_id
         WHERE enabled = 1 AND removed = 0
     )";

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
pub fn count_new_stories(
    connection: &Connection,
    account_id: i64,
    now: i64,
) -> Result<u32, StorageError> {
    let mut statement = connection.prepare_cached(&format!(
        "WITH {VISIBLE}
         SELECT count(*) FROM (
             SELECT 1 FROM visible JOIN story ON story.id = story_id
             WHERE state = 'nova' AND score >= ?2
             GROUP BY story_id
             HAVING max(coalesce(published_at, first_seen_at)) > ?3)"
    ))?;
    Ok(statement.query_row(
        params![account_id, MIN_COUNTED_SCORE, now - NEW_FOR],
        |row| row.get(0),
    )?)
}

/// Lista as notícias mais recentes, de qualquer nota, com a mais nova primeiro.
pub fn latest_stories(
    connection: &Connection,
    account_id: i64,
    limit: u32,
    now: i64,
) -> Result<Vec<ListedStory>, StorageError> {
    let mut statement = connection.prepare_cached(&format!(
        "WITH {VISIBLE},
         latest AS (
             SELECT story_id, state, score,
                    min(count(DISTINCT source_id), count(DISTINCT canonical_url)) AS sources,
                    max(coalesce(published_at, first_seen_at)) AS date
             FROM visible JOIN story ON story.id = story_id
             GROUP BY story_id
             ORDER BY date DESC, story_id DESC
             LIMIT ?2
         )
         SELECT title, canonical_url, source, sources, date,
                state = 'nova' AND score >= ?3 AND date > ?4
         FROM latest JOIN visible USING (story_id)
         WHERE place = 1
         ORDER BY date DESC, story_id DESC"
    ))?;
    let stories = statement.query_map(
        params![account_id, limit, MIN_COUNTED_SCORE, now - NEW_FOR],
        |row| {
            Ok(ListedStory {
                title: row.get(0)?,
                link: row.get(1)?,
                source: row.get(2)?,
                sources: row.get(3)?,
                date: row.get(4)?,
                is_new: row.get(5)?,
            })
        },
    )?;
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
