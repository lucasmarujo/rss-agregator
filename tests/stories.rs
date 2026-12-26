//! Artigos da mesma notícia, num banco em memória.

use std::path::Path;

use rss_agregator::pipeline::Article;
use rss_agregator::storage;
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 24 * 60 * 60;

/// Banco com duas fontes, de `id` 1 e 2.
fn database() -> Connection {
    let connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute_batch(
            "INSERT INTO source (name, url, kind, origin) VALUES
                 ('One', 'https://one.example/feed', 'rss', 'usuario'),
                 ('Two', 'https://two.example/feed', 'rss', 'usuario')",
        )
        .unwrap();
    connection
}

fn article(id: &str, title: &str, published_at: Option<i64>) -> Article {
    Article {
        external_id: id.into(),
        canonical_url: format!("https://example.com/{id}"),
        title: title.into(),
        summary: None,
        author: None,
        image_url: None,
        published_at,
    }
}

fn save(connection: &mut Connection, source_id: i64, articles: &[Article]) -> usize {
    let transaction = connection.transaction().unwrap();
    let saved = storage::save_articles(&transaction, source_id, articles, NOW).unwrap();
    transaction.commit().unwrap();
    saved
}

/// Título de cada notícia e quantos artigos ela tem.
fn stories(connection: &Connection) -> Vec<(String, i64)> {
    connection
        .prepare(
            "SELECT story.title, count(*) FROM story JOIN article ON story_id = story.id
             GROUP BY story.id ORDER BY story.id",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn joins_the_same_news_from_two_sources() {
    let mut connection = database();
    let first = article("1", "Lab opens research center", Some(NOW - DAY));
    let second = article("2", "Lab opens a new research center", Some(NOW));
    let other = article("3", "Another subject entirely here", Some(NOW));

    assert_eq!(save(&mut connection, 1, &[first]), 1);
    assert_eq!(save(&mut connection, 2, &[second, other]), 2);

    assert_eq!(
        stories(&connection),
        [
            ("Lab opens research center".into(), 2),
            ("Another subject entirely here".into(), 1),
        ]
    );
}

#[test]
fn joins_articles_that_arrive_together_or_without_a_date() {
    let mut connection = database();
    let articles = ["1", "2"].map(|id| article(id, "Lab opens research center", None));

    save(&mut connection, 1, &articles);
    save(
        &mut connection,
        2,
        &[article("3", "Lab opens research center", None)],
    );

    assert_eq!(
        stories(&connection),
        [("Lab opens research center".into(), 3)]
    );
}

#[test]
fn does_not_join_news_from_distant_dates() {
    let mut connection = database();
    let on = |id, days| article(id, "Monthly report about research", Some(NOW - days * DAY));
    // As duas chegam hoje, mas foram publicadas com 20 dias de diferença.
    save(&mut connection, 1, &[on("1", 20), on("2", 0)]);
    assert_eq!(stories(&connection).len(), 2);

    // Esta foi publicada um dia depois da mais antiga.
    save(&mut connection, 2, &[on("3", 19)]);

    let counts: Vec<_> = stories(&connection).iter().map(|story| story.1).collect();
    assert_eq!(counts, [2, 1]);
}

#[test]
fn a_joined_story_has_the_topics_of_every_article() {
    let mut connection = database();
    let plain = article("1", "Lab opens center downtown", None);
    let detailed = Article {
        summary: Some("Funding for a safety team.".into()),
        ..article("2", "Lab opens center downtown", None)
    };

    save(&mut connection, 1, &[plain]);
    save(&mut connection, 2, &[detailed]);

    let topics: String = connection
        .query_row(
            "SELECT group_concat(name, ', ' ORDER BY topic.id)
             FROM story_topic JOIN topic ON topic.id = topic_id WHERE story_id = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(topics, "Negócios, Segurança e leis");
}
