//! Páginas com as notícias do banco da coleta.

use std::path::Path;

use rss_agregator::pipeline::{self, Digest, Section};
use rss_agregator::scheduler::unix_now;
use rss_agregator::storage::{self, PageVisit};
use rss_agregator_web::data::{FeedRepository, MAX_RESULTS, StoredFeed};
use rss_agregator_web::domain::{Block, Search, SourceKind};

const HOUR: i64 = 60 * 60;

/// A conta deste computador, criada pelo banco de teste.
const ACCOUNT: i64 = 1;

/// As fontes do catálogo e `count` notícias da primeira, uma por hora.
fn feed(count: i64) -> StoredFeed {
    feed_with(count, "https://images.example")
}

fn feed_with(count: i64, photos: &str) -> StoredFeed {
    let now = unix_now();
    let mut connection = storage::open_for_collecting(Path::new(":memory:")).unwrap();
    let articles: Vec<_> = (1..=count)
        .map(|hours| pipeline::Article {
            external_id: hours.to_string(),
            canonical_url: format!("https://openai.com/{hours}"),
            title: format!("Claude{hours} palavra{hours} outra{hours}"),
            summary: Some("Novo agent".into()),
            author: Some("Ana".into()),
            image_url: Some(format!("{photos}/{hours}.jpg")),
            published_at: Some(now - hours * HOUR),
        })
        .collect();
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, 1, &articles, now).unwrap();
    transaction.commit().unwrap();
    assert_eq!(
        storage::local_account(&mut connection, now).unwrap(),
        ACCOUNT
    );
    StoredFeed::new(connection)
}

#[test]
fn shows_the_collected_story() {
    let feed = feed(1);
    let articles = feed.articles(ACCOUNT).unwrap();
    let article = &articles[0];

    assert_eq!(article.title, "Claude1 palavra1 outra1");
    assert_eq!(article.byline(), "Ana, OpenAI");
    assert_eq!(article.published, "há 1 h");
    assert!(article.published_full.is_some());
    assert_eq!(
        article.image.as_deref(),
        Some("https://images.example/1.jpg")
    );
    let topic = article.topic.as_ref().unwrap();
    assert_eq!(topic.name, "Agentes");

    assert_eq!(
        feed.article(ACCOUNT, article.id).unwrap().as_ref(),
        Some(article)
    );
    assert_eq!(feed.articles_by_topic(ACCOUNT, topic.id).unwrap(), articles);
    assert_eq!(feed.article(ACCOUNT, u64::MAX).unwrap(), None);
    assert!(
        feed.articles_by_topic(ACCOUNT, u64::MAX)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn opens_the_story_with_its_digest() {
    let mut connection = storage::open_for_collecting(Path::new(":memory:")).unwrap();
    let now = unix_now();
    let link = "https://openai.com/a";
    let story = pipeline::Article {
        external_id: "a".into(),
        canonical_url: link.into(),
        title: "Claude".into(),
        summary: Some("Novo agent".into()),
        author: None,
        image_url: None,
        published_at: Some(now),
    };
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, 1, &[story], now).unwrap();
    transaction.commit().unwrap();
    storage::local_account(&mut connection, now).unwrap();
    let id = storage::incomplete_articles(&connection, 1).unwrap()[0].id;
    let page = PageVisit::Opened {
        image: None,
        summary: None,
        digest: Some(Digest {
            sections: vec![(Section::Titled("Preço".into()), vec!["Subiu.".into()])],
            partial: true,
        }),
    };
    storage::save_page(&connection, id, &page).unwrap();

    let feed = StoredFeed::new(connection);
    let listed = &feed.articles(ACCOUNT).unwrap()[0];
    assert!(listed.blocks.is_empty(), "a lista não precisa do resumo");
    let article = feed.article(ACCOUNT, listed.id).unwrap().unwrap();
    assert!(article.partial);
    assert_eq!(
        article.blocks,
        [
            Block::Heading("Preço".into()),
            Block::Paragraph("Subiu.".into())
        ]
    );
}

#[test]
fn page_has_a_maximum_size() {
    assert_eq!(feed(120).articles(ACCOUNT).unwrap().len(), 50);
}

#[test]
fn searches_beyond_the_home_page() {
    let feed = feed(120);
    let find = |text: &str, days| {
        let search = Search {
            text: text.into(),
            days,
            topic: None,
            source: None,
        };
        feed.search(ACCOUNT, &search).unwrap()
    };
    // A notícia de 110 horas atrás não cabe em Hoje.
    let old = find("PALAVRA110", 30);
    assert_eq!(old.len(), 1);
    assert_eq!(old[0].title, "Claude110 palavra110 outra110");
    assert!(find("palavra110", 1).is_empty());
    assert_eq!(find("claude", 30).len(), MAX_RESULTS + 1);
}

#[test]
fn lists_only_the_sources_in_use() {
    let sources = feed(0).sources(ACCOUNT).unwrap();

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

#[test]
fn skips_photos_the_browser_would_block() {
    let feed = feed_with(1, "http://images.example");
    assert_eq!(feed.articles(ACCOUNT).unwrap()[0].image, None);
}
