//! Notícias salvas por conta, num banco em memória com duas contas.

use std::path::Path;

use rss_agregator::pipeline::Article;
use rss_agregator::storage::{
    self, GoogleProfile, MAX_SAVED, ReadStory, SavedStory, SourceChoices,
};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 24 * 60 * 60;
const ANA: i64 = 1;
const BIA: i64 = 2;

/// As duas contas seguem a fonte 1 e a 2, que é a mais confiável. A 3 é de outra pessoa.
fn database() -> Connection {
    let mut connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute_batch(
            "INSERT INTO source (name, url, kind, origin, trust) VALUES
                 ('One', 'https://1.example', 'rss', 'catalogo', 10),
                 ('Two', 'https://2.example', 'rss', 'catalogo', 20),
                 ('Private', 'https://3.example', 'rss', 'usuario', 20)",
        )
        .unwrap();
    for id in ["ana", "bia"] {
        let profile = GoogleProfile {
            id: id.into(),
            email: format!("{id}@example.com"),
            name: id.into(),
        };
        storage::sign_in(&mut connection, &profile, id.as_bytes(), NOW, NOW + 60).unwrap();
    }
    connection
}

fn article(id: &str, title: &str) -> Article {
    Article {
        external_id: id.into(),
        canonical_url: format!("https://example.com/{id}"),
        title: title.into(),
        summary: Some(format!("Resumo {id}")),
        author: Some("Autora".into()),
        image_url: None,
        published_at: Some(NOW - 60),
    }
}

/// Grava o artigo e devolve o número da notícia dele.
fn collect(connection: &mut Connection, source_id: i64, article: Article) -> i64 {
    let link = article.canonical_url.clone();
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, source_id, &[article], NOW).unwrap();
    transaction.commit().unwrap();
    connection
        .query_row(
            "SELECT story_id FROM article WHERE source_id = ?1 AND canonical_url = ?2",
            (source_id, link),
            |row| row.get(0),
        )
        .unwrap()
}

fn save(connection: &mut Connection, account: i64, story: i64, now: i64) -> SavedStory {
    storage::save_story(connection, account, story, now).unwrap()
}

fn saved(connection: &Connection, account: i64) -> Vec<ReadStory> {
    storage::saved_stories(connection, account, None).unwrap()
}

fn ids(connection: &Connection, account: i64) -> Vec<i64> {
    let stories = saved(connection, account);
    stories.into_iter().map(|story| story.id).collect()
}

#[test]
fn each_account_has_its_own_list_with_the_latest_first() {
    let mut connection = database();
    let cake = collect(&mut connection, 1, article("a", "Receita de bolo"));
    let claude = collect(&mut connection, 1, article("b", "Claude ganha novidades"));

    assert_eq!(save(&mut connection, ANA, cake, NOW), SavedStory::Done);
    assert_eq!(
        save(&mut connection, ANA, claude, NOW + 1),
        SavedStory::Done
    );
    assert_eq!(save(&mut connection, BIA, cake, NOW), SavedStory::Done);
    // Salvar de novo não repete nem muda a ordem.
    assert_eq!(save(&mut connection, ANA, cake, NOW + 2), SavedStory::Done);
    assert_eq!(ids(&connection, ANA), [claude, cake]);

    assert!(storage::unsave_story(&connection, ANA, cake).unwrap());
    assert!(!storage::unsave_story(&connection, ANA, cake).unwrap());
    assert_eq!(ids(&connection, ANA), [claude]);
    assert_eq!(ids(&connection, BIA), [cake]);
}

#[test]
fn shows_the_same_as_the_story_page() {
    let mut connection = database();
    let title = "Claude aprende a cozinhar bem";
    let with_photo = Article {
        image_url: Some("https://example.com/a.jpg".into()),
        ..article("a", title)
    };
    let story = collect(&mut connection, 1, with_photo);
    assert_eq!(collect(&mut connection, 2, article("b", title)), story);
    save(&mut connection, ANA, story, NOW);

    let filter = storage::StoryFilter::Story(story);
    let page = storage::top_stories(&connection, ANA, filter, 1, NOW).unwrap();

    assert_eq!(page[0].source_id, 2);
    assert!(page[0].topic_id.is_some() && page[0].image_url.is_some());
    assert_eq!(saved(&connection, ANA), page);
    assert_eq!(
        storage::saved_stories(&connection, ANA, Some(story)).unwrap(),
        page
    );
    assert!(
        storage::saved_stories(&connection, ANA, Some(story + 1))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn uses_the_topic_linked_to_the_source() {
    let mut connection = database();
    let story = collect(&mut connection, 1, article("a", "Receita de bolo"));
    save(&mut connection, ANA, story, NOW);
    assert_eq!(saved(&connection, ANA)[0].topic_id, None);

    let choices = SourceChoices {
        name: "Bolos".into(),
        notify_level: "importante".into(),
        hide_shorts: false,
        topic_ids: vec![4],
    };
    storage::change_source(&mut connection, ANA, 1, &choices).unwrap();

    assert_eq!(saved(&connection, ANA)[0].topic_id, Some(4));
}

#[test]
fn stays_after_the_person_leaves_the_source() {
    let mut connection = database();
    let story = collect(&mut connection, 1, article("a", "Receita de bolo"));
    save(&mut connection, ANA, story, NOW);
    assert!(storage::remove_source(&connection, ANA, 1).unwrap());

    assert_eq!(ids(&connection, ANA), [story]);
    let sources = storage::saved_sources(&connection, ANA).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].name, "One");

    // Tirar por engano tem volta, mesmo sem a fonte.
    assert!(storage::unsave_story(&connection, ANA, story).unwrap());
    assert_eq!(save(&mut connection, ANA, story, NOW), SavedStory::Done);
    assert_eq!(ids(&connection, ANA), [story]);
}

