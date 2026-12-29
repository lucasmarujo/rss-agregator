//! Notícias, fontes e temas de uma conta, com os detalhes que o site mostra.

use std::cmp::Reverse;

use rusqlite::{Connection, ToSql, params};

use super::StorageError;
use crate::pipeline::{SUMMARY_PENALTY, Score, Signals};

/// Uma notícia, com os dados do artigo da fonte mais confiável entre as que a conta segue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadStory {
    pub id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub link: String,
    pub author: Option<String>,
    /// Foto do artigo ou, se ele não tiver, de outro da mesma notícia.
    pub image_url: Option<String>,
    pub source_id: i64,
    /// O tema ligado de maior peso, se ela tiver algum.
    pub topic_id: Option<i64>,
    /// Data do artigo mais novo.
    pub date: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoryFilter {
    All,
    Topic(i64),
    Story(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowedSource {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub kind: String,
    pub notify_level: String,
    pub hide_shorts: bool,
    pub paused: bool,
    pub topic_ids: Vec<i64>,
}

/// Uma fonte pronta que a conta ainda não segue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadySource {
    pub id: i64,
    pub name: String,
}

/// Uma fonte da tela do computador: as do catálogo, e as que a pessoa trouxe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSource {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub notify_level: String,
    pub is_catalog: bool,
    /// A conta a segue, e ela não está pausada.
    pub is_on: bool,
    /// Buscada só uma vez por dia.
    pub is_daily: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowedTopic {
    pub id: i64,
    pub name: String,
    pub weight: u8,
    pub enabled: bool,
    pub keywords: Vec<String>,
}

/// Pega as `limit` notícias mais recentes das fontes da conta e devolve da maior nota para a menor.
///
/// O limite vem antes da nota para a primeira página nunca ficar presa em notícia velha.
/// Ele também vale para cada fonte, então o tempo não depende do que as outras contas seguem.
pub fn top_stories(
    connection: &Connection,
    account_id: i64,
    filter: StoryFilter,
    limit: u32,
    now: i64,
) -> Result<Vec<ReadStory>, StorageError> {
    let (condition, wanted) = match filter {
        StoryFilter::All => ("?3 IS NULL", None),
        StoryFilter::Topic(id) => (
            "(EXISTS (SELECT 1 FROM story_topic
                      WHERE story_id = own.story_id AND topic_id = ?3)
              OR EXISTS (SELECT 1 FROM account_source_topic
                         WHERE account_id = ?1 AND source_id = own.source_id AND topic_id = ?3))",
            Some(id),
        ),
        StoryFilter::Story(id) => ("own.story_id = ?3", Some(id)),
    };
    let mut statement = connection.prepare_cached(&format!(
        "WITH followed AS MATERIALIZED (
             SELECT source_id, trust, hide_shorts
             FROM account_source JOIN source ON source.id = source_id
             WHERE account_id = ?1 AND removed = 0 AND paused = 0
         ),
         latest AS MATERIALIZED (
             SELECT story_id, max(coalesce(published_at, first_seen_at)) AS date
             FROM followed
             CROSS JOIN article ON article.id IN (
                 SELECT own.id FROM article AS own
                 WHERE own.source_id = followed.source_id AND {condition}
                   AND NOT (hide_shorts AND own.canonical_url LIKE '%youtube.com/shorts/%')
                 ORDER BY own.published_at DESC, own.id DESC
                 LIMIT ?2)
             CROSS JOIN story ON story.id = story_id
             GROUP BY story_id
             ORDER BY date DESC, story_id DESC
             LIMIT ?2
         ),
         visible AS MATERIALIZED (
             SELECT latest.story_id, article.id AS article_id, followed.source_id, trust,
                    canonical_url, image_url, coalesce(published_at, first_seen_at) AS date
             FROM latest
             CROSS JOIN article ON article.story_id = latest.story_id
             CROSS JOIN story ON story.id = latest.story_id
             JOIN followed ON followed.source_id = article.source_id
             WHERE NOT (hide_shorts AND canonical_url LIKE '%youtube.com/shorts/%')
         ),
         tagged AS (
             SELECT latest.story_id, topic_id, weight - iif(in_title, 0, ?4) AS points
             FROM latest
             CROSS JOIN story_topic ON story_topic.story_id = latest.story_id
             JOIN account_topic USING (topic_id)
             WHERE account_id = ?1 AND enabled = 1 AND removed = 0
             UNION ALL
             SELECT visible.story_id, linked.topic_id, weight
             FROM visible
             CROSS JOIN account_source_topic AS linked
                 ON linked.account_id = ?1 AND linked.source_id = visible.source_id
             JOIN account_topic
                 ON account_topic.account_id = ?1 AND account_topic.topic_id = linked.topic_id
             WHERE enabled = 1 AND removed = 0
         ),
         best_topic AS MATERIALIZED (
             SELECT story_id, topic_id, points,
                    row_number() OVER (PARTITION BY story_id
                                       ORDER BY points DESC, topic_id) AS place
             FROM tagged
         ),
         best_article AS MATERIALIZED (
             SELECT story_id, article_id,
                    row_number() OVER (PARTITION BY story_id
                                       ORDER BY trust DESC, article_id) AS place,
                    first_value(image_url) OVER (PARTITION BY story_id
                                                 ORDER BY image_url IS NULL, trust DESC, article_id
                                                ) AS image_url
             FROM visible
         ),
         total AS MATERIALIZED (
             SELECT story_id, max(trust) AS trust, max(date) AS date,
                    min(count(DISTINCT source_id), count(DISTINCT canonical_url)) AS sources
             FROM visible GROUP BY story_id
         )
         SELECT total.story_id, title, summary, canonical_url, author,
                coalesce(article.image_url, best_article.image_url), source_id, topic_id, date,
                coalesce(points, 0), trust, sources
         FROM total
         JOIN best_article ON best_article.story_id = total.story_id AND best_article.place = 1
         JOIN article ON article.id = article_id
         LEFT JOIN best_topic ON best_topic.story_id = total.story_id AND best_topic.place = 1"
    ))?;
    let stories =
        statement.query_map(params![account_id, limit, wanted, SUMMARY_PENALTY], |row| {
            let story = ReadStory {
                id: row.get(0)?,
                title: row.get(1)?,
                summary: row.get(2)?,
                link: row.get(3)?,
                author: row.get(4)?,
                image_url: row.get(5)?,
                source_id: row.get(6)?,
                topic_id: row.get(7)?,
                date: row.get(8)?,
            };
            let signals = Signals {
                topic_weight: row.get(9)?,
                trust: row.get(10)?,
                sources: row.get(11)?,
                newest: story.date,
            };
            Ok((Score::new(signals, now).total(), story))
        })?;
    let mut stories = stories.collect::<Result<Vec<_>, _>>()?;
    stories.sort_by_key(|(score, story)| Reverse((*score, story.date, story.id)));
    Ok(stories.into_iter().map(|(_, story)| story).collect())
}

