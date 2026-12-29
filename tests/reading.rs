//! O que o site lê do banco.

use std::path::Path;
use std::time::Instant;

use rss_agregator::pipeline::Article;
use rss_agregator::storage::{self, StoryFilter};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 60 * 60;

/// Conta criada pelo banco de teste.
const ACCOUNT: i64 = 1;

/// Banco com uma conta que segue duas fontes: a 2 é a mais confiável, e a 3 está desligada.
fn database() -> Connection {
    let mut connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute_batch(
            "INSERT INTO source (name, url, kind, origin, trust, enabled) VALUES
                 ('One', 'https://one.example/feed', 'rss', 'usuario', 10, 1),
                 ('Two', 'https://two.example/feed', 'rss', 'usuario', 20, 1),
                 ('Off', 'https://off.example/feed', 'rss', 'usuario', 10, 0)",
        )
        .unwrap();
    assert_eq!(
        storage::local_account(&mut connection, NOW).unwrap(),
        ACCOUNT
    );
    connection
}

fn article(id: &str, title: &str, hours: i64) -> Article {
    Article {
        external_id: id.into(),
        canonical_url: format!("https://example.com/{id}"),
        title: title.into(),
        summary: Some(format!("Resumo {id}")),
        author: None,
        image_url: None,
        published_at: Some(NOW - hours * HOUR),
    }
}

fn save(connection: &mut Connection, source_id: i64, articles: &[Article]) {
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, source_id, articles, NOW).unwrap();
    transaction.commit().unwrap();
}

fn titles(connection: &Connection, filter: StoryFilter, limit: u32) -> Vec<String> {
    storage::top_stories(connection, ACCOUNT, filter, limit, NOW)
        .unwrap()
        .into_iter()
        .map(|story| story.title)
        .collect()
}

#[test]
fn best_score_comes_first_among_the_latest() {
    let mut connection = database();
    save(
        &mut connection,
        1,
        &[
            article("a", "Receita de bolo", 1),
            article("b", "Claude ganha novidades", 2),
            article("c", "Gemini muda de preço", 40),
        ],
    );

    assert_eq!(
        titles(&connection, StoryFilter::All, 2),
        ["Claude ganha novidades", "Receita de bolo"]
    );
}

#[test]
fn story_uses_the_most_trusted_source() {
    let mut connection = database();
    save(
        &mut connection,
        1,
        &[article("a", "Claude aprende a cozinhar bem", 2)],
    );
    save(
        &mut connection,
        2,
        &[article("b", "Claude aprende a cozinhar bem", 1)],
    );

    let stories = storage::top_stories(&connection, ACCOUNT, StoryFilter::All, 10, NOW).unwrap();
    assert_eq!(stories.len(), 1);
    assert_eq!(stories[0].source_id, 2);
    assert_eq!(stories[0].link, "https://example.com/b");
    assert_eq!(stories[0].summary.as_deref(), Some("Resumo b"));
    assert_eq!(stories[0].date, NOW - HOUR);
}

#[test]
fn filters_by_topic_and_by_story() {
    let mut connection = database();
    save(
        &mut connection,
        1,
        &[
            article("a", "Receita de bolo", 1),
            article("b", "Novo benchmark", 2),
        ],
    );
    let all = storage::top_stories(&connection, ACCOUNT, StoryFilter::All, 10, NOW).unwrap();
    let research = all
        .iter()
        .find(|story| story.title == "Novo benchmark")
        .unwrap();
    let cake = all
        .iter()
        .find(|story| story.title == "Receita de bolo")
        .unwrap();

    assert_eq!(cake.topic_id, None);
    let topic = StoryFilter::Topic(research.topic_id.unwrap());
    assert_eq!(titles(&connection, topic, 10), ["Novo benchmark"]);
    assert_eq!(
        titles(&connection, StoryFilter::Story(cake.id), 1),
        ["Receita de bolo"]
    );
    assert!(titles(&connection, StoryFilter::Story(999), 1).is_empty());
}

#[test]
fn story_borrows_the_photo_of_another_source() {
    let mut connection = database();
    let with_photo = Article {
        image_url: Some("https://example.com/a.jpg".into()),
        ..article("a", "Claude aprende a cozinhar bem", 2)
    };
    save(&mut connection, 1, &[with_photo]);
    save(
        &mut connection,
        2,
        &[article("b", "Claude aprende a cozinhar bem", 1)],
    );

    let stories = storage::top_stories(&connection, ACCOUNT, StoryFilter::All, 10, NOW).unwrap();
    assert_eq!(stories[0].link, "https://example.com/b");
    assert_eq!(
        stories[0].image_url.as_deref(),
        Some("https://example.com/a.jpg")
    );
}

#[test]
fn lists_sources_and_topics() {
    let connection = database();
    assert!(storage::use_topic(&connection, ACCOUNT, 4, false).unwrap());

    let sources = storage::followed_sources(&connection, ACCOUNT).unwrap();
    let names: Vec<_> = sources.iter().map(|source| source.name.as_str()).collect();
    assert_eq!(names, ["One", "Two"]);

    let topics = storage::followed_topics(&connection, ACCOUNT).unwrap();
    let off: Vec<_> = topics.iter().filter(|topic| !topic.enabled).collect();
    assert_eq!((topics.len(), off.len(), off[0].id), (6, 1, 4));
    let agents = topics.iter().find(|topic| topic.name == "Agentes").unwrap();
    assert_eq!(
        agents.keywords,
        ["MCP", "agent", "agente", "agentic", "tool use"]
    );
}

/// 30 mil notícias, e a conta segue 100 de 300 fontes.
#[test]
fn page_stays_small_and_fast_with_a_full_database() {
    let connection = database();
    connection
        .execute_batch(
            "WITH RECURSIVE n (i) AS (SELECT 4 UNION ALL SELECT i + 1 FROM n WHERE i < 300)
             INSERT INTO source (id, name, url, kind, origin)
             SELECT i, 'Fonte ' || i, 'https://' || i || '.example', 'rss', 'usuario' FROM n;
             INSERT INTO account_source (account_id, source_id)
             SELECT 1, id FROM source WHERE id BETWEEN 4 AND 101;
             INSERT INTO account_source_topic VALUES (1, 5, 1), (1, 6, 2);
             WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 30000)
             INSERT INTO story (id, title, first_seen_at)
             SELECT i, 'Notícia ' || i, 1800000000 - i FROM n;
             INSERT INTO article (source_id, story_id, external_id, canonical_url, title, published_at)
             SELECT 1 + id % 300, id, id, 'https://example.com/' || id, title, first_seen_at
             FROM story;
             INSERT INTO story_topic (story_id, topic_id) SELECT id, 1 + id % 6 FROM story;",
        )
        .unwrap();

    for filter in [
        StoryFilter::All,
        StoryFilter::Topic(1),
        StoryFilter::Story(7),
    ] {
        let start = Instant::now();
        let stories = storage::top_stories(&connection, ACCOUNT, filter, 50, NOW).unwrap();
        println!("{filter:?}: {} em {:?}", stories.len(), start.elapsed());
        assert!((1..=50).contains(&stories.len()), "{}", stories.len());
        assert!(start.elapsed().as_secs() < 2, "{filter:?} demorou");
    }
}
