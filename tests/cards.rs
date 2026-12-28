//! Escolha da notícia do cartão, num banco em memória.

use std::path::Path;

use rss_agregator::storage::{self, CardAction, CardStory};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 60 * 60;

/// Uma fonte buscada pela primeira vez há 10 horas, com avisos no nível `level`.
fn database(level: &str) -> Connection {
    let connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute(
            "INSERT INTO source (id, name, url, kind, origin, notify_level, first_fetch_at)
             VALUES (1, 'Blog', 'https://one.example', 'rss', 'usuario', ?1, ?2)",
            (level, NOW - 10 * HOUR),
        )
        .unwrap();
    connection
}

/// Notícia que chegou há `hours` horas. O título e o link vêm do número dela.
fn add(connection: &Connection, id: i64, score: i64, hours: i64) {
    connection
        .execute_batch(&format!(
            "INSERT INTO story (id, title, score, first_seen_at)
                 VALUES ({id}, 'Story {id}', {score}, {NOW} - {hours} * {HOUR});
             INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
                 VALUES (1, {id}, '{id}', 'https://one.example/{id}', 'x')"
        ))
        .unwrap();
}

fn next(connection: &Connection, now: i64) -> Option<String> {
    let card = storage::next_card(connection, now).unwrap()?;
    Some(card.story.title)
}

fn show(connection: &Connection, id: i64, now: i64) {
    storage::mark_shown(connection, &format!("https://one.example/{id}"), now).unwrap();
}

#[test]
fn chooses_the_best_important_story() {
    let connection = database("importante");
    add(&connection, 1, 69, 1);
    assert_eq!(next(&connection, NOW), None);

    add(&connection, 2, 70, 1);
    add(&connection, 3, 90, 2);

    assert_eq!(next(&connection, NOW).as_deref(), Some("Story 3"));
    show(&connection, 3, NOW);
    assert_eq!(next(&connection, NOW).as_deref(), Some("Story 2"));
    show(&connection, 2, NOW);
    assert_eq!(next(&connection, NOW), None);
}

#[test]
fn shows_three_cards_an_hour() {
    let connection = database("importante");
    for id in 1..=4 {
        add(&connection, id, 100 - id, 1);
    }
    for id in 1..=3 {
        assert!(next(&connection, NOW).is_some());
        show(&connection, id, NOW);
    }

    assert_eq!(next(&connection, NOW + HOUR - 1), None);
    assert_eq!(next(&connection, NOW + HOUR).as_deref(), Some("Story 4"));
}

#[test]
fn ignores_what_is_old_or_already_opened() {
    let connection = database("importante");
    // Veio na primeira busca da fonte.
    add(&connection, 1, 90, 10);
    add(&connection, 2, 90, 1);
    connection
        .execute("UPDATE story SET state = 'aberta' WHERE id = 2", [])
        .unwrap();
    add(&connection, 3, 90, 9);

    assert_eq!(next(&connection, NOW).as_deref(), Some("Story 3"));
    // Passou da validade antes de caber na hora.
    assert_eq!(next(&connection, NOW + 15 * HOUR), None);
}

#[test]
fn follows_the_level_of_the_source() {
    for (level, expected) in [
        ("tudo", Some("Story 1")),
        ("importante", None),
        ("nunca", None),
    ] {
        let connection = database(level);
        add(&connection, 1, 10, 1);
        assert_eq!(next(&connection, NOW).as_deref(), expected, "{level}");
    }

    let connection = database("nunca");
    add(&connection, 1, 100, 1);
    assert_eq!(next(&connection, NOW), None);
}

#[test]
fn brings_the_topic_and_the_most_trusted_source() {
    let connection = database("importante");
    add(&connection, 1, 90, 1);
    connection
        .execute_batch(
            "INSERT INTO source (id, name, url, kind, origin, trust)
                 VALUES (2, 'Official', 'https://two.example', 'rss', 'usuario', 20);
             INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
                 VALUES (2, 1, 'a', 'https://two.example/a', 'x');
             INSERT INTO topic (id, name, weight, enabled) VALUES
                 (50, 'Off', 40, 0), (51, 'Low', 5, 1), (52, 'High', 35, 1);
             INSERT INTO story_topic (story_id, topic_id) VALUES (1, 50), (1, 51), (1, 52)",
        )
        .unwrap();

    let Some(CardStory { story, topic }) = storage::next_card(&connection, NOW).unwrap() else {
        panic!("no card");
    };

    assert_eq!(topic.as_deref(), Some("High"));
    assert_eq!(story.source, "Official");
    assert_eq!(story.link, "https://two.example/a");
    assert_eq!((story.sources, story.date), (2, NOW - HOUR));
}

#[test]
fn does_what_the_person_asks_on_the_card() {
    let less = |topic: &str| CardAction::Less(topic.to_owned());
    for (action, state, name, weight) in [
        (CardAction::Open, "aberta", "abrir", 7),
        (CardAction::Save, "salva", "salvar", 7),
        (less("Rust"), "nova", "menos", 2),
        (less("Unknown"), "nova", "menos", 7),
    ] {
        let mut connection = database("importante");
        add(&connection, 1, 90, 1);
        connection
            .execute("INSERT INTO topic (name, weight) VALUES ('Rust', 7)", [])
            .unwrap();
        show(&connection, 1, NOW);

        storage::act_on_card(&mut connection, "https://one.example/1", &action).unwrap();

        let saved: (String, String, i64) = connection
            .query_row(
                "SELECT state, action, (SELECT weight FROM topic WHERE name = 'Rust')
                 FROM story JOIN notification ON story_id = story.id",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(saved, (state.into(), name.into(), weight));
    }
}

#[test]
fn the_weight_of_a_topic_stops_at_zero() {
    let mut connection = database("importante");
    connection
        .execute("INSERT INTO topic (name, weight) VALUES ('Rust', 7)", [])
        .unwrap();

    for _ in 0..3 {
        let action = CardAction::Less("Rust".into());
        storage::act_on_card(&mut connection, "https://one.example/1", &action).unwrap();
    }

    let weight: i64 = connection
        .query_row("SELECT weight FROM topic WHERE name = 'Rust'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(weight, 0);
}
