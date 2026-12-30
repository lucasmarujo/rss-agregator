//! Coleta completa, do servidor falso até o banco em memória.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::*;
use crate::feed::Adapter;
use crate::feed::fake_site::{block_on, reply, serve};
use crate::notify::QuietHours;

const NOW: i64 = 1_800_000_000;

fn database() -> Connection {
    storage::open(Path::new(":memory:")).unwrap()
}

fn add_source(connection: &Connection, url: &str) {
    connection
        .execute(
            "INSERT INTO source (name, url, kind, origin) VALUES ('x', ?1, 'rss', 'usuario')",
            [url],
        )
        .unwrap();
}

fn feed(links: &[&str]) -> Vec<u8> {
    let items: String = links
        .iter()
        .map(|link| format!("<item><title>News {link}</title><link>/{link}</link></item>"))
        .collect();
    format!("<rss version=\"2.0\"><channel><title>t</title>{items}</channel></rss>").into_bytes()
}

fn collect_at(connection: &mut Connection, now: i64) -> Report {
    with_cell(connection, |cell| {
        block_on(run_due(&Fetcher::for_tests(), cell, now)).unwrap()
    })
}

/// Empresta o banco no formato que a coleta usa e depois devolve.
fn with_cell<T>(connection: &mut Connection, use_it: impl FnOnce(&RefCell<Connection>) -> T) -> T {
    let cell = RefCell::new(std::mem::replace(connection, database()));
    let result = use_it(&cell);
    *connection = cell.into_inner();
    result
}

fn report(sources: usize, failures: usize, new_articles: usize) -> Report {
    Report {
        sources,
        failures,
        new_articles,
    }
}

