//! Notícias, fontes e temas do banco que a coleta enche.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, Datelike, FixedOffset, Timelike};
use rss_agregator::age::age;
use rss_agregator::feed::Adapter;
use rss_agregator::pipeline::{Digest, SearchTerms, Section};
use rss_agregator::scheduler::unix_now;
use rss_agregator::storage::{
    self, FollowedSource, FollowedTopic, ReadStory, StorageError, StoryFilter,
};
use rusqlite::Connection;

use super::{FeedRepository, MAX_RESULTS, RepositoryError};
use crate::domain::{Article, Block, Notify, ReadySource, Search, Source, SourceKind, Topic};
use crate::lang::Lang;
use crate::t;

/// Quantas notícias uma página mostra, no máximo.
const PAGE_SIZE: u32 = 50;
/// Horário de Brasília, que não tem mais horário de verão.
const BRASILIA: i32 = -3 * 60 * 60;
const DAY: i64 = 24 * 60 * 60;
const HACKER_NEWS: &str = "news.ycombinator.com";
const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];
const ENGLISH_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub struct StoredFeed {
    connection: Mutex<Connection>,
}

impl StoredFeed {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection: Mutex::new(connection),
        }
    }

    fn read<T>(
        &self,
        query: impl FnOnce(&Connection) -> Result<T, StorageError>,
    ) -> Result<T, RepositoryError> {
        // As leituras não deixam nada pela metade, então um pânico anterior não atrapalha.
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(query(&connection)?)
    }

    fn stories(
        &self,
        account: i64,
        filter: StoryFilter,
        limit: u32,
    ) -> Result<Vec<Article>, RepositoryError> {
        let now = unix_now();
        self.articles_of(account, now, |connection| {
            Ok((
                storage::top_stories(connection, account, filter, limit, now)?,
                storage::followed_sources(connection, account)?,
            ))
        })
    }

    /// Tudo o que a conta salvou, ou só a notícia `id`.
    fn saved_articles(
        &self,
        account: i64,
        id: Option<i64>,
    ) -> Result<Vec<Article>, RepositoryError> {
        self.articles_of(account, unix_now(), |connection| {
            Ok((
                storage::saved_stories(connection, account, id)?,
                storage::saved_sources(connection, account)?,
            ))
        })
    }

    /// Junta as notícias de `query` com as fontes delas, que vêm na mesma leitura, e os temas.
    fn articles_of(
        &self,
        account: i64,
        now: i64,
        query: impl FnOnce(&Connection) -> Result<(Vec<ReadStory>, Vec<FollowedSource>), StorageError>,
    ) -> Result<Vec<Article>, RepositoryError> {
        let ((stories, sources), topics) = self.read(|connection| {
            Ok((
                query(connection)?,
                storage::followed_topics(connection, account)?,
            ))
        })?;
        let sources: HashMap<i64, Source> = sources
            .into_iter()
            .map(|source| (source.id, source.into()))
            .collect();
        let topics: HashMap<i64, Topic> = topics
            .into_iter()
            .map(|topic| (topic.id, topic.into()))
            .collect();
        Ok(stories
            .into_iter()
            .filter_map(|story| {
                let source = sources.get(&story.source_id)?.clone();
                let topic = story.topic_id.and_then(|id| topics.get(&id)).cloned();
                Some(article(story, source, topic, now))
            })
            .collect())
    }
}

impl FeedRepository for StoredFeed {
    fn articles(&self, account: i64) -> Result<Vec<Article>, RepositoryError> {
        self.stories(account, StoryFilter::All, PAGE_SIZE)
    }

    fn article(&self, account: i64, id: u64) -> Result<Option<Article>, RepositoryError> {
        let Ok(id) = i64::try_from(id) else {
            return Ok(None);
        };
        let mut article = self.stories(account, StoryFilter::Story(id), 1)?.pop();
        if article.is_none() {
            // A que a pessoa salvou continua abrindo depois que ela deixa ou pausa a fonte.
            article = self.saved_articles(account, Some(id))?.pop();
        }
        if let Some(article) = &mut article
            && let Some(digest) =
                self.read(|connection| storage::article_digest(connection, &article.url))?
        {
            article.partial = digest.partial;
            article.blocks = blocks(digest);
        }
        Ok(article)
    }

