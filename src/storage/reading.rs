//! Notícias, fontes e temas com os detalhes que o site mostra.

use rusqlite::{Connection, params};

use super::StorageError;
use crate::pipeline::SUMMARY_PENALTY;

/// Uma notícia, com os dados do artigo da fonte mais confiável entre as que falam dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadStory {
    pub id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub link: String,
    pub author: Option<String>,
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
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowedTopic {
    pub id: i64,
    pub name: String,
    pub weight: u8,
    pub keywords: Vec<String>,
}

/// Pega as `limit` notícias mais recentes e devolve da maior nota para a menor.
///
/// O limite vem antes da nota para a primeira página nunca ficar presa em notícia velha.
pub fn top_stories(
    connection: &Connection,
    filter: StoryFilter,
    limit: u32,
) -> Result<Vec<ReadStory>, StorageError> {
    let (condition, wanted) = match filter {
        StoryFilter::All => ("?2 IS NULL", None),
        StoryFilter::Topic(id) => (
            "story.id IN (SELECT story_id FROM story_topic WHERE topic_id = ?2)",
            Some(id),
        ),
        StoryFilter::Story(id) => ("story.id = ?2", Some(id)),
    };
    let mut statement = connection.prepare_cached(&format!(
        "WITH latest AS (
             SELECT story.id, story.title, score,
                    max(coalesce(published_at, first_seen_at)) AS date
             FROM story JOIN article ON story_id = story.id
             WHERE {condition}
             GROUP BY story.id
             ORDER BY date DESC, story.id DESC
             LIMIT ?1
         )
         SELECT latest.id, latest.title, summary, canonical_url, author, source_id,
                (SELECT topic.id FROM story_topic JOIN topic ON topic.id = topic_id
                 WHERE story_id = latest.id AND topic.enabled = 1
                 ORDER BY weight - iif(in_title, 0, ?3) DESC, topic.id LIMIT 1),
                date
         FROM latest
         JOIN article ON article.id = (
             SELECT article.id FROM article JOIN source ON source.id = source_id
             WHERE story_id = latest.id
             ORDER BY trust DESC, article.id
             LIMIT 1)
         ORDER BY score DESC, date DESC, latest.id DESC"
    ))?;
    let stories = statement.query_map(params![limit, wanted, SUMMARY_PENALTY], |row| {
        Ok(ReadStory {
            id: row.get(0)?,
            title: row.get(1)?,
            summary: row.get(2)?,
            link: row.get(3)?,
            author: row.get(4)?,
            source_id: row.get(5)?,
            topic_id: row.get(6)?,
            date: row.get(7)?,
        })
    })?;
    Ok(stories.collect::<Result<_, _>>()?)
}

/// Lista todas as fontes. As desligadas entram porque ainda podem ter notícias no banco.
pub fn followed_sources(connection: &Connection) -> Result<Vec<FollowedSource>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT id, name, url, kind, notify_level, coalesce(settings ->> 'hide_shorts', 0),
                enabled
         FROM source ORDER BY id",
    )?;
    let sources = statement.query_map([], |row| {
        Ok(FollowedSource {
            id: row.get(0)?,
            name: row.get(1)?,
            url: row.get(2)?,
            kind: row.get(3)?,
            notify_level: row.get(4)?,
            hide_shorts: row.get(5)?,
            enabled: row.get(6)?,
        })
    })?;
    Ok(sources.collect::<Result<_, _>>()?)
}

/// Lista os temas ligados, com as palavras de cada um.
pub fn followed_topics(connection: &Connection) -> Result<Vec<FollowedTopic>, StorageError> {
    let mut statement = connection.prepare_cached(
        "SELECT id, name, weight, keyword
         FROM topic LEFT JOIN topic_keyword ON topic_id = id
         WHERE enabled = 1
         ORDER BY id, keyword",
    )?;
    let mut rows = statement.query([])?;
    let mut topics: Vec<FollowedTopic> = Vec::new();
    while let Some(row) = rows.next()? {
        let id = row.get(0)?;
        if topics.last().is_none_or(|topic| topic.id != id) {
            topics.push(FollowedTopic {
                id,
                name: row.get(1)?,
                weight: row.get(2)?,
                keywords: Vec::new(),
            });
        }
        if let (Some(topic), Some(keyword)) = (topics.last_mut(), row.get(3)?) {
            topic.keywords.push(keyword);
        }
    }
    Ok(topics)
}