/// Lê uma coluna da fonte de número 1.
fn field<T: rusqlite::types::FromSql>(connection: &Connection, column: &str) -> T {
    let sql = format!("SELECT {column} FROM source WHERE id = 1");
    connection.query_row(&sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn collects_from_the_site_to_the_database() {
    let mut connection = database();
    let url = serve(|_, _| reply("200 OK", "ETag: \"v1\"\r\n", &feed(&["a", "b"])));
    add_source(&connection, url.as_str());

    assert_eq!(collect_at(&mut connection, NOW), report(1, 0, 2));

    let link: String = connection
        .query_row("SELECT canonical_url FROM article LIMIT 1", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(link, url.join("/a").unwrap().as_str());
    assert_eq!(field::<String>(&connection, "etag"), "\"v1\"");
    let next: i64 = field(&connection, "next_fetch_at");
    assert!((NOW + 15 * MINUTE..=NOW + 18 * MINUTE).contains(&next));
    // Ainda não chegou a hora de buscar de novo.
    assert_eq!(collect_at(&mut connection, NOW + 60), report(0, 0, 0));
}

#[test]
fn reads_each_source_with_its_own_adapter() {
    let mut connection = database();
    let url = serve(|path, _| match path {
        "/rss" => reply("200 OK", "", &feed(&["a"])),
        _ => reply(
            "200 OK",
            "",
            br#"{"hits":[{"objectID":"1","title":"Ask HN: a question"}]}"#,
        ),
    });
    add_source(&connection, url.join("/rss").unwrap().as_str());
    add_source(&connection, url.join("/search").unwrap().as_str());
    connection
        .execute("UPDATE source SET kind = 'hackernews' WHERE id = 2", [])
        .unwrap();

    assert_eq!(collect_at(&mut connection, NOW), report(2, 0, 2));
}

#[test]
fn stops_early_when_nothing_changed() {
    let mut connection = database();
    let url = serve(|_, request| {
        if request.contains("if-none-match: \"v1\"") {
            reply("304 Not Modified", "", b"")
        } else {
            reply("200 OK", "ETag: \"v1\"\r\n", &feed(&["a"]))
        }
    });
    add_source(&connection, url.as_str());

    assert_eq!(collect_at(&mut connection, NOW), report(1, 0, 1));
    assert_eq!(collect_at(&mut connection, NOW + HOUR), report(1, 0, 0));
    assert_eq!(field::<String>(&connection, "etag"), "\"v1\"");
    assert!(field::<i64>(&connection, "next_fetch_at") > NOW + HOUR);
}

#[test]
fn does_not_read_again_a_feed_with_the_same_content() {
    let mut connection = database();
    let url = serve(|_, _| reply("200 OK", "", &feed(&["a"])));
    add_source(&connection, url.as_str());
    collect_at(&mut connection, NOW);
    // Se o feed fosse lido de novo, a notícia apagada voltaria.
    connection.execute("DELETE FROM story", []).unwrap();

    assert_eq!(collect_at(&mut connection, NOW + HOUR), report(1, 0, 0));
}

#[test]
fn a_broken_source_does_not_stop_the_others() {
    let mut connection = database();
    let broken = serve(|path, _| match path {
        "/status" => reply("500 Internal Server Error", "", b""),
        _ => reply("200 OK", "ETag: \"bad\"\r\n", b"<html></html>"),
    });
    let good = serve(|_, _| reply("200 OK", "", &feed(&["a"])));
    add_source(&connection, broken.join("/page").unwrap().as_str());
    add_source(&connection, broken.join("/status").unwrap().as_str());
    add_source(&connection, "not a link");
    add_source(&connection, good.as_str());

    assert_eq!(collect_at(&mut connection, NOW), report(4, 3, 1));

    assert_eq!(
        field::<String>(&connection, "last_error"),
        "o conteúdo não é um feed válido"
    );
    // Guardar o ETag de uma página errada faria o site responder "nada mudou" para sempre.
    assert_eq!(field::<Option<String>>(&connection, "etag"), None);
}

#[test]
fn counts_failures_and_forgets_them_after_a_success() {
    let mut connection = database();
    let calls = AtomicUsize::new(0);
    let url = serve(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => reply("500 Internal Server Error", "", b""),
        1 => reply("429 Too Many Requests", "Retry-After: 36000\r\n", b""),
        _ => reply("200 OK", "", &feed(&["a"])),
    });
    add_source(&connection, url.as_str());

    collect_at(&mut connection, NOW);
    assert_eq!(field::<i64>(&connection, "failure_count"), 1);

    let second = NOW + HOUR;
    collect_at(&mut connection, second);
    assert_eq!(field::<i64>(&connection, "failure_count"), 2);
    assert_eq!(field::<i64>(&connection, "failing_since"), NOW);
    assert_eq!(field::<i64>(&connection, "next_fetch_at"), second + 36000);

    collect_at(&mut connection, second + 36000);
    assert_eq!(field::<i64>(&connection, "failure_count"), 0);
    assert_eq!(field::<Option<i64>>(&connection, "failing_since"), None);
    assert_eq!(field::<Option<String>>(&connection, "last_error"), None);
}

#[test]
fn never_fetches_more_than_four_at_the_same_time() {
    let mut connection = database();
    let active = AtomicUsize::new(0);
    let peak = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&peak);
    let url = serve(move |_, _| {
        seen.fetch_max(active.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(100));
        active.fetch_sub(1, Ordering::SeqCst);
        reply("200 OK", "", &feed(&[]))
    });
    for number in 0..10 {
        add_source(
            &connection,
            url.join(&format!("/{number}")).unwrap().as_str(),
        );
    }

    assert_eq!(collect_at(&mut connection, NOW), report(10, 0, 0));
    assert!((2..=4).contains(&peak.load(Ordering::SeqCst)));
}

#[test]
fn only_what_comes_after_the_first_fetch_can_become_a_card() {
    let always_on = QuietHours { from: 0, to: 0 };
    let mut connection = database();
    let calls = AtomicUsize::new(0);
    let url = serve(move |_, _| match calls.fetch_add(1, Ordering::SeqCst) {
        0 => reply("200 OK", "", &feed(&["old"])),
        _ => reply("200 OK", "", &feed(&["new", "old"])),
    });
    add_source(&connection, url.as_str());
    connection
        .execute("UPDATE source SET notify_level = 'tudo'", [])
        .unwrap();
    let account = storage::local_account(&mut connection, NOW).unwrap();

    collect_at(&mut connection, NOW);
    assert_eq!(
        storage::next_card(&connection, account, NOW, always_on).unwrap(),
        None
    );

    collect_at(&mut connection, NOW + HOUR);
    assert_eq!(field::<i64>(&connection, "first_fetch_at"), NOW);
    let card = storage::next_card(&connection, account, NOW + HOUR, always_on)
        .unwrap()
        .unwrap();
    assert_eq!(card.story.title, "News new");
}

#[test]
fn leaves_the_database_free_during_a_fetch() {
    let connection = Rc::new(RefCell::new(database()));
    let url = serve(|_, _| {
        thread::sleep(Duration::from_millis(300));
        reply("200 OK", "", &feed(&["a"]))
    });
    add_source(&connection.borrow(), url.as_str());
    let fetcher = Fetcher::for_tests();
    let tasks = tokio::task::LocalSet::new();
    let shared = Rc::clone(&connection);
    let other_task = tasks.spawn_local(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        // Ainda sem artigo: a busca não terminou.
        let connection = shared.try_borrow_mut().unwrap();
        let sql = "SELECT count(*) FROM article";
        connection
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap()
    });

    let result = block_on(tasks.run_until(async {
        let result = run_due(&fetcher, &connection, NOW).await.unwrap();
        (result, other_task.await.unwrap())
    }));

    assert_eq!(result, (report(1, 0, 1), 0));
}

