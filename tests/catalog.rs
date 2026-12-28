//! Fontes prontas num banco em memória.

use std::path::Path;

use rss_agregator::feed::Adapter;
use rss_agregator::notify::MIN_CARD_SCORE;
use rss_agregator::pipeline::{Score, Signals};
use rss_agregator::storage::{self, DueSource};
use rusqlite::Connection;

fn database() -> Connection {
    storage::open(Path::new(":memory:")).unwrap()
}

fn due(connection: &Connection) -> Vec<DueSource> {
    storage::due_sources(connection, 0).unwrap()
}

#[test]
fn adds_the_sources_ready_to_fetch() {
    let mut connection = database();

    assert_eq!(storage::add_catalog(&mut connection).unwrap(), 11);

    let sources = due(&connection);
    assert_eq!(sources.len(), 10);
    assert!(sources.iter().all(|s| s.url.starts_with("https://")));
}

#[test]
fn accepts_only_anthropic_links_from_the_community_feed() {
    let mut connection = database();
    storage::add_catalog(&mut connection).unwrap();

    let restricted: Vec<_> = due(&connection)
        .into_iter()
        .filter_map(|source| Some((source.url, source.link_host?)))
        .collect();

    assert_eq!(restricted.len(), 1);
    assert!(restricted[0].0.ends_with("feed_anthropic_news.xml"));
    assert_eq!(restricted[0].1, "anthropic.com");
}

#[test]
fn only_the_mixed_blog_is_filtered_by_subject() {
    let mut connection = database();
    storage::add_catalog(&mut connection).unwrap();

    let filtered: Vec<_> = due(&connection)
        .into_iter()
        .filter(|source| source.only_ai)
        .map(|source| source.url)
        .collect();

    assert_eq!(filtered, ["https://simonwillison.net/atom/everything/"]);
}

#[test]
fn an_official_story_about_models_reaches_the_card() {
    let mut connection = database();
    storage::add_catalog(&mut connection).unwrap();
    let official: Vec<String> = connection
        .prepare("SELECT name FROM source WHERE trust = 20 ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        official,
        ["OpenAI", "Anthropic", "Google DeepMind", "Google AI"]
    );
    let weight = connection
        .query_row(
            "SELECT weight FROM topic WHERE name = 'Modelos'",
            [],
            |row| row.get(0),
        )
        .unwrap();

    let signals = Signals {
        topic_weight: weight,
        trust: 20,
        sources: 1,
        newest: 0,
    };

    assert_eq!(Score::new(signals, 0).total(), MIN_CARD_SCORE);
}

#[test]
fn only_hacker_news_has_its_own_reader() {
    let mut connection = database();
    storage::add_catalog(&mut connection).unwrap();

    for source in due(&connection) {
        let expected = if source.url.starts_with("https://hn.algolia.com/") {
            Adapter::HackerNews
        } else {
            Adapter::Rss
        };
        assert_eq!(source.adapter, expected, "{}", source.url);
    }
}

#[test]
fn arxiv_starts_off_and_is_fetched_once_a_day() {
    let mut connection = database();
    storage::add_catalog(&mut connection).unwrap();
    let arxiv = |source: &DueSource| source.url.contains("arxiv.org");
    assert!(!due(&connection).iter().any(arxiv));

    let changed = connection
        .execute(
            "UPDATE source SET enabled = 1 WHERE name = 'arXiv cs.AI' AND notify_level = 'nunca'",
            [],
        )
        .unwrap();

    assert_eq!(changed, 1);
    let source = due(&connection).into_iter().find(arxiv).unwrap();
    assert_eq!(source.fetch_interval, Some(24 * 60 * 60));
}

#[test]
fn keeps_what_the_person_changed() {
    let mut connection = database();
    // A pessoa já tinha adicionado por conta própria uma fonte que é do catálogo.
    connection
        .execute(
            "INSERT INTO source (name, url, kind, origin)
             VALUES ('Minha', 'https://openai.com/news/rss.xml', 'rss', 'usuario')",
            [],
        )
        .unwrap();
    assert_eq!(storage::add_catalog(&mut connection).unwrap(), 10);
    connection
        .execute("UPDATE source SET enabled = 0", [])
        .unwrap();

    assert_eq!(storage::add_catalog(&mut connection).unwrap(), 0);

    assert!(due(&connection).is_empty());
    let name: String = connection
        .query_row(
            "SELECT name FROM source WHERE url = 'https://openai.com/news/rss.xml'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(name, "Minha");
}
