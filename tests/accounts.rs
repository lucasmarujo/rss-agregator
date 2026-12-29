//! Contas e sessões do site, num banco em memória.

use std::path::Path;

use rss_agregator::storage::{self, Account, GoogleProfile};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const LATER: i64 = NOW + 60;

fn database() -> Connection {
    storage::open(Path::new(":memory:")).unwrap()
}

fn profile(id: &str, email: &str) -> GoogleProfile {
    GoogleProfile {
        id: id.into(),
        email: email.into(),
        name: "Ana".into(),
    }
}

fn account(connection: &Connection, token: &[u8], now: i64) -> Option<Account> {
    storage::account_of_session(connection, token, now).unwrap()
}

fn count(connection: &Connection, table: &str) -> i64 {
    connection
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn signing_in_again_keeps_the_same_account() {
    let mut connection = database();
    storage::sign_in(
        &mut connection,
        &profile("1", "old@a.com"),
        b"a",
        NOW,
        LATER,
    )
    .unwrap();
    storage::sign_in(
        &mut connection,
        &profile("1", "new@a.com"),
        b"b",
        NOW,
        LATER,
    )
    .unwrap();
    storage::sign_in(
        &mut connection,
        &profile("2", "bia@a.com"),
        b"c",
        NOW,
        LATER,
    )
    .unwrap();

    assert_eq!(count(&connection, "account"), 2);
    let first = account(&connection, b"a", NOW).unwrap();
    assert_eq!(first.email, "new@a.com");
    assert_eq!(account(&connection, b"b", NOW), Some(first));
}

#[test]
fn session_ends_on_time_and_leaves_the_database() {
    let mut connection = database();
    storage::sign_in(&mut connection, &profile("1", "a@a.com"), b"a", NOW, LATER).unwrap();

    assert!(account(&connection, b"a", LATER - 1).is_some());
    assert!(account(&connection, b"a", LATER).is_none());
    assert!(account(&connection, b"x", NOW).is_none());

    let next = LATER + 60;
    storage::sign_in(&mut connection, &profile("1", "a@a.com"), b"b", LATER, next).unwrap();
    assert_eq!(count(&connection, "session"), 1);
}

#[test]
fn signing_out_closes_only_that_session() {
    let mut connection = database();
    for token in [b"a", b"b"] {
        storage::sign_in(&mut connection, &profile("1", "a@a.com"), token, NOW, LATER).unwrap();
    }
    storage::close_session(&connection, b"a").unwrap();

    assert!(account(&connection, b"a", NOW).is_none());
    assert!(account(&connection, b"b", NOW).is_some());
}