#[test]
fn ignores_a_source_deleted_during_the_fetch() {
    let mut connection = database();
    let collected = Collected::Changed {
        articles: Vec::new(),
        filtered: Vec::new(),
        validators: Validators::default(),
        content_hash: "x".into(),
    };

    let deleted = DueSource {
        id: 9,
        url: "https://example.com/feed".into(),
        adapter: Adapter::Rss,
        validators: Validators::default(),
        content_hash: None,
        failure_count: 0,
        fetch_interval: None,
        link_host: None,
        hide_shorts: false,
        only_ai: false,
    };

    assert_eq!(save(&mut connection, &deleted, &collected, NOW).unwrap(), 0);
}

#[test]
fn run_cleans_and_collects_without_waiting_for_the_first_tick() {
    let mut connection = database();
    let url = serve(|_, _| reply("200 OK", "", &feed(&["a"])));
    add_source(&connection, url.as_str());
    connection
        .execute(
            "INSERT INTO story (title, first_seen_at) VALUES ('Old', 0)",
            [],
        )
        .unwrap();

    let fetcher = Fetcher::for_tests();
    let mut rounds = 0;
    let ended = with_cell(&mut connection, |cell| {
        block_on(async {
            let round = |_: &mut Connection, _| rounds += 1;
            tokio::time::timeout(Duration::from_secs(1), run(&fetcher, cell, round)).await
        })
    });

    assert!(ended.is_err());
    assert_eq!(rounds, 1);
    assert_eq!(field::<i64>(&connection, "failure_count"), 0);
    assert!(field::<i64>(&connection, "next_fetch_at") > 0);
    let titles: String = connection
        .query_row("SELECT group_concat(title) FROM story", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(titles, "News a");
}

#[test]
fn follows_the_rules_of_each_source() {
    let mut connection = database();
    let url = serve(|_, _| {
        reply(
            "200 OK",
            "",
            &feed(&["/news.example/a", "/www.news.example/b", "/other.example/c"]),
        )
    });
    add_source(&connection, url.as_str());
    let settings = r#"{"version":1,"fetch_interval":86400,"link_host":"news.example"}"#;
    connection
        .execute("UPDATE source SET settings = ?1", [settings])
        .unwrap();

    assert_eq!(collect_at(&mut connection, NOW), report(1, 0, 2));

    let next: i64 = field(&connection, "next_fetch_at");
    assert!((NOW + DAY..=NOW + DAY + MAX_JITTER).contains(&next));
}

#[test]
fn hides_shorts_only_when_the_source_asks() {
    let videos = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Channel</title>
        <entry><id>1</id><title>Video</title>
            <link rel="alternate" href="https://www.youtube.com/watch?v=1"/></entry>
        <entry><id>2</id><title>Short</title>
            <link rel="alternate" href="https://www.youtube.com/shorts/2"/></entry>
    </feed>"#;
    for (settings, expected) in [
        (r#"{"version":1}"#, 2),
        (r#"{"version":1,"hide_shorts":false}"#, 2),
        (r#"{"version":1,"hide_shorts":true}"#, 1),
    ] {
        let mut connection = database();
        let url = serve(|_, _| reply("200 OK", "", videos));
        add_source(&connection, url.as_str());
        connection
            .execute(
                "UPDATE source SET kind = 'youtube', settings = ?1",
                [settings],
            )
            .unwrap();

        assert_eq!(
            collect_at(&mut connection, NOW),
            report(1, 0, expected),
            "{settings}"
        );
    }
}

#[test]
fn keeps_other_subjects_out_only_when_the_source_asks() {
    let items = br#"<rss version="2.0"><channel><title>Blog</title>
        <item><title>New LLM plugin</title><link>/a</link></item>
        <item><title>Christmas carols</title><link>/b</link>
            <description>Drawn by Claude</description></item>
        <item><title>Faster SQL</title><link>/c</link></item></channel></rss>"#;
    for (settings, saved, expected) in [
        (r#"{"version":1}"#, 3, None),
        (r#"{"version":1,"only_ai":false}"#, 3, None),
        (r#"{"version":1,"only_ai":true}"#, 2, Some("Faster SQL")),
    ] {
        let mut connection = database();
        let url = serve(|_, _| reply("200 OK", "", items));
        add_source(&connection, url.as_str());
        connection
            .execute("UPDATE source SET settings = ?1", [settings])
            .unwrap();

        assert_eq!(collect_at(&mut connection, NOW), report(1, 0, saved));

        let filtered: Option<String> = connection
            .query_row(
                "SELECT group_concat(title) FROM filtered_article",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(filtered.as_deref(), expected, "{settings}");
    }
}

#[test]
fn recognizes_links_of_the_allowed_site() {
    let allowed = |link| points_to(link, "anthropic.com");

    assert!(allowed("https://anthropic.com/news/a"));
    assert!(allowed("https://www.anthropic.com/news/a"));
    for link in [
        "https://notanthropic.com/a",
        "https://anthropic.com.evil.example/a",
        "https://anthropic.com@evil.example/a",
        "https://evil.example/anthropic.com",
    ] {
        assert!(!allowed(link), "{link}");
    }
}

#[test]
fn never_fetches_more_often_than_the_normal_interval() {
    assert_eq!(success_delay(None, 0), INTERVAL);
    assert_eq!(success_delay(Some(-5), 0), INTERVAL);
    assert_eq!(success_delay(Some(DAY), 0), DAY);
}

#[test]
fn waits_longer_after_each_failure() {
    let minutes = |failures| failure_delay(failures, None, 0) / MINUTE;

    assert_eq!([0, 1, 2, 3, 4].map(minutes), [15, 30, 60, 120, 240]);
    assert_eq!([5, 50, u32::MAX].map(minutes), [360; 3]);
    assert!(failure_delay(5, None, u64::MAX) <= MAX_BACKOFF);
}

#[test]
fn respects_the_wait_the_site_asks_for() {
    let wait = |seconds| failure_delay(0, Some(Duration::from_secs(seconds)), 0);

    assert_eq!(wait(1), INTERVAL);
    assert_eq!(wait(7200), 7200);
    assert_eq!(wait(u64::MAX), DAY);
}

#[test]
fn finds_what_the_feed_did_not_send() {
    let mut connection = database();
    let url = serve(|path, _| {
        match path {
        "/feed" => reply("200 OK", "", &feed(&["photo", "plain", "broken"])),
        "/photo" => reply(
            "200 OK",
            "",
            format!(r#"<html><meta property="og:image" content="/big.jpg"><meta name="description" content="What the page says."><main>{}</main></html>"#,
                (0..12).map(|day| format!("<p>On day {day} the team of the project fixed another serious problem.</p>")).collect::<String>())
            .as_bytes(),
        ),
        "/plain" => reply("200 OK", "", b"<html></html>"),
        _ => reply("503 Service Unavailable", "", b""),
    }
    });
    add_source(&connection, url.as_str());
    collect_at(&mut connection, NOW);

    let found = with_cell(&mut connection, |cell| {
        block_on(complete_articles(&Fetcher::for_tests(), cell)).unwrap()
    });

    let expected = Found {
        images: 1,
        summaries: 1,
        digests: 1,
    };
    assert_eq!(found, expected);
    let (image, summary): (String, String) = connection
        .query_row(
            "SELECT image_url, summary FROM article WHERE image_url IS NOT NULL",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(summary, "What the page says.");
    let link: String = connection
        .query_row(
            "SELECT canonical_url FROM article WHERE digest IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(link.ends_with("/photo"));
    let digest = storage::article_digest(&connection, &link).unwrap();
    assert!(!digest.unwrap().sections.is_empty());
    assert_eq!(image, url.join("/big.jpg").unwrap().as_str());
    // Só a página que falhou merece outra tentativa.
    let waiting = storage::incomplete_articles(&connection, 10).unwrap();
    assert_eq!(waiting.len(), 1);
    assert!(waiting[0].link.ends_with("/broken"));
}