    fn search(&self, account: i64, search: &Search) -> Result<Vec<Article>, RepositoryError> {
        let now = unix_now();
        let wanted = storage::Search {
            terms: SearchTerms::new(&search.text),
            since: Some(now - i64::from(search.days) * DAY),
            topic_id: search.topic.map(u64::cast_signed),
            source_id: search.source.map(u64::cast_signed),
        };
        self.articles_of(account, now, |connection| {
            Ok((
                storage::search_stories(connection, account, &wanted, MAX_RESULTS + 1)?,
                storage::followed_sources(connection, account)?,
            ))
        })
    }

    fn saved(&self, account: i64) -> Result<Vec<Article>, RepositoryError> {
        self.saved_articles(account, None)
    }

    fn is_saved(&self, account: i64, id: u64) -> Result<bool, RepositoryError> {
        let Ok(id) = i64::try_from(id) else {
            return Ok(false);
        };
        let saved =
            self.read(|connection| storage::saved_stories(connection, account, Some(id)))?;
        Ok(!saved.is_empty())
    }

    fn articles_by_topic(
        &self,
        account: i64,
        topic_id: u64,
    ) -> Result<Vec<Article>, RepositoryError> {
        let Ok(id) = i64::try_from(topic_id) else {
            return Ok(Vec::new());
        };
        self.stories(account, StoryFilter::Topic(id), PAGE_SIZE)
    }

    fn sources(&self, account: i64) -> Result<Vec<Source>, RepositoryError> {
        let sources = self.read(|connection| storage::followed_sources(connection, account))?;
        Ok(sources.into_iter().map(Source::from).collect())
    }

    fn ready_sources(&self, account: i64) -> Result<Vec<ReadySource>, RepositoryError> {
        let sources = self.read(|connection| storage::ready_sources(connection, account))?;
        Ok(sources
            .into_iter()
            .map(|source| ReadySource {
                id: source.id.unsigned_abs(),
                name: source.name,
            })
            .collect())
    }

    fn topics(&self, account: i64) -> Result<Vec<Topic>, RepositoryError> {
        let topics = self.read(|connection| storage::followed_topics(connection, account))?;
        Ok(topics.into_iter().map(Topic::from).collect())
    }
}

impl From<StorageError> for RepositoryError {
    fn from(error: StorageError) -> Self {
        Self(format!("{error:?}"))
    }
}

impl From<FollowedSource> for Source {
    fn from(source: FollowedSource) -> Self {
        let adapter = Adapter::from_kind(&source.kind);
        Self {
            id: source.id.unsigned_abs(),
            name: source.name,
            kind: match adapter {
                Some(Adapter::YouTube) => SourceKind::Youtube,
                _ => SourceKind::Feed,
            },
            link: match adapter {
                // O endereço da busca é enorme e não diz nada para quem lê.
                Some(Adapter::HackerNews) => HACKER_NEWS.into(),
                _ => short_link(&source.url),
            },
            notify: match source.notify_level.as_str() {
                "tudo" => Notify::All,
                "nunca" => Notify::Never,
                _ => Notify::Important,
            },
            topic_ids: source
                .topic_ids
                .iter()
                .map(|id| id.unsigned_abs())
                .collect(),
            shorts: !source.hide_shorts,
            paused: source.paused,
        }
    }
}

impl From<FollowedTopic> for Topic {
    fn from(topic: FollowedTopic) -> Self {
        Self {
            id: topic.id.unsigned_abs(),
            name: topic.name,
            keywords: topic.keywords,
            weight: topic.weight,
            enabled: topic.enabled,
        }
    }
}

fn article(story: ReadStory, source: Source, topic: Option<Topic>, now: i64) -> Article {
    Article {
        id: story.id.unsigned_abs(),
        title: story.title,
        summary: story.summary.unwrap_or_default(),
        detail: None,
        topic,
        source,
        url: story.link,
        author: story.author,
        // Numa página segura, o navegador bloqueia ou troca o endereço sem HTTPS.
        image: story.image_url.filter(|url| url.starts_with("https://")),
        published: short_age(now - story.date),
        published_full: full_date(story.date),
        blocks: Vec::new(),
        partial: false,
        figures: Vec::new(),
    }
}

