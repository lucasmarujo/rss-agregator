//! O que as janelas mostram, já em texto.

use rusqlite::Connection;

use crate::storage::{self, CardStory, ListedStory, StorageError};

/// Quantas notícias a lista mostra.
const LIST_SIZE: u32 = 50;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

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
    pub fn read(connection: &Connection, now: i64) -> Result<Self, StorageError> {
        Ok(Self {
            new_stories: storage::count_new_stories(connection, now)?,
            stories: storage::latest_stories(connection, LIST_SIZE, now)?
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

fn age(seconds: i64) -> String {
    match seconds {
        ..MINUTE => "agora".into(),
        MINUTE..HOUR => format!("há {} min", seconds / MINUTE),
        HOUR..DAY => format!("há {} h", seconds / HOUR),
        _ => match seconds / DAY {
            1 => "há 1 dia".into(),
            days => format!("há {days} dias"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_age_in_a_short_way() {
        let ages = [-5, 59, 60, 3 * MINUTE, HOUR, DAY - 1, DAY, 3 * DAY].map(age);

        assert_eq!(
            ages,
            [
                "agora",
                "agora",
                "há 1 min",
                "há 3 min",
                "há 1 h",
                "há 23 h",
                "há 1 dia",
                "há 3 dias"
            ]
        );
    }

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
