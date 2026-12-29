//! Notas das notícias, num banco em memória.

use std::path::Path;

use rss_agregator::storage;
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 24 * 60 * 60;
/// A conta deste computador é a primeira.
const ACCOUNT: i64 = 1;

/// Notícia 1: duas fontes e dois temas. Notícia 2: uma fonte, sem tema nem data.
fn database() -> Connection {
    let mut connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute_batch(&format!(
            "INSERT INTO source (id, name, url, kind, origin, trust) VALUES
                 (1, 'One', 'https://one.example', 'rss', 'usuario', 10),
                 (2, 'Two', 'https://two.example', 'rss', 'usuario', 14);
             INSERT INTO story (id, title, first_seen_at) VALUES (1, 'A', {NOW}), (2, 'B', {NOW});
             INSERT INTO article
                 (source_id, story_id, external_id, canonical_url, title, published_at) VALUES
                 (1, 1, 'a', 'https://example.com/a', 'A', {NOW} - 9 * {DAY}),
                 (1, 1, 'b', 'https://example.com/b', 'A', {NOW} - 9 * {DAY}),
                 (2, 1, 'c', 'https://example.com/c', 'A', {NOW}),
                 (1, 2, 'd', 'https://example.com/d', 'B', NULL);
             INSERT INTO topic (id, name, weight) VALUES (50, 'High', 38), (51, 'Low', 5);
             INSERT INTO story_topic (story_id, topic_id) VALUES (1, 50), (1, 51)"
        ))
        .unwrap();
    storage::local_account(&mut connection, NOW).unwrap();
    connection
}

fn scores(connection: &Connection) -> Vec<i64> {
    connection
        .prepare("SELECT score FROM story ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn uses_the_best_topic_the_best_source_and_the_newest_article() {
    let mut connection = database();

    assert_eq!(
        storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap(),
        2
    );

    // Tema 38 + confiança 14 + duas fontes 15 + novidade 15; e confiança 10 + novidade 15.
    assert_eq!(scores(&connection), [82, 25]);
    assert_eq!(
        storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap(),
        0
    );
}

#[test]
fn follows_the_time_and_the_choices_of_the_person() {
    let mut connection = database();
    storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap();

    storage::update_scores(&mut connection, ACCOUNT, NOW + 2 * DAY).unwrap();
    assert_eq!(scores(&connection), [67, 10]);

    connection
        .execute(
            "UPDATE account_topic SET enabled = 0 WHERE topic_id = 50",
            [],
        )
        .unwrap();
    assert_eq!(
        storage::update_scores(&mut connection, ACCOUNT, NOW + 2 * DAY).unwrap(),
        1
    );
    assert_eq!(scores(&connection), [34, 10]);
}

#[test]
fn counts_only_new_stories_with_enough_score() {
    let mut connection = database();
    let count = |connection: &Connection, now| {
        storage::count_new_stories(connection, ACCOUNT, now).unwrap()
    };
    // Sem nota ainda, nada entra na conta.
    assert_eq!(count(&connection, NOW), 0);

    storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap();

    // A segunda tem nota 25. A primeira tem três artigos, mas é uma notícia só.
    assert_eq!(count(&connection, NOW), 1);
    assert_eq!(count(&connection, NOW + DAY - 1), 1);
    assert_eq!(count(&connection, NOW + DAY), 0);

    // Sem data de publicação, vale a de chegada.
    connection
        .execute("UPDATE story SET score = 40 WHERE id = 2", [])
        .unwrap();
    assert_eq!(count(&connection, NOW), 2);

    connection
        .execute("UPDATE story SET state = 'aberta' WHERE id = 1", [])
        .unwrap();
    assert_eq!(count(&connection, NOW), 1);
}

#[test]
fn a_word_only_in_the_summary_is_worth_less() {
    let mut connection = database();
    storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap();
    assert_eq!(scores(&connection)[0], 82);

    connection
        .execute(
            "UPDATE story_topic SET in_title = 0 WHERE topic_id = 50",
            [],
        )
        .unwrap();
    storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap();
    // Tema 38 menos 10.
    assert_eq!(scores(&connection)[0], 72);

    // Um tema de peso 5 não fica negativo.
    connection
        .execute_batch(
            "DELETE FROM story_topic WHERE topic_id = 50; UPDATE story_topic SET in_title = 0",
        )
        .unwrap();
    storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap();
    assert_eq!(scores(&connection)[0], 44);
}

#[test]
fn uses_only_what_the_account_follows() {
    let mut connection = database();
    storage::pause_source(&connection, ACCOUNT, 2, true).unwrap();
    // O tema dado à fonte vale para tudo o que ela publica.
    connection
        .execute(
            "INSERT INTO account_source_topic VALUES (?1, 1, 51)",
            [ACCOUNT],
        )
        .unwrap();

    storage::update_scores(&mut connection, ACCOUNT, NOW).unwrap();

    // Tema 38 e confiança 10, sem a fonte nova; e tema 5, confiança 10 e novidade 15.
    assert_eq!(scores(&connection), [48, 30]);
}
