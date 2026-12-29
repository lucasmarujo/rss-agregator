//! Páginas com as notícias do banco da coleta.

use std::path::Path;

use rss_agregator::pipeline;
use rss_agregator::scheduler::unix_now;
use rss_agregator::storage;
use rss_agregator_web::data::{FeedRepository, StoredFeed};
use rss_agregator_web::domain::SourceKind;

const HOUR: i64 = 60 * 60;

/// As fontes do catálogo e `count` notícias da primeira, uma por hora.
fn feed(count: i64) -> StoredFeed {
    let now = unix_now();
    let mut connection = storage::open_for_collecting(Path::new(":memory:")).unwrap();
    let articles: Vec<_> = (1..=count)
        .map(|hours| pipeline::Article {
            external_id: hours.to_string(),
            canonical_url: format!("https://openai.com/{hours}"),
            title: format!("Claude{hours} palavra{hours} outra{hours}"),
            summary: Some("Novo agent".into()),
            author: Some("Ana".into()),
            image_url: None,
            published_at: Some(now - hours * HOUR),
        })
        .collect();
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, 1, &articles, now).unwrap();
    transaction.commit().unwrap();
    StoredFeed::new(connection)
}

#[test]
fn shows_the_collected_story() {
    let feed = feed(1);
    let articles = feed.articles().unwrap();
    let article = &articles[0];

    assert_eq!(article.title, "Claude1 palavra1 outra1");
    assert_eq!(article.byline(), "Ana, OpenAI");
    assert_eq!(article.published, "há 1 h");
    assert!(article.published_full.is_some());
    let topic = article.topic.as_ref().unwrap();
    assert_eq!(topic.name, "Agentes");

    assert_eq!(feed.article(article.id).unwrap().as_ref(), Some(article));
    assert_eq!(feed.articles_by_topic(topic.id).unwrap(), articles);
    assert_eq!(feed.article(u64::MAX).unwrap(), None);
    assert!(feed.articles_by_topic(u64::MAX).unwrap().is_empty());
}

#[test]
fn page_has_a_maximum_size() {
    assert_eq!(feed(120).articles().unwrap().len(), 50);
}

#[test]
fn lists_only_the_sources_in_use() {
    let sources = feed(0).sources().unwrap();

    assert_eq!(sources.len(), 10);
    assert!(sources.iter().all(|source| source.kind == SourceKind::Feed));
    let link = |name| {
        &sources
            .iter()
            .find(|source| source.name == name)
            .unwrap()
            .link
    };
    assert_eq!(link("OpenAI"), "openai.com/news/rss.xml");
    assert_eq!(link("Hacker News"), "news.ycombinator.com");
}
