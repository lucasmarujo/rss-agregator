//! Lista de notícias, num banco em memória.

use std::path::Path;

use rss_agregator::storage::{self, ListedStory};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 60 * 60;
/// A conta deste computador é a primeira.
const ACCOUNT: i64 = 1;

/// Notícia 1: duas fontes, a mais nova há 2 horas. Notícia 2: sem data, chegou há 1 hora.
/// Notícia 3: publicada há 30 horas.
fn database() -> Connection {
    let mut connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute_batch(&format!(
            "INSERT INTO source (id, name, url, kind, origin, trust) VALUES
                 (1, 'Blog', 'https://one.example', 'rss', 'usuario', 10),
                 (2, 'Official', 'https://two.example', 'rss', 'usuario', 20);
             INSERT INTO story (id, title, score, first_seen_at) VALUES
                 (1, 'Joined', 70, {NOW} - {HOUR}),
                 (2, 'Undated', 25, {NOW} - {HOUR}),
                 (3, 'Yesterday', 50, {NOW} - {HOUR});
             INSERT INTO article
                 (source_id, story_id, external_id, canonical_url, title, published_at) VALUES
                 (1, 1, 'a', 'https://one.example/a', 'x', {NOW} - 2 * {HOUR}),
                 (2, 1, 'b', 'https://two.example/b', 'Joined', {NOW} - 5 * {HOUR}),
                 (1, 2, 'c', 'https://one.example/c', 'Undated', NULL),
                 (1, 3, 'd', 'https://one.example/d', 'Yesterday', {NOW} - 30 * {HOUR})"
        ))
        .unwrap();
    storage::local_account(&mut connection, NOW).unwrap();
    connection
}

fn latest(connection: &Connection, limit: u32) -> Vec<ListedStory> {
    storage::latest_stories(connection, ACCOUNT, limit, NOW).unwrap()
}

fn new_titles(connection: &Connection) -> Vec<String> {
    let stories = latest(connection, 50);
    let new: Vec<_> = stories.into_iter().filter(|story| story.is_new).collect();
    // A pílula e a lista contam a mesma coisa.
    let counted = storage::count_new_stories(connection, ACCOUNT, NOW).unwrap();
    assert_eq!(new.len(), counted as usize);
    new.into_iter().map(|story| story.title).collect()
}

#[test]
fn lists_the_newest_first_with_the_most_trusted_source() {
    let connection = database();

    let stories = latest(&connection, 50);

    let titles: Vec<_> = stories.iter().map(|story| story.title.as_str()).collect();
    assert_eq!(titles, ["Undated", "Joined", "Yesterday"]);
    assert_eq!(
        stories[1],
        ListedStory {
            title: "Joined".into(),
            link: "https://two.example/b".into(),
            source: "Official".into(),
            sources: 2,
            date: NOW - 2 * HOUR,
            is_new: true,
        }
    );
    assert_eq!(latest(&connection, 2), stories[..2]);
}

#[test]
fn opening_a_story_makes_it_old() {
    let connection = database();
    assert_eq!(new_titles(&connection), ["Joined"]);

    // Vale o link de qualquer uma das fontes.
    storage::mark_opened(&connection, "https://one.example/a").unwrap();
    storage::mark_opened(&connection, "https://unknown.example").unwrap();

    assert!(new_titles(&connection).is_empty());
}

#[test]
fn opening_keeps_a_saved_story_saved() {
    let connection = database();
    connection
        .execute("UPDATE story SET state = 'salva' WHERE id = 1", [])
        .unwrap();

    storage::mark_opened(&connection, "https://two.example/b").unwrap();

    let state: String = connection
        .query_row("SELECT state FROM story WHERE id = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(state, "salva");
}

#[test]
fn shows_only_the_sources_the_person_follows() {
    let connection = database();
    storage::pause_source(&connection, ACCOUNT, 2, true).unwrap();
    // Sem a fonte oficial, a notícia aparece com o artigo da outra.
    let joined = &latest(&connection, 50)[1];
    assert_eq!((joined.source.as_str(), joined.sources), ("Blog", 1));

    storage::remove_source(&connection, ACCOUNT, 1).unwrap();
    assert!(latest(&connection, 50).is_empty());
    assert!(new_titles(&connection).is_empty());

    storage::pause_source(&connection, ACCOUNT, 2, false).unwrap();
    assert_eq!(new_titles(&connection), ["Joined"]);
}
