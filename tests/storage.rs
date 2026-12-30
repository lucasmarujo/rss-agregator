//! Banco SQLite de verdade, em arquivo temporário.

use std::fs;
use std::path::PathBuf;

use rss_agregator::feed::{Adapter, Validators};
use rss_agregator::pipeline::{Article, Digest, Section};
use rss_agregator::storage::{self, DueSource, NewSource, PageVisit, StorageError};
use rusqlite::{Connection, OptionalExtension};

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
    INSERT INTO topic (id, name, weight) VALUES (100, 'Rust', 40);
    INSERT INTO topic_keyword VALUES (100, 'rust');
    INSERT INTO story_topic (story_id, topic_id) VALUES (1, 100);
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
    assert_eq!(pragma(&connection, "user_version"), "13");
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
fn starts_with_six_topics_that_do_not_come_back() {
    let dir = TempDir::new("topics");
    let connection = storage::open(&dir.database()).unwrap();
    assert_eq!(count(&connection, "topic"), 6);
    let without_words: i64 = connection
        .query_row(
            "SELECT count(*) FROM topic WHERE id NOT IN (SELECT topic_id FROM topic_keyword)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(without_words, 0);
    connection
        .execute("DELETE FROM topic WHERE name = 'Negócios'", [])
        .unwrap();
    drop(connection);

    let connection = storage::open(&dir.database()).unwrap();

    assert_eq!(count(&connection, "topic"), 5);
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
    assert_eq!(count(&connection, "topic"), 7);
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
            "article_by_link",
            "SELECT story_id FROM article WHERE canonical_url = 'a'",
        ),
        (
            "article_by_source",
            "SELECT id FROM article WHERE source_id = 1
             ORDER BY published_at DESC, id DESC LIMIT 50",
        ),
        (
            "account_source_by_source",
            "SELECT 1 FROM account_source WHERE source_id = 1 AND removed = 0 AND paused = 0",
        ),
        (
            "account_story_by_story",
            "SELECT 1 FROM account_story WHERE story_id = 1",
        ),
        (
            "account_story_by_article",
            "SELECT 1 FROM account_story WHERE article_id = 1",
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

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 24 * 60 * 60;

fn article(id: &str, published_at: Option<i64>) -> Article {
    Article {
        external_id: id.into(),
        canonical_url: format!("https://example.com/{id}"),
        title: format!("Title {id}"),
        summary: Some("Summary".into()),
        author: Some("Ana".into()),
        image_url: Some("https://example.com/a.jpg".into()),
        published_at,
    }
}

/// Banco com duas fontes, de `id` 1 e 2.
fn with_sources(dir: &TempDir) -> Connection {
    let connection = storage::open(&dir.database()).unwrap();
    connection
        .execute_batch(
            "INSERT INTO source (name, url, kind, origin) VALUES
                 ('One', 'https://one.example/feed', 'rss', 'catalogo'),
                 ('Two', 'https://two.example/feed', 'rss', 'usuario')",
        )
        .unwrap();
    connection
}

fn save(connection: &mut Connection, source_id: i64, articles: &[Article]) -> usize {
    let transaction = connection.transaction().unwrap();
    let saved = storage::save_articles(&transaction, source_id, articles, NOW).unwrap();
    transaction.commit().unwrap();
    saved
}

#[test]
fn saves_every_field_of_an_article() {
    let dir = TempDir::new("save");
    let mut connection = with_sources(&dir);

    assert_eq!(save(&mut connection, 1, &[article("a", Some(NOW - 5))]), 1);

    let (saved, story_title, seen) = connection
        .query_row(
            "SELECT external_id, canonical_url, article.title, summary, author, image_url,
                    published_at, story.title, first_seen_at
             FROM article JOIN story ON story.id = story_id",
            [],
            |row| {
                let saved = Article {
                    external_id: row.get(0)?,
                    canonical_url: row.get(1)?,
                    title: row.get(2)?,
                    summary: row.get(3)?,
                    author: row.get(4)?,
                    image_url: row.get(5)?,
                    published_at: row.get(6)?,
                };
                Ok((saved, row.get::<_, String>(7)?, row.get::<_, i64>(8)?))
            },
        )
        .unwrap();
    assert_eq!(saved, article("a", Some(NOW - 5)));
    assert_eq!((story_title.as_str(), seen), ("Title a", NOW));
}

#[test]
fn does_not_save_the_same_article_again() {
    let dir = TempDir::new("repeated");
    let mut connection = with_sources(&dir);
    let first = [article("a", None), article("b", None)];
    assert_eq!(save(&mut connection, 1, &first), 2);

    let same_id = Article {
        canonical_url: "https://example.com/moved".into(),
        ..article("a", None)
    };
    let same_link = Article {
        external_id: "other".into(),
        ..article("b", None)
    };
    let new = article("c", None);

    assert_eq!(save(&mut connection, 1, &first), 0);
    assert_eq!(save(&mut connection, 1, &[same_id]), 0);
    assert_eq!(
        save(&mut connection, 1, std::slice::from_ref(&same_link)),
        0
    );
    // Outra fonte com o mesmo link entra na mesma notícia: alguém pode seguir só ela.
    assert_eq!(save(&mut connection, 2, &[same_link]), 1);
    assert_eq!(save(&mut connection, 1, &[new.clone(), new]), 1);
    // Nenhuma notícia fica sem artigo.
    assert_eq!(count(&connection, "article"), 4);
    assert_eq!(count(&connection, "story"), 3);
}

#[test]
fn two_sources_can_use_the_same_id() {
    let dir = TempDir::new("same-id");
    let mut connection = with_sources(&dir);
    let other = Article {
        canonical_url: "https://two.example/1".into(),
        ..article("1", None)
    };

    assert_eq!(save(&mut connection, 1, &[article("1", None)]), 1);
    assert_eq!(save(&mut connection, 2, &[other]), 1);
}

#[test]
fn skips_old_articles_and_leaves_the_newest_on_top() {
    let dir = TempDir::new("dates");
    let mut connection = with_sources(&dir);
    let articles = [
        article("newest", Some(NOW - DAY)),
        article("recent", Some(NOW - 29 * DAY)),
        article("old", Some(NOW - 31 * DAY)),
    ];

    assert_eq!(save(&mut connection, 1, &articles), 2);

    let top: String = connection
        .query_row(
            "SELECT title FROM story ORDER BY first_seen_at DESC, id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(top, "Title newest");
}

fn titles(connection: &Connection) -> Vec<String> {
    connection
        .prepare("SELECT title FROM story ORDER BY title")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn deletes_stories_after_thirty_days_except_the_saved_ones() {
    let dir = TempDir::new("cleanup");
    let mut connection = with_sources(&dir);
    let articles = ["new", "opened", "saved"].map(|id| article(id, Some(NOW - DAY)));
    save(&mut connection, 1, &articles);
    connection
        .execute_batch(
            "UPDATE story SET state = 'aberta' WHERE title = 'Title opened';
             UPDATE story SET state = 'salva' WHERE title = 'Title saved'",
        )
        .unwrap();

    let limit = NOW + 30 * DAY;
    assert_eq!(
        storage::delete_old_stories(&mut connection, limit - 1).unwrap(),
        0
    );
    assert_eq!(
        storage::delete_old_stories(&mut connection, limit).unwrap(),
        2
    );

    assert_eq!(titles(&connection), ["Title saved"]);
    assert_eq!(count(&connection, "article"), 1);
    // A data já impede que elas voltem.
    assert_eq!(count(&connection, "expired_link"), 0);
}

#[test]
fn keeps_filtered_articles_apart_for_thirty_days() {
    let dir = TempDir::new("filtered");
    let mut connection = with_sources(&dir);
    for now in [NOW, NOW + DAY] {
        let transaction = connection.transaction().unwrap();
        storage::save_filtered(&transaction, 1, &[article("a", None)], now).unwrap();
        transaction.commit().unwrap();
    }
    assert_eq!(count(&connection, "filtered_article"), 1);
    assert_eq!(count(&connection, "story"), 0);
    // Outra fonte, sem filtro, ainda pode trazer o mesmo link.
    assert_eq!(save(&mut connection, 2, &[article("a", None)]), 1);

    let limit = NOW + 30 * DAY;
    storage::delete_old_stories(&mut connection, limit - 1).unwrap();
    assert_eq!(count(&connection, "filtered_article"), 1);
    storage::delete_old_stories(&mut connection, limit).unwrap();
    assert_eq!(count(&connection, "filtered_article"), 0);
}

#[test]
fn a_deleted_story_does_not_come_back() {
    let dir = TempDir::new("comes-back");
    let mut connection = with_sources(&dir);
    // A segunda veio com data no futuro, que a limpeza dos itens troca por agora.
    let at = |now| [article("undated", None), article("future", Some(now))];
    save(&mut connection, 1, &at(NOW));
    let later = NOW + 30 * DAY;
    assert_eq!(
        storage::delete_old_stories(&mut connection, later).unwrap(),
        2
    );

    let transaction = connection.transaction().unwrap();
    let mut feed = at(later).to_vec();
    feed.push(article("new", None));
    let saved = storage::save_articles(&transaction, 1, &feed, later).unwrap();
    transaction.commit().unwrap();

    assert_eq!(saved, 1);
    assert_eq!(titles(&connection), ["Title new"]);
}

#[test]
fn updates_an_old_database_without_losing_data() {
    let dir = TempDir::new("update");
    let old = Connection::open(dir.database()).unwrap();
    old.execute_batch(include_str!("../src/storage/migrations/001_initial.sql"))
        .unwrap();
    old.execute_batch(SAMPLE).unwrap();
    old.execute_batch(
        "INSERT INTO source (id, name, url, kind, origin, settings) VALUES
             (2, 'Simon Willison', 'https://simonwillison.net/atom/everything/', 'rss',
              'catalogo', '{\"version\":1,\"fetch_interval\":3600}'),
             (3, 'OpenAI', 'https://openai.com/news/rss.xml', 'rss', 'catalogo', '{}')",
    )
    .unwrap();
    old.pragma_update(None, "user_version", 1).unwrap();
    drop(old);

    let connection = storage::open(&dir.database()).unwrap();

    assert_eq!(count(&connection, "article"), 1);
    // O blog misto ganha o filtro, sem perder o que já estava configurado.
    let rules: Vec<_> = storage::due_sources(&connection, NOW)
        .unwrap()
        .into_iter()
        .map(|source| (source.id, source.only_ai, source.fetch_interval))
        .collect();
    assert_eq!(
        rules,
        [(1, false, None), (2, true, Some(3600)), (3, false, None)]
    );
    // Só a fonte oficial ganha confiança.
    let trusted: Vec<i64> = connection
        .prepare("SELECT id FROM source WHERE trust = 20")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(trusted, [3]);
    storage::mark_failed(&connection, 1, "erro", NOW, NOW).unwrap();
}

#[test]
fn lists_only_enabled_sources_that_are_due() {
    let dir = TempDir::new("due");
    let connection = storage::open(&dir.database()).unwrap();
    connection
        .execute_batch(&format!(
            "INSERT INTO source (id, name, url, kind, origin, enabled, next_fetch_at) VALUES
                 (1, 'now', 'https://1.example', 'rss', 'usuario', 1, {NOW}),
                 (2, 'later', 'https://2.example', 'rss', 'usuario', 1, {NOW} + 1),
                 (3, 'off', 'https://3.example', 'rss', 'usuario', 0, 0),
                 (4, 'no reader yet', 'https://4.example', 'x', 'usuario', 1, 0),
                 (5, 'new', 'https://5.example', 'rss', 'usuario', 1, 0)"
        ))
        .unwrap();

    let ids: Vec<_> = storage::due_sources(&connection, NOW)
        .unwrap()
        .into_iter()
        .map(|source| source.id)
        .collect();

    assert_eq!(ids, [5, 1]);
}

#[test]
fn a_new_source_is_ready_to_fetch() {
    let dir = TempDir::new("add-source");
    let connection = storage::open(&dir.database()).unwrap();
    for adapter in [Adapter::Rss, Adapter::HackerNews, Adapter::YouTube] {
        let source = NewSource {
            name: "Channel".into(),
            url: format!("https://example.com/{adapter:?}"),
            adapter,
            external_ref: Some("UC1".into()),
        };

        assert!(storage::add_source(&connection, &source).unwrap());
        assert!(!storage::add_source(&connection, &source).unwrap());
    }

    let due = storage::due_sources(&connection, 0).unwrap();
    let adapters: Vec<_> = due.iter().map(|source| source.adapter).collect();
    assert_eq!(
        adapters,
        [Adapter::Rss, Adapter::HackerNews, Adapter::YouTube]
    );
    let saved: (String, String, String) = connection
        .query_row(
            "SELECT name, origin, external_ref FROM source WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(saved, ("Channel".into(), "usuario".into(), "UC1".into()));
}

#[test]
fn returns_what_the_last_fetch_saved() {
    let dir = TempDir::new("fetched");
    let connection = with_sources(&dir);
    let validators = Validators {
        etag: Some("\"v1\"".into()),
        last_modified: Some("Mon, 21 Dec 2026 18:12:39 GMT".into()),
    };

    assert!(storage::mark_fetched(&connection, 1, &validators, "hash", NOW, NOW).unwrap());
    storage::mark_failed(&connection, 1, "erro", NOW, NOW).unwrap();
    storage::mark_unchanged(&connection, 2, NOW + 1).unwrap();

    assert_eq!(
        storage::due_sources(&connection, NOW).unwrap(),
        [DueSource {
            id: 1,
            url: "https://one.example/feed".into(),
            adapter: Adapter::Rss,
            validators: validators.clone(),
            content_hash: Some("hash".into()),
            failure_count: 1,
            fetch_interval: None,
            link_host: None,
            hide_shorts: false,
            only_ai: false,
        }]
    );
    assert!(!storage::mark_fetched(&connection, 9, &validators, "hash", NOW, NOW).unwrap());
}

/// Banco como estava antes da migração `version + 1`.
fn at_version(dir: &TempDir, version: usize) -> Connection {
    let migrations = [
        include_str!("../src/storage/migrations/001_initial.sql"),
        include_str!("../src/storage/migrations/002_source_error.sql"),
        include_str!("../src/storage/migrations/003_expired_link.sql"),
        include_str!("../src/storage/migrations/004_initial_topics.sql"),
        include_str!("../src/storage/migrations/005_filtered_article.sql"),
        include_str!("../src/storage/migrations/006_first_fetch.sql"),
        include_str!("../src/storage/migrations/007_card_weights.sql"),
        include_str!("../src/storage/migrations/008_preference.sql"),
        include_str!("../src/storage/migrations/009_account.sql"),
        include_str!("../src/storage/migrations/010_account_choices.sql"),
        include_str!("../src/storage/migrations/011_account_story.sql"),
    ];
    let connection = Connection::open(dir.database()).unwrap();
    for sql in &migrations[..version] {
        connection.execute_batch(sql).unwrap();
    }
    connection
        .pragma_update(None, "user_version", version as u32)
        .unwrap();
    connection
}

#[test]
fn accounts_that_already_exist_keep_what_they_saw() {
    let dir = TempDir::new("old-accounts");
    let old = at_version(&dir, 9);
    old.execute_batch(
        "INSERT INTO source (id, name, url, kind, origin, enabled) VALUES
             (1, 'Ready', 'https://1.example', 'rss', 'catalogo', 1),
             (2, 'Off', 'https://2.example', 'rss', 'catalogo', 0),
             (3, 'Private', 'https://3.example', 'rss', 'usuario', 1);
         INSERT INTO account VALUES (7, '42', 'ana@example.com', 'Ana', 5);
         INSERT INTO session VALUES (x'01', 7, 9);
         INSERT INTO story (id, title, first_seen_at) VALUES (1, 'A', 5), (2, 'B', 5);
         INSERT INTO article (source_id, story_id, external_id, canonical_url, title, image_url)
         VALUES (1, 1, 'a', 'https://example.com/a', 'A', 'https://avatars.githubusercontent.com/u/1'),
                (1, 2, 'b', 'https://example.com/b', 'B', 'https://example.com/b.jpg');
         INSERT INTO story_topic (story_id, topic_id, in_title) VALUES (1, 2, 0);
         INSERT INTO notification (story_id, shown_at) VALUES (1, 5);",
    )
    .unwrap();
    drop(old);

    let connection = storage::open(&dir.database()).unwrap();

    let sources = storage::followed_sources(&connection, 7).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].name, "Ready");
    let topics = storage::followed_topics(&connection, 7).unwrap();
    assert_eq!(topics.len(), 6);
    assert_eq!(topics[0].weight, 35);
    assert!(topics.iter().all(|topic| !topic.keywords.is_empty()));
    for (table, rows) in [
        ("session", 1),
        ("story", 2),
        ("article", 2),
        ("story_topic", 1),
        ("notification", 1),
    ] {
        assert_eq!(count(&connection, table), rows, "{table}");
    }
    // O rosto de quem publicou sai, e a foto de verdade fica.
    let images: Vec<Option<String>> = connection
        .prepare("SELECT image_url FROM article ORDER BY id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(images, [None, Some("https://example.com/b.jpg".into())]);
    let broken: Option<String> = connection
        .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
        .optional()
        .unwrap();
    assert_eq!(broken, None);
}

/// Números dos artigos em que ainda falta algo, na ordem em que serão abertos.
fn incomplete(connection: &Connection) -> Vec<i64> {
    let articles = storage::incomplete_articles(connection, 10).unwrap();
    articles.into_iter().map(|article| article.id).collect()
}

#[test]
fn looks_again_for_the_summaries_it_did_not_look_for_before() {
    let dir = TempDir::new("old-summaries");
    let old = at_version(&dir, 11);
    old.execute_batch(
        "INSERT INTO source (id, name, url, kind, origin) VALUES
             (1, 'One', 'https://1.example', 'rss', 'catalogo');
         INSERT INTO story (id, title, first_seen_at) VALUES (1, 'A', 5);
         INSERT INTO article (id, source_id, story_id, external_id, canonical_url, title, summary, image_url, image_tries)
         VALUES (1, 1, 1, 'a', 'https://example.com/a', 'A', NULL, NULL, 3),
                (2, 1, 1, 'b', 'https://example.com/b', 'B', 'https://example.com/other...', 'https://example.com/b.jpg', 1),
                (3, 1, 1, 'c', 'https://example.com/c', 'C', 'https://example.com is down', NULL, 3);",
    )
    .unwrap();
    drop(old);

    let connection = storage::open(&dir.database()).unwrap();

    let summary = |id: i64| -> Option<String> {
        connection
            .query_row("SELECT summary FROM article WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap()
    };
    assert_eq!([1, 2].map(summary), [None, None]);
    assert_eq!(summary(3).as_deref(), Some("https://example.com is down"));
    // O resumo organizado ainda falta em todos, então as três páginas são abertas de novo.
    let mut waiting = incomplete(&connection);
    waiting.sort_unstable();
    assert_eq!(waiting, [1, 2, 3]);
}

#[test]
fn gives_up_on_a_page_after_three_failures() {
    let dir = TempDir::new("pages");
    let mut connection = with_sources(&dir);
    let without_image = |id, published_at| Article {
        image_url: None,
        published_at: Some(published_at),
        ..article(id, None)
    };
    let without_summary = Article {
        summary: None,
        published_at: Some(NOW - 20),
        ..article("d", None)
    };
    save(
        &mut connection,
        1,
        &[
            without_image("b", NOW - 9),
            without_image("a", NOW - 5),
            article("c", None),
            without_summary,
        ],
    );
    // O artigo 4 tem tudo do feed, mas a página dele ainda não foi lida.
    assert_eq!(incomplete(&connection), [3, 2, 1, 4]);

    storage::save_page(&connection, 3, &PageVisit::Failed).unwrap();
    assert_eq!(
        incomplete(&connection),
        [2, 1, 4, 3],
        "quem falhou espera a vez"
    );
    let nothing = PageVisit::Opened {
        image: None,
        summary: None,
        digest: None,
    };
    for id in [1, 2, 4] {
        storage::save_page(&connection, id, &nothing).unwrap();
    }
    for _ in 0..2 {
        assert_eq!(incomplete(&connection), [3]);
        storage::save_page(&connection, 3, &PageVisit::Failed).unwrap();
    }
    assert!(incomplete(&connection).is_empty());
}

#[test]
fn completes_an_article_without_changing_what_the_feed_sent() {
    let dir = TempDir::new("complete");
    let mut connection = with_sources(&dir);
    let digest = Digest {
        sections: vec![(Section::Main, vec!["One point".into()])],
        partial: true,
    };
    let page = PageVisit::Opened {
        image: Some("https://example.com/page.jpg".into()),
        summary: Some("From the page".into()),
        digest: Some(digest.clone()),
    };
    let read = |connection: &Connection, id: i64| -> (Option<String>, Option<String>) {
        connection
            .query_row(
                "SELECT image_url, summary FROM article WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap()
    };
    let bare = |id| Article {
        image_url: None,
        summary: None,
        ..article(id, Some(NOW))
    };
    save(&mut connection, 1, &[bare("a")]);
    save(
        &mut connection,
        1,
        &[Article {
            image_url: None,
            ..article("b", Some(NOW))
        }],
    );
    for id in [1, 2] {
        storage::save_page(&connection, id, &page).unwrap();
    }
    let image = Some("https://example.com/page.jpg".to_owned());
    assert_eq!(
        read(&connection, 1),
        (image.clone(), Some("From the page".into()))
    );
    assert_eq!(read(&connection, 2), (image, Some("Summary".into())));
    let digest_of = |link| storage::article_digest(&connection, link).unwrap();
    assert_eq!(digest_of("https://example.com/a"), Some(digest));
    assert_eq!(digest_of("https://example.com/unknown"), None);

    // Nesta fonte a foto da página não serve, mas o resumo serve.
    connection
        .execute("UPDATE source SET settings = '{\"page_image\":false}'", [])
        .unwrap();
    save(
        &mut connection,
        1,
        &[
            bare("c"),
            Article {
                image_url: None,
                ..article("d", Some(NOW))
            },
        ],
    );
    storage::save_page(&connection, 3, &page).unwrap();
    assert_eq!(read(&connection, 3), (None, Some("From the page".into())));
}

#[test]
fn does_not_look_for_text_in_a_video() {
    let dir = TempDir::new("video-pages");
    let mut connection = with_sources(&dir);
    connection
        .execute("UPDATE source SET kind = 'youtube'", [])
        .unwrap();
    let without_image = Article {
        image_url: None,
        ..article("b", Some(NOW))
    };
    save(&mut connection, 1, &[article("a", Some(NOW))]);
    save(&mut connection, 1, &[without_image]);
    assert_eq!(incomplete(&connection), [2]);
}

#[test]
fn stops_fetching_what_nobody_follows() {
    let dir = TempDir::new("nobody");
    let mut connection = with_sources(&dir);
    let account = storage::local_account(&mut connection, NOW).unwrap();
    let due = |connection: &Connection| -> Vec<i64> {
        let sources = storage::due_sources(connection, NOW).unwrap();
        sources.into_iter().map(|source| source.id).collect()
    };
    assert_eq!(due(&connection), [1, 2]);

    storage::pause_source(&connection, account, 2, true).unwrap();
    assert_eq!(due(&connection), [1]);
    storage::pause_source(&connection, account, 2, false).unwrap();
    storage::remove_source(&connection, account, 1).unwrap();
    storage::remove_source(&connection, account, 2).unwrap();
    assert_eq!(
        due(&connection),
        [1],
        "a fonte pronta continua para as outras contas"
    );
}