#[test]
fn prefers_the_source_the_person_still_follows() {
    let mut connection = database();
    let title = "Claude aprende a cozinhar bem";
    let story = collect(&mut connection, 1, article("a", title));
    collect(&mut connection, 2, article("b", title));
    assert!(storage::remove_source(&connection, ANA, 2).unwrap());

    save(&mut connection, ANA, story, NOW);
    save(&mut connection, BIA, story, NOW);

    assert_eq!(saved(&connection, ANA)[0].source_id, 1);
    assert_eq!(saved(&connection, BIA)[0].source_id, 2);
}

#[test]
fn does_not_save_what_the_account_cannot_see() {
    let mut connection = database();
    let private = collect(&mut connection, 3, article("a", "Receita de bolo"));

    assert_eq!(
        save(&mut connection, ANA, private, NOW),
        SavedStory::Unknown
    );
    assert_eq!(save(&mut connection, ANA, 999, NOW), SavedStory::Unknown);
    assert!(saved(&connection, ANA).is_empty());
}

#[test]
fn does_not_take_the_photo_of_a_private_source() {
    let mut connection = database();
    let title = "Claude aprende a cozinhar bem";
    let story = collect(&mut connection, 1, article("a", title));
    let private = Article {
        image_url: Some("https://example.com/private.jpg".into()),
        ..article("b", title)
    };
    assert_eq!(collect(&mut connection, 3, private), story);
    save(&mut connection, ANA, story, NOW);

    assert_eq!(saved(&connection, ANA)[0].image_url, None);
}

#[test]
fn stops_at_the_limit() {
    let mut connection = database();
    let extra = collect(&mut connection, 1, article("a", "Receita de bolo"));
    connection
        .execute_batch(&format!(
            "WITH RECURSIVE n (i) AS (SELECT 1000 UNION ALL SELECT i + 1 FROM n LIMIT {MAX_SAVED})
             INSERT INTO story (id, title, first_seen_at) SELECT i, 'T' || i, {NOW} FROM n;
             INSERT INTO article (id, source_id, story_id, external_id, canonical_url, title)
             SELECT id, 1, id, id, 'https://example.com/' || id, title FROM story WHERE id >= 1000;
             INSERT INTO account_story
             SELECT {ANA}, id, id, {NOW} FROM story WHERE id >= 1000;"
        ))
        .unwrap();

    assert_eq!(save(&mut connection, ANA, extra, NOW), SavedStory::Full);
    assert_eq!(save(&mut connection, BIA, extra, NOW), SavedStory::Done);
    assert!(storage::unsave_story(&connection, ANA, 1000).unwrap());
    assert_eq!(save(&mut connection, ANA, extra, NOW), SavedStory::Done);
    assert_eq!(saved(&connection, ANA).len(), MAX_SAVED as usize);
}

#[test]
fn cleanup_waits_until_nobody_keeps_the_story() {
    let mut connection = database();
    let kept = collect(&mut connection, 1, article("a", "Receita de bolo"));
    collect(&mut connection, 1, article("b", "Claude ganha novidades"));
    save(&mut connection, ANA, kept, NOW);
    save(&mut connection, BIA, kept, NOW);
    let later = NOW + 30 * DAY;

    assert_eq!(
        storage::delete_old_stories(&mut connection, later).unwrap(),
        1
    );
    storage::unsave_story(&connection, ANA, kept).unwrap();
    assert_eq!(
        storage::delete_old_stories(&mut connection, later).unwrap(),
        0
    );
    assert_eq!(ids(&connection, BIA), [kept]);

    storage::unsave_story(&connection, BIA, kept).unwrap();
    assert_eq!(
        storage::delete_old_stories(&mut connection, later).unwrap(),
        1
    );
}
