//! O que as janelas mostram, já em texto.

use rusqlite::Connection;

use crate::age::age;
use crate::storage::{self, CardStory, ListedStory, StorageError};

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