/// O resumo como a página o mostra: o começo em parágrafos e o resto em tópicos com subtítulo.
fn blocks(digest: Digest) -> Vec<Block> {
    let mut blocks = Vec::new();
    for (section, mut points) in digest.sections {
        let heading = match section {
            Section::Opening => {
                blocks.extend(points.into_iter().map(Block::Paragraph));
                continue;
            }
            Section::Titled(title) => Block::Heading(title),
            Section::Main => Block::Label(t("Pontos principais", "Key points").into()),
            Section::Numbers => Block::Label(t("Em números", "By the numbers").into()),
            Section::Quotes => Block::Label(t("O que foi dito", "What was said").into()),
            Section::More => Block::Label(t("Mais detalhes", "More details").into()),
        };
        blocks.push(heading);
        blocks.push(if points.len() == 1 {
            Block::Paragraph(points.remove(0))
        } else {
            Block::List(points)
        });
    }
    blocks
}

/// Deixa o endereço curto: sem "https://", sem "www." e sem a barra do fim.
fn short_link(url: &str) -> String {
    let link = url.split_once("://").map_or(url, |(_, link)| link);
    let link = link.strip_prefix("www.").unwrap_or(link);
    link.trim_end_matches('/').into()
}

/// "há 3 h" ou "3 h ago". Recebe a idade em segundos.
fn short_age(seconds: i64) -> String {
    if Lang::current() == Lang::Portuguese {
        return age(seconds);
    }
    match seconds {
        ..60 => "just now".into(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..DAY => format!("{} h ago", seconds / 3600),
        _ => match seconds / DAY {
            1 => "1 day ago".into(),
            days => format!("{days} days ago"),
        },
    }
}

/// "22 de dezembro de 2026, 18:48" ou "December 22, 2026, 18:48".
fn full_date(seconds: i64) -> Option<String> {
    let date =
        DateTime::from_timestamp(seconds, 0)?.with_timezone(&FixedOffset::east_opt(BRASILIA)?);
    let (day, year, month) = (date.day(), date.year(), date.month0() as usize);
    let day = match Lang::current() {
        Lang::Portuguese => format!("{day} de {} de {year}", MONTHS[month]),
        Lang::English => format!("{} {day}, {year}", ENGLISH_MONTHS[month]),
    };
    Some(format!("{day}, {:02}:{:02}", date.hour(), date.minute()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_date_in_brasilia_time() {
        assert_eq!(
            full_date(1_798_163_280).as_deref(),
            Some("24 de dezembro de 2026, 22:48")
        );
        assert_eq!(full_date(i64::MAX), None);
    }

    #[test]
    fn writes_the_dates_in_english() {
        Lang::English.run(|| {
            assert_eq!(
                full_date(1_798_163_280).as_deref(),
                Some("December 24, 2026, 22:48")
            );
            let ages = [-5, 60, 3 * 3600, DAY, 3 * DAY].map(short_age);
            assert_eq!(
                ages,
                [
                    "just now",
                    "1 min ago",
                    "3 h ago",
                    "1 day ago",
                    "3 days ago"
                ]
            );
        });
    }

    #[test]
    fn organizes_the_digest_in_blocks() {
        let digest = Digest {
            sections: vec![
                (Section::Opening, vec!["A".into(), "B".into()]),
                (Section::Titled("Preço".into()), vec!["C".into()]),
                (Section::Main, vec!["D".into(), "E".into()]),
            ],
            partial: false,
        };
        let expected = |main: &str| {
            [
                Block::Paragraph("A".into()),
                Block::Paragraph("B".into()),
                Block::Heading("Preço".into()),
                Block::Paragraph("C".into()),
                Block::Label(main.into()),
                Block::List(vec!["D".into(), "E".into()]),
            ]
        };
        assert_eq!(blocks(digest.clone()), expected("Pontos principais"));
        Lang::English.run(|| assert_eq!(blocks(digest), expected("Key points")));
    }

    #[test]
    fn shortens_the_link() {
        for (url, link) in [
            ("https://www.theverge.com/rss/", "theverge.com/rss"),
            ("https://example.com", "example.com"),
            ("example.com/feed", "example.com/feed"),
        ] {
            assert_eq!(short_link(url), link);
        }
    }
}
