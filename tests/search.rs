//! Busca nas notícias guardadas, num banco em memória com duas contas.

use std::path::Path;

use rss_agregator::pipeline::{Article, SearchTerms};
use rss_agregator::storage::{self, GoogleProfile, ReadStory, Search, SourceChoices};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 60 * 60;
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

/// Grava um artigo publicado há `hours` horas.
fn collect(connection: &mut Connection, source_id: i64, link: &str, title: &str, hours: i64) {
    let article = Article {
        external_id: link.into(),
        canonical_url: format!("https://example.com/{link}"),
        title: title.into(),
        summary: Some(format!("Resumo {link}")),
        author: Some("Zoé".into()),
        image_url: None,
        published_at: Some(NOW - hours * HOUR),
    };
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, source_id, &[article], NOW).unwrap();
    transaction.commit().unwrap();
}

fn words(text: &str) -> Search {
    Search {
        terms: SearchTerms::new(text),
        ..Search::default()
    }
}

fn find(connection: &Connection, account: i64, search: &Search) -> Vec<ReadStory> {
    storage::search_stories(connection, account, search, 10).unwrap()
}

fn titles(connection: &Connection, account: i64, search: &Search) -> Vec<String> {
    let stories = find(connection, account, search);
    stories.into_iter().map(|story| story.title).collect()
}

#[test]
fn finds_words_in_any_part_with_the_newest_first() {
    let mut connection = database();
    collect(&mut connection, 1, "a", "Negócios da robótica", 9);
    collect(&mut connection, 2, "b", "Robôs aprendem a dançar", 2);
    collect(&mut connection, 1, "c", "Receita de bolo", 5);

    for (text, expected) in [
        (
            "robo",
            &["Robôs aprendem a dançar", "Negócios da robótica"][..],
        ),
        ("ROBOTICA negocios", &["Negócios da robótica"]),
        ("resumo receita", &["Receita de bolo"]),
        ("zoe bolo", &["Receita de bolo"]),
        ("two", &["Robôs aprendem a dançar"]),
        ("%", &[]),
    ] {
        assert_eq!(titles(&connection, ANA, &words(text)), expected, "{text}");
    }
    let one = storage::search_stories(&connection, ANA, &words(""), 1).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].title, "Robôs aprendem a dançar");
}

#[test]
fn filters_by_date_source_and_topic() {
    let mut connection = database();
    collect(&mut connection, 1, "a", "Claude escreve poemas", 50);
    collect(&mut connection, 2, "b", "Claude faz contas", 1);
    collect(&mut connection, 1, "c", "Receita de bolo", 3);
    let topics = storage::followed_topics(&connection, ANA).unwrap();
    let models = topics.iter().find(|topic| topic.name == "Modelos").unwrap();

    let recent = Search {
        since: Some(NOW - 24 * HOUR),
        ..Search::default()
    };
    let expected = ["Claude faz contas", "Receita de bolo"];
    assert_eq!(titles(&connection, ANA, &recent), expected);
    let source = Search {
        source_id: Some(1),
        ..words("claude")
    };
    assert_eq!(titles(&connection, ANA, &source), ["Claude escreve poemas"]);
    let topic = Search {
        topic_id: Some(models.id),
        ..Search::default()
    };
    let expected = ["Claude faz contas", "Claude escreve poemas"];
    assert_eq!(titles(&connection, ANA, &topic), expected);
    assert_eq!(
        find(&connection, ANA, &topic)[0].topic_id,
        Some(models.id),
        "a página mostra o tema"
    );

    // O tema que a pessoa deu à fonte também conta.
    let choices = SourceChoices {
        name: "Minha".into(),
        notify_level: "tudo".into(),
        hide_shorts: false,
        topic_ids: vec![models.id],
    };
    storage::change_source(&mut connection, ANA, 1, &choices).unwrap();
    assert_eq!(titles(&connection, ANA, &topic).len(), 3);
    assert_eq!(titles(&connection, BIA, &topic).len(), 2);
    assert_eq!(titles(&connection, ANA, &words("minha")).len(), 2);
}

#[test]
fn shows_each_story_once_with_the_article_that_matches() {
    let mut connection = database();
    collect(&mut connection, 1, "same", "Google lança modelo barato", 5);
    collect(&mut connection, 2, "same", "Gemini novo custa menos", 4);
    collect(&mut connection, 3, "same", "Segredo de outra pessoa", 3);

    let both = find(&connection, ANA, &words("resumo same"));
    assert_eq!(both.len(), 1);
    assert_eq!(
        (both[0].title.as_str(), both[0].source_id),
        ("Gemini novo custa menos", 2)
    );
    let first = find(&connection, ANA, &words("barato"));
    assert_eq!((first[0].id, first[0].source_id), (both[0].id, 1));
    assert!(find(&connection, ANA, &words("segredo")).is_empty());
}

#[test]
fn searches_only_the_sources_the_account_follows_now() {
    let mut connection = database();
    collect(&mut connection, 1, "a", "Notícia da fonte um", 1);
    collect(&mut connection, 2, "b", "Novidade da segunda", 2);
    storage::remove_source(&connection, ANA, 1).unwrap();
    storage::pause_source(&connection, ANA, 2, true).unwrap();
    assert!(titles(&connection, ANA, &words("")).is_empty());
    assert_eq!(titles(&connection, BIA, &words("")).len(), 2);
}
