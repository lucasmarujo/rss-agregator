//! Temas das notícias, num banco em memória.

use std::path::Path;

use rss_agregator::pipeline::Article;
use rss_agregator::storage;
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;

fn article(id: &str, title: &str, summary: Option<&str>) -> Article {
    Article {
        external_id: id.into(),
        canonical_url: format!("https://example.com/{id}"),
        title: title.into(),
        summary: summary.map(str::to_owned),
        author: None,
        image_url: None,
        published_at: None,
    }
}

/// Banco com uma fonte e as notícias `articles`.
fn with_articles(articles: &[Article]) -> Connection {
    let mut connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute(
            "INSERT INTO source (name, url, kind, origin)
             VALUES ('Blog', 'https://example.com/feed', 'rss', 'usuario')",
            [],
        )
        .unwrap();
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, 1, articles, NOW).unwrap();
    transaction.commit().unwrap();
    connection
}

/// Pares de notícia e tema, em ordem.
fn tags(connection: &Connection) -> Vec<(String, String)> {
    connection
        .prepare(
            "SELECT story.title, topic.name
             FROM story_topic
             JOIN story ON story.id = story_id
             JOIN topic ON topic.id = topic_id
             ORDER BY story.id, topic.id",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(story, topic)| (story.to_string(), topic.to_string()))
        .collect()
}

#[test]
fn new_articles_receive_their_topics() {
    let connection = with_articles(&[
        article("1", "Claude Code gets faster", None),
        article("2", "Startup news", Some("A new funding round.")),
        article("3", "Holiday photos", None),
    ]);

    assert_eq!(
        tags(&connection),
        pairs(&[
            ("Claude Code gets faster", "Modelos"),
            ("Claude Code gets faster", "Ferramentas de código"),
            ("Startup news", "Negócios"),
        ])
    );
}

#[test]
fn changing_the_words_updates_the_old_stories() {
    let mut connection = with_articles(&[
        article("1", "Claude gets faster", None),
        article("2", "New Rust version", Some("A paper about it.")),
    ]);
    connection
        .execute_batch(
            "DELETE FROM topic WHERE name = 'Modelos';
             INSERT INTO topic (id, name, weight, enabled) VALUES (50, 'Rust', 40, 0);
             INSERT INTO topic_keyword VALUES (50, 'rust')",
        )
        .unwrap();

    // Rodar de novo não muda nada.
    for _ in 0..2 {
        storage::retag_stories(&mut connection).unwrap();

        assert_eq!(
            tags(&connection),
            pairs(&[
                ("New Rust version", "Pesquisa"),
                ("New Rust version", "Rust")
            ])
        );
    }
}
