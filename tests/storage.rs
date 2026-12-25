//! Banco SQLite de verdade, em arquivo temporário.

use std::fs;
use std::path::PathBuf;

use rss_agregator::storage::{self, StorageError};
use rusqlite::Connection;

/// Pasta temporária, apagada no fim do teste.
struct TempDir(PathBuf);

impl TempDir {
    fn new(test: &str) -> Self {
        let name = format!("rss-agregator-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn database(&self) -> PathBuf {
        self.0.join("feed.db")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const SAMPLE: &str = "
    INSERT INTO source (id, name, url, kind, origin)
        VALUES (1, 'Blog', 'https://example.com/feed', 'rss', 'usuario');
    INSERT INTO story (id, title, first_seen_at) VALUES (1, 'Notícia', 100);
    INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
        VALUES (1, 1, 'a', 'https://example.com/a', 'Notícia');
    INSERT INTO topic (id, name, weight) VALUES (1, 'Modelos', 40);
    INSERT INTO topic_keyword VALUES (1, 'claude');
    INSERT INTO story_topic VALUES (1, 1);
    INSERT INTO notification (story_id, shown_at) VALUES (1, 100);
";

fn count(connection: &Connection, table: &str) -> i64 {
    connection
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

fn pragma(connection: &Connection, name: &str) -> String {
    connection
        .pragma_query_value(None, name, |row| {
            row.get_ref(0).map(|value| match value {
                rusqlite::types::ValueRef::Integer(number) => number.to_string(),
                other => other.as_str().unwrap().to_owned(),
            })
        })
        .unwrap()
}

#[test]
fn creates_the_file_with_every_table_and_setting() {
    let dir = TempDir::new("create");
    let connection = storage::open(&dir.database()).unwrap();

    connection.execute_batch(SAMPLE).unwrap();

    assert_eq!(pragma(&connection, "journal_mode"), "wal");
    assert_eq!(pragma(&connection, "foreign_keys"), "1");
    assert_eq!(pragma(&connection, "user_version"), "1");
}

#[test]
fn keeps_the_data_when_it_opens_again() {
    let dir = TempDir::new("reopen");
    storage::open(&dir.database())
        .unwrap()
        .execute_batch(SAMPLE)
        .unwrap();

    let connection = storage::open(&dir.database()).unwrap();

    assert_eq!(count(&connection, "article"), 1);
}

#[test]
fn refuses_a_file_from_a_newer_version() {
    let dir = TempDir::new("newer");
    storage::open(&dir.database())
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();

    assert!(matches!(
        storage::open(&dir.database()),
        Err(StorageError::NewerSchema { found: 99, .. })
    ));
}

#[test]
fn undoes_everything_when_a_migration_fails() {
    let dir = TempDir::new("rollback");
    let plain = Connection::open(dir.database()).unwrap();
    // Esta tabela já existe, então a migração para no meio.
    plain.execute_batch("CREATE TABLE topic (id)").unwrap();

    assert!(matches!(
        storage::open(&dir.database()),
        Err(StorageError::Sqlite(_))
    ));

    assert_eq!(count(&plain, "sqlite_schema"), 1);
    assert_eq!(pragma(&plain, "user_version"), "0");
}

#[test]
fn reads_while_another_connection_writes() {
    let dir = TempDir::new("wal");
    let mut writer = storage::open(&dir.database()).unwrap();
    let reader = storage::open(&dir.database()).unwrap();

    let transaction = writer.transaction().unwrap();
    transaction.execute_batch(SAMPLE).unwrap();
    assert_eq!(count(&reader, "article"), 0);
    transaction.commit().unwrap();

    assert_eq!(count(&reader, "article"), 1);
}

#[test]
fn refuses_repeated_or_invalid_rows() {
    let dir = TempDir::new("constraints");
    let connection = storage::open(&dir.database()).unwrap();
    connection.execute_batch(SAMPLE).unwrap();

    for (reason, sql) in [
        (
            "same link",
            "INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
             VALUES (1, 1, 'b', 'https://example.com/a', 'x')",
        ),
        (
            "same item of the source",
            "INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
             VALUES (1, 1, 'a', 'https://example.com/b', 'x')",
        ),
        (
            "unknown source",
            "INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
             VALUES (9, 1, 'c', 'https://example.com/c', 'x')",
        ),
        ("source still in use", "DELETE FROM source"),
        ("unknown origin", "UPDATE source SET origin = 'x'"),
        ("unknown level", "UPDATE source SET notify_level = 'x'"),
        ("broken settings", "UPDATE source SET settings = '{'"),
        ("weight above the limit", "UPDATE topic SET weight = 41"),
        ("text in a date", "UPDATE story SET first_seen_at = 'x'"),
    ] {
        assert!(connection.execute(sql, []).is_err(), "{reason}");
    }
}

#[test]
fn deleting_a_story_removes_what_depends_on_it() {
    let dir = TempDir::new("cascade");
    let connection = storage::open(&dir.database()).unwrap();
    connection.execute_batch(SAMPLE).unwrap();

    connection.execute("DELETE FROM story", []).unwrap();

    for table in ["article", "story_topic", "notification"] {
        assert_eq!(count(&connection, table), 0, "{table}");
    }
    assert_eq!(count(&connection, "source"), 1);
    assert_eq!(count(&connection, "topic"), 1);
}

#[test]
fn common_queries_use_the_indexes() {
    let dir = TempDir::new("indexes");
    let connection = storage::open(&dir.database()).unwrap();

    for (index, sql) in [
        (
            "source_due",
            "SELECT id FROM source WHERE enabled = 1 AND next_fetch_at <= 5",
        ),
        (
            "story_by_date",
            "SELECT * FROM story WHERE (first_seen_at, id) < (5, 5)
             ORDER BY first_seen_at DESC, id DESC LIMIT 50",
        ),
        (
            "article_by_story",
            "SELECT source_id FROM article WHERE story_id = 1",
        ),
        (
            "story_topic_by_topic",
            "SELECT story_id FROM story_topic WHERE topic_id = 1",
        ),
        (
            "notification_by_date",
            "SELECT count(*) FROM notification WHERE shown_at > 5",
        ),
    ] {
        let plan: Vec<String> = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap()
            .query_map([], |row| row.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();

        let plan = plan.join("; ");
        assert!(plan.contains(&format!("INDEX {index} ")), "{plan}");
        assert!(
            plan.starts_with("SEARCH") && !plan.contains("TEMP"),
            "{plan}"
        );
    }
}