/// Lê as notícias que a consulta `picked` escolhe, na ordem de `place`.
///
/// Ela devolve `story_id`, `article_id` e `place`, e pode usar a conta em `?1` e `wanted` em `?3`.
/// O artigo escolhido é o que aparece, em vez do da fonte mais confiável.
pub(super) fn picked_stories(
    connection: &Connection,
    account_id: i64,
    picked: &'static str,
    wanted: impl ToSql,
) -> Result<Vec<ReadStory>, StorageError> {
    let mut statement = connection.prepare_cached(&format!(
        "WITH picked AS MATERIALIZED ({picked})
         SELECT own.story_id, article.title, summary, canonical_url, author,
                -- A foto só pode vir de uma fonte que a conta segue ou já seguiu.
                coalesce(image_url,
                         (SELECT other.image_url FROM article AS other
                          JOIN source ON source.id = other.source_id
                          JOIN account_source AS followed
                              ON followed.account_id = ?1 AND followed.source_id = source.id
                          WHERE other.story_id = own.story_id AND other.image_url IS NOT NULL
                          ORDER BY trust DESC, other.id LIMIT 1)),
                source_id,
                (SELECT topic_id FROM (
                     SELECT topic_id, weight - iif(in_title, 0, ?2) AS points
                     FROM story_topic JOIN account_topic USING (topic_id)
                     WHERE story_id = own.story_id AND account_id = ?1
                       AND enabled = 1 AND removed = 0
                     UNION ALL
                     SELECT topic_id, weight
                     FROM account_source_topic AS linked
                     JOIN account_topic USING (account_id, topic_id)
                     WHERE account_id = ?1 AND linked.source_id = article.source_id
                       AND enabled = 1 AND removed = 0)
                 ORDER BY points DESC, topic_id LIMIT 1),
                coalesce(published_at, first_seen_at)
         FROM picked AS own
         JOIN article ON article.id = article_id
         JOIN story ON story.id = own.story_id
         ORDER BY place, own.story_id DESC"
    ))?;
    let stories = statement.query_map(params![account_id, SUMMARY_PENALTY, wanted], |row| {
        Ok(ReadStory {
            id: row.get(0)?,
            title: row.get(1)?,
            summary: row.get(2)?,
            link: row.get(3)?,
            author: row.get(4)?,
            image_url: row.get(5)?,
            source_id: row.get(6)?,
            topic_id: row.get(7)?,
            date: row.get(8)?,
        })
    })?;
    Ok(stories.collect::<Result<_, _>>()?)
}

