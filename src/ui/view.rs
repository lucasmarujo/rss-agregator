//! O que as janelas mostram, já em texto.

use rusqlite::Connection;

use crate::age::age;
use crate::feed::Adapter;
use crate::form::MAX_NAME;
use crate::pipeline::Preview;
use crate::storage::{
    self, CardStory, FollowedSource, ListedSource, ListedStory, NewSource, StorageError,
};

/// Quantas notícias a lista mostra.
const LIST_SIZE: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// O número da pílula.
    pub new_stories: u32,
    pub stories: Vec<Row>,
}

/// Uma linha da lista.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub title: String,
    /// Fonte e idade.
    pub details: String,
    pub link: String,
    pub is_new: bool,
}

/// O que o cartão mostra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardView {
    pub row: Row,
    pub topic: Option<String>,
}

/// O que a janela de fontes mostra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcesView {
    /// As que a pessoa trouxe.
    pub own: Vec<SourceRow>,
    pub catalog: Vec<SourceRow>,
    /// Os temas da conta, com o número e o nome.
    pub topics: Vec<(i64, String)>,
    /// Por que a última mudança não valeu, ou o que acabou de ser salvo.
    pub message: Option<String>,
    /// A fonte que acabou de sair da lista, para a pessoa poder desfazer.
    pub undo: Option<i64>,
}

/// Uma fonte aberta para editar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedSource {
    pub id: i64,
    pub name: String,
    /// O tipo e o endereço.
    pub about: String,
    pub notify_level: String,
    pub is_channel: bool,
    pub shorts: bool,
    pub paused: bool,
    /// Todos os temas da conta: o número, o nome e se está marcado.
    pub topics: Vec<(i64, String, bool)>,
}

impl EditedSource {
    pub fn read(
        connection: &Connection,
        account_id: i64,
        source: FollowedSource,
    ) -> Result<Self, StorageError> {
        let topics = storage::followed_topics(connection, account_id)?;
        Ok(Self {
            about: format!("{}: {}", kind_label(&source.kind), source.url),
            is_channel: source.kind == Adapter::YouTube.kind(),
            topics: topics
                .into_iter()
                .map(|topic| {
                    let chosen = source.topic_ids.contains(&topic.id);
                    (topic.id, topic.name, chosen)
                })
                .collect(),
            id: source.id,
            name: source.name,
            notify_level: source.notify_level,
            shorts: !source.hide_shorts,
            paused: source.paused,
        })
    }
}

fn kind_label(kind: &str) -> &'static str {
    match Adapter::from_kind(kind) {
        Some(Adapter::YouTube) => "YouTube",
        Some(Adapter::HackerNews) => "Hacker News",
        Some(Adapter::Rss) | None => "RSS",
    }
}

/// O que o teste de um link achou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundSource {
    /// Pronta para salvar.
    pub source: NewSource,
    pub heading: &'static str,
    /// Títulos mais novos da fonte.
    pub titles: Vec<String>,
}

impl From<Preview> for FoundSource {
    fn from(
        Preview {
            mut source,
            articles,
        }: Preview,
    ) -> Self {
        // O mesmo limite do site.
        source.name = source.name.chars().take(MAX_NAME).collect();
        Self {
            heading: match source.adapter {
                Adapter::YouTube => "Últimos vídeos",
                Adapter::Rss | Adapter::HackerNews => "Últimas publicações",
            },
            titles: articles.into_iter().map(|article| article.title).collect(),
            source,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    pub id: i64,
    pub name: String,
    pub kind: &'static str,
    /// Quando ela avisa, ou que está pausada.
    pub notice: &'static str,
    pub note: &'static str,
    pub on: bool,
}

impl SourcesView {
    pub fn read(
        connection: &Connection,
        account_id: i64,
        message: Option<String>,
    ) -> Result<Self, StorageError> {
        let (catalog, own): (Vec<_>, Vec<_>) = storage::listed_sources(connection, account_id)?
            .into_iter()
            .partition(|source| source.is_catalog);
        let rows = |sources: Vec<_>| sources.into_iter().map(SourceRow::new).collect();
        Ok(Self {
            own: rows(own),
            catalog: rows(catalog),
            topics: storage::followed_topics(connection, account_id)?
                .into_iter()
                .map(|topic| (topic.id, topic.name))
                .collect(),
            message,
            undo: None,
        })
    }
}

impl SourceRow {
    fn new(source: ListedSource) -> Self {
        Self {
            id: source.id,
            name: source.name,
            kind: kind_label(&source.kind),
            notice: match source.notify_level.as_str() {
                _ if !source.is_on => "Pausada",
                "tudo" => "Avisa de tudo",
                "nunca" => "Nunca avisa",
                _ => "Avisa só o importante",
            },
            note: if source.is_daily {
                "Uma busca por dia"
            } else {
                ""
            },
            on: source.is_on,
        }
    }
}

impl CardView {
    pub fn new(card: CardStory, now: i64) -> Self {
        Self {
            row: Row::new(card.story, now),
            topic: card.topic,
        }
    }
}

impl View {
    pub fn read(connection: &Connection, account_id: i64, now: i64) -> Result<Self, StorageError> {
        Ok(Self {
            new_stories: storage::count_new_stories(connection, account_id, now)?,
            stories: storage::latest_stories(connection, account_id, LIST_SIZE, now)?
                .into_iter()
                .map(|story| Row::new(story, now))
                .collect(),
        })
    }
}

impl Row {
    fn new(story: ListedStory, now: i64) -> Self {
        let age = age(now - story.date);
        let details = match story.sources {
            ..=1 => format!("{}, {age}", story.source),
            sources => format!("{} e mais {}, {age}", story.source, sources - 1),
        };
        Self {
            title: story.title,
            details,
            link: story.link,
            is_new: story.is_new,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60;

    #[test]
    fn tells_how_many_other_sources_there_are() {
        let details = |sources| {
            let story = ListedStory {
                title: "A".into(),
                link: "https://example.com/a".into(),
                source: "Blog".into(),
                sources,
                date: 0,
                is_new: true,
            };
            Row::new(story, 2 * HOUR).details
        };

        assert_eq!(details(1), "Blog, há 2 h");
        assert_eq!(details(3), "Blog e mais 2, há 2 h");
    }
}