/// Lista as fontes da conta, inclusive as pausadas.
pub fn followed_sources(
    connection: &Connection,
    account_id: i64,
) -> Result<Vec<FollowedSource>, StorageError> {
    list_sources(connection, account_id, "removed = 0")
}

/// Lista as fontes das notícias que a conta salvou, inclusive as que ela deixou de seguir.
pub fn saved_sources(
    connection: &Connection,
    account_id: i64,
) -> Result<Vec<FollowedSource>, StorageError> {
    list_sources(
        connection,
        account_id,
        "source.id IN (SELECT source_id FROM account_story
                       JOIN article ON article.id = article_id
                       WHERE account_story.account_id = ?1)",
    )
}

fn list_sources(
    connection: &Connection,
    account_id: i64,
    condition: &'static str,
) -> Result<Vec<FollowedSource>, StorageError> {
    let mut statement = connection.prepare_cached(&format!(
        "SELECT source.id, coalesce(own.name, source.name), url, kind, own.notify_level,
                own.hide_shorts, paused, topic_id
         FROM account_source AS own
         JOIN source ON source.id = own.source_id
         LEFT JOIN account_source_topic AS linked
             ON linked.account_id = own.account_id AND linked.source_id = own.source_id
         WHERE own.account_id = ?1 AND {condition}
         ORDER BY source.id, topic_id"
    ))?;
    let mut rows = statement.query([account_id])?;
    let mut sources: Vec<FollowedSource> = Vec::new();
    while let Some(row) = rows.next()? {
        let id = row.get(0)?;
        if sources.last().is_none_or(|source| source.id != id) {
            sources.push(FollowedSource {
                id,
                name: row.get(1)?,
                url: row.get(2)?,
                kind: row.get(3)?,
                notify_level: row.get(4)?,
                hide_shorts: row.get(5)?,
                paused: row.get(6)?,
                topic_ids: Vec::new(),
            });
        }
        if let (Some(source), Some(topic_id)) = (sources.last_mut(), row.get(7)?) {
            source.topic_ids.push(topic_id);
        }
    }
    Ok(sources)
}

/// Lista as fontes prontas que a conta não segue.
pub fn ready_sources(
    connection: &Connection,
    account_id: i64,
) -> Result<Vec<ReadySource>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT id, name FROM source
         WHERE origin = 'catalogo' AND NOT EXISTS (
             SELECT 1 FROM account_source
             WHERE account_id = ?1 AND source_id = source.id AND removed = 0)
         ORDER BY id",
    )?;
    let sources = statement.query_map([account_id], |row| {
        Ok(ReadySource {
            id: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    Ok(sources.collect::<Result<_, _>>()?)
}

/// Lista todas as fontes do catálogo e as que a conta trouxe, inclusive as pausadas.
pub fn listed_sources(
    connection: &Connection,
    account_id: i64,
) -> Result<Vec<ListedSource>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT source.id, coalesce(own.name, source.name), kind,
                coalesce(own.notify_level, source.notify_level), origin = 'catalogo',
                coalesce(removed = 0 AND paused = 0, 0),
                coalesce(settings ->> 'fetch_interval', 0) >= 86400
         FROM source
         LEFT JOIN account_source AS own ON own.account_id = ?1 AND own.source_id = source.id
         WHERE origin = 'catalogo' OR removed = 0
         ORDER BY source.id",
    )?;
    let sources = statement.query_map([account_id], |row| {
        Ok(ListedSource {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            notify_level: row.get(3)?,
            is_catalog: row.get(4)?,
            is_on: row.get(5)?,
            is_daily: row.get(6)?,
        })
    })?;
    Ok(sources.collect::<Result<_, _>>()?)
}

/// Lista os temas da conta, inclusive os desligados, com as palavras de cada um.
pub fn followed_topics(
    connection: &Connection,
    account_id: i64,
) -> Result<Vec<FollowedTopic>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT topic.id, name, own.weight, own.enabled, keyword
         FROM account_topic AS own
         JOIN topic ON topic.id = own.topic_id
         LEFT JOIN topic_keyword ON topic_keyword.topic_id = topic.id
         WHERE own.account_id = ?1 AND removed = 0
         ORDER BY topic.id, keyword",
    )?;
    let mut rows = statement.query([account_id])?;
    let mut topics: Vec<FollowedTopic> = Vec::new();
    while let Some(row) = rows.next()? {
        let id = row.get(0)?;
        if topics.last().is_none_or(|topic| topic.id != id) {
            topics.push(FollowedTopic {
                id,
                name: row.get(1)?,
                weight: row.get(2)?,
                enabled: row.get(3)?,
                keywords: Vec::new(),
            });
        }
        if let (Some(topic), Some(keyword)) = (topics.last_mut(), row.get(4)?) {
            topic.keywords.push(keyword);
        }
    }
    Ok(topics)
}
