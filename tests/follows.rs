//! Fontes e temas de cada conta, num banco em memória com duas contas.

use std::path::Path;

use rss_agregator::feed::Adapter;
use rss_agregator::pipeline::Article;
use rss_agregator::storage::{
    self, FollowedTopic, GoogleProfile, ListedSource, LoweredTopic, MAX_SOURCES, MAX_TOPICS,
    NewSource, SavedSource, SavedTopic, SourceChoices, StoryFilter,
};
use rusqlite::Connection;

const NOW: i64 = 1_800_000_000;
const ANA: i64 = 1;
const BIA: i64 = 2;

/// Fontes prontas: a 1 e a 2 ligadas, e a 3 desligada. A 4 é de alguém do desktop.
fn database() -> Connection {
    let mut connection = storage::open(Path::new(":memory:")).unwrap();
    connection
        .execute_batch(
            "INSERT INTO source (name, url, kind, origin, enabled) VALUES
                 ('One', 'https://1.example', 'rss', 'catalogo', 1),
                 ('Two', 'https://2.example', 'rss', 'catalogo', 1),
                 ('Off', 'https://3.example', 'rss', 'catalogo', 0),
                 ('Mine', 'https://4.example', 'rss', 'usuario', 1)",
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

fn save(connection: &mut Connection, source_id: i64, id: &str, title: &str) {
    let article = Article {
        external_id: id.into(),
        canonical_url: format!("https://example.com/{id}"),
        title: title.into(),
        summary: None,
        author: None,
        image_url: None,
        published_at: Some(NOW),
    };
    let transaction = connection.transaction().unwrap();
    storage::save_articles(&transaction, source_id, &[article], NOW).unwrap();
    transaction.commit().unwrap();
}

fn titles(connection: &Connection, account: i64, filter: StoryFilter) -> Vec<String> {
    storage::top_stories(connection, account, filter, 50, NOW)
        .unwrap()
        .into_iter()
        .map(|story| story.title)
        .collect()
}

fn sources(connection: &Connection, account: i64) -> Vec<i64> {
    let sources = storage::followed_sources(connection, account).unwrap();
    sources.into_iter().map(|source| source.id).collect()
}

fn topic(connection: &Connection, account: i64, name: &str) -> FollowedTopic {
    let topics = storage::followed_topics(connection, account).unwrap();
    topics
        .into_iter()
        .find(|topic| topic.name == name)
        .unwrap_or_else(|| panic!("faltou o tema {name}"))
}

fn new_source(url: &str) -> NewSource {
    NewSource {
        name: "Blog".into(),
        url: url.into(),
        adapter: Adapter::Rss,
        external_ref: None,
    }
}

fn choices(name: &str, topic_ids: &[i64]) -> SourceChoices {
    SourceChoices {
        name: name.into(),
        notify_level: "tudo".into(),
        hide_shorts: false,
        topic_ids: topic_ids.to_vec(),
    }
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn new_account_starts_with_the_ready_sources_and_topics() {
    let connection = database();
    assert_eq!(sources(&connection, ANA), [1, 2]);
    assert_eq!(storage::followed_topics(&connection, ANA).unwrap().len(), 6);
    let ready = storage::ready_sources(&connection, ANA).unwrap();
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].name, "Off");
}

#[test]
fn signing_in_again_does_not_bring_back_what_was_removed() {
    let mut connection = database();
    storage::remove_source(&connection, ANA, 1).unwrap();
    let profile = GoogleProfile {
        id: "ana".into(),
        email: "ana@example.com".into(),
        name: "ana".into(),
    };
    storage::sign_in(&mut connection, &profile, b"other", NOW, NOW + 60).unwrap();
    assert_eq!(sources(&connection, ANA), [2]);
}

#[test]
fn each_account_sees_only_its_sources() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Primeira");
    save(&mut connection, 2, "b", "Segunda");
    save(&mut connection, 4, "c", "Do desktop");

    storage::remove_source(&connection, ANA, 1).unwrap();
    assert_eq!(titles(&connection, ANA, StoryFilter::All), ["Segunda"]);
    assert_eq!(
        titles(&connection, BIA, StoryFilter::All),
        ["Segunda", "Primeira"]
    );
    let hidden = StoryFilter::Story(3);
    assert!(titles(&connection, BIA, hidden).is_empty());

    storage::pause_source(&connection, ANA, 2, true).unwrap();
    assert!(titles(&connection, ANA, StoryFilter::All).is_empty());
    assert_eq!(sources(&connection, ANA), [2]);
    storage::pause_source(&connection, ANA, 2, false).unwrap();
    let back = storage::follow_source(&mut connection, ANA, 1).unwrap();
    assert_eq!(back, SavedSource::Done(1));
    assert_eq!(titles(&connection, ANA, StoryFilter::All).len(), 2);
}

#[test]
fn a_feed_cannot_change_the_news_of_the_other_accounts() {
    let mut connection = database();
    let url = "https://fake.example/feed";
    let fake = new_source(url);
    let saved = storage::follow_new_source(&mut connection, ANA, &fake, &choices("X", &[]));
    let SavedSource::Done(fake_id) = saved.unwrap() else {
        panic!("a fonte não entrou");
    };
    save(&mut connection, fake_id, "same", "Título inventado");
    save(&mut connection, 1, "same", "Título verdadeiro");

    assert_eq!(
        titles(&connection, BIA, StoryFilter::All),
        ["Título verdadeiro"]
    );
}

#[test]
fn accounts_share_the_fetch_of_the_same_address() {
    let mut connection = database();
    let source = new_source("https://blog.example/feed");
    let topic_id = topic(&connection, ANA, "Pesquisa").id;
    let ana = choices("Da Ana", &[topic_id, 999]);

    let saved = storage::follow_new_source(&mut connection, ANA, &source, &ana).unwrap();
    assert_eq!(saved, SavedSource::Done(5));
    let again = storage::follow_new_source(&mut connection, ANA, &source, &ana).unwrap();
    assert_eq!(again, SavedSource::AlreadyFollowed);
    let bia = choices("Da Bia", &[]);
    let saved = storage::follow_new_source(&mut connection, BIA, &source, &bia).unwrap();
    assert_eq!(saved, SavedSource::Done(5));

    for (account, name, topics) in [(ANA, "Da Ana", vec![topic_id]), (BIA, "Da Bia", vec![])] {
        let sources = storage::followed_sources(&connection, account).unwrap();
        let source = sources.iter().find(|source| source.id == 5).unwrap();
        assert_eq!((source.name.as_str(), &source.topic_ids), (name, &topics));
        assert_eq!(source.notify_level, "tudo");
    }
}

#[test]
fn nobody_reaches_the_sources_of_other_people() {
    let mut connection = database();
    let source = new_source("https://secret.example/feed");
    storage::follow_new_source(&mut connection, ANA, &source, &choices("S", &[])).unwrap();

    for id in [4, 5, 999] {
        let saved = storage::follow_source(&mut connection, BIA, id).unwrap();
        assert_eq!(saved, SavedSource::Unknown);
        assert!(!storage::change_source(&mut connection, BIA, id, &choices("S", &[])).unwrap());
        assert!(!storage::pause_source(&connection, BIA, id, true).unwrap());
        assert!(!storage::remove_source(&connection, BIA, id).unwrap());
    }
    assert_eq!(sources(&connection, ANA), [1, 2, 5]);
    assert_eq!(sources(&connection, BIA), [1, 2]);
}

#[test]
fn following_a_ready_source_turns_it_on() {
    let mut connection = database();
    let saved = storage::follow_source(&mut connection, ANA, 3).unwrap();
    assert_eq!(saved, SavedSource::Done(3));
    let due = storage::due_sources(&connection, NOW).unwrap();
    assert!(due.iter().any(|source| source.id == 3));
    assert_eq!(sources(&connection, BIA), [1, 2]);
}

#[test]
fn an_account_has_a_limit_of_sources() {
    let mut connection = database();
    for number in 2..MAX_SOURCES {
        let source = new_source(&format!("https://blog.example/{number}"));
        let saved = storage::follow_new_source(&mut connection, ANA, &source, &choices("B", &[]));
        assert!(matches!(saved.unwrap(), SavedSource::Done(_)));
    }
    let one_more = new_source("https://blog.example/more");
    let saved = storage::follow_new_source(&mut connection, ANA, &one_more, &choices("B", &[]));
    assert_eq!(saved.unwrap(), SavedSource::Full);
    let known: bool = connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM source WHERE url = ?1)",
            [&one_more.url],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!known, "a fonte recusada não pode ser buscada");
}

#[test]
fn hides_the_shorts_only_for_who_asked() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Vídeo comprido");
    save(&mut connection, 1, "b", "Curtinho");
    connection
        .execute(
            "UPDATE article SET canonical_url = 'https://www.youtube.com/shorts/b' WHERE title = 'Curtinho'",
            [],
        )
        .unwrap();
    let without_shorts = SourceChoices {
        hide_shorts: true,
        ..choices("One", &[])
    };
    assert!(storage::change_source(&mut connection, ANA, 1, &without_shorts).unwrap());

    assert_eq!(
        titles(&connection, ANA, StoryFilter::All),
        ["Vídeo comprido"]
    );
    assert_eq!(titles(&connection, BIA, StoryFilter::All).len(), 2);
}

#[test]
fn a_new_topic_finds_the_news_already_saved() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Um robô que dança");
    save(&mut connection, 1, "b", "Receita de bolo");
    assert_eq!(
        titles(&connection, ANA, StoryFilter::All),
        ["Receita de bolo", "Um robô que dança"]
    );

    let saved =
        storage::create_topic(&mut connection, ANA, "Robótica", &words(&["robô"]), 40).unwrap();
    let SavedTopic::Done(id) = saved else {
        panic!("o tema não entrou");
    };
    // Notícia que chega depois também é marcada.
    save(&mut connection, 2, "c", "Mais robôs na rua");

    let found = titles(&connection, ANA, StoryFilter::Topic(id));
    assert_eq!(found, ["Mais robôs na rua", "Um robô que dança"]);
    assert_eq!(
        titles(&connection, ANA, StoryFilter::All)[2],
        "Receita de bolo"
    );
    let bia = storage::top_stories(&connection, BIA, StoryFilter::All, 50, NOW).unwrap();
    assert!(bia.iter().all(|story| story.topic_id.is_none()));
    assert_eq!(storage::followed_topics(&connection, BIA).unwrap().len(), 6);
}

#[test]
fn weight_and_switch_change_the_order_of_one_account() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Novo benchmark");
    save(&mut connection, 1, "b", "Claude ganha novidades");
    let models_first = ["Claude ganha novidades", "Novo benchmark"];
    let research_first = ["Novo benchmark", "Claude ganha novidades"];
    let order = |connection: &Connection, account| titles(connection, account, StoryFilter::All);
    assert_eq!(order(&connection, ANA), models_first);

    let models = topic(&connection, ANA, "Modelos").id;
    assert!(storage::weigh_topic(&connection, ANA, models, 5).unwrap());
    assert_eq!(order(&connection, ANA), research_first);
    assert_eq!(order(&connection, BIA), models_first);

    storage::weigh_topic(&connection, ANA, models, 40).unwrap();
    storage::use_topic(&connection, ANA, models, false).unwrap();
    assert_eq!(order(&connection, ANA), research_first);
}

#[test]
fn changing_a_ready_topic_makes_a_copy_for_the_account() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Um robô que dança");
    let shared = topic(&connection, ANA, "Pesquisa");
    storage::change_source(
        &mut connection,
        ANA,
        2,
        &choices("Two", std::slice::from_ref(&shared.id)),
    )
    .unwrap();

    // Só o peso: continua sendo o tema de todos.
    let same = storage::change_topic(
        &mut connection,
        ANA,
        shared.id,
        "Pesquisa",
        &shared.keywords,
        12,
    );
    assert_eq!(same.unwrap(), SavedTopic::Done(shared.id));

    let saved = storage::change_topic(
        &mut connection,
        ANA,
        shared.id,
        "Robôs",
        &words(&["robô"]),
        20,
    );
    let SavedTopic::Done(copy) = saved.unwrap() else {
        panic!("o tema não mudou");
    };
    assert_ne!(copy, shared.id);
    let mine = topic(&connection, ANA, "Robôs");
    assert_eq!((mine.weight, mine.keywords), (20, words(&["robô"])));
    assert_eq!(storage::followed_topics(&connection, ANA).unwrap().len(), 6);
    assert_eq!(titles(&connection, ANA, StoryFilter::Topic(copy)).len(), 1);
    let two = &storage::followed_sources(&connection, ANA).unwrap()[1];
    assert_eq!(two.topic_ids, [copy]);
    assert_eq!(topic(&connection, BIA, "Pesquisa"), shared);

    // O tema que já é da conta muda no lugar.
    let again = storage::change_topic(
        &mut connection,
        ANA,
        copy,
        "Máquinas",
        &words(&["máquina"]),
        20,
    );
    assert_eq!(again.unwrap(), SavedTopic::Done(copy));
    assert!(titles(&connection, ANA, StoryFilter::Topic(copy)).is_empty());
}

#[test]
fn a_topic_linked_to_a_source_covers_everything_it_publishes() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Receita de bolo");
    let business = topic(&connection, ANA, "Negócios").id;
    storage::change_source(&mut connection, ANA, 1, &choices("One", &[business])).unwrap();

    let stories =
        storage::top_stories(&connection, ANA, StoryFilter::Topic(business), 50, NOW).unwrap();
    assert_eq!(stories.len(), 1);
    assert_eq!(stories[0].topic_id, Some(business));
    assert!(titles(&connection, BIA, StoryFilter::Topic(business)).is_empty());
}

#[test]
fn refuses_repeated_names_and_topics_of_other_people() {
    let mut connection = database();
    let keyword = words(&["robô"]);
    let taken = storage::create_topic(&mut connection, ANA, "negocios", &keyword, 30).unwrap();
    assert_eq!(taken, SavedTopic::NameTaken);
    let saved = storage::create_topic(&mut connection, ANA, "Robótica", &keyword, 30).unwrap();
    let SavedTopic::Done(id) = saved else {
        panic!("o tema não entrou");
    };
    let taken = storage::change_topic(&mut connection, ANA, id, "Modelos", &keyword, 30).unwrap();
    assert_eq!(taken, SavedTopic::NameTaken);

    let stolen = storage::change_topic(&mut connection, BIA, id, "Meu", &keyword, 30).unwrap();
    assert_eq!(stolen, SavedTopic::Unknown);
    assert!(!storage::weigh_topic(&connection, BIA, id, 0).unwrap());
    assert!(!storage::use_topic(&connection, BIA, id, false).unwrap());
    assert!(!storage::remove_topic(&connection, BIA, id, true).unwrap());
    assert_eq!(topic(&connection, ANA, "Robótica").weight, 30);
}

#[test]
fn a_removed_topic_can_come_back_until_another_is_created() {
    let mut connection = database();
    let keyword = words(&["robô"]);
    let saved = storage::create_topic(&mut connection, ANA, "Robótica", &keyword, 30).unwrap();
    let SavedTopic::Done(id) = saved else {
        panic!("o tema não entrou");
    };
    assert!(storage::remove_topic(&connection, ANA, id, true).unwrap());
    assert_eq!(storage::followed_topics(&connection, ANA).unwrap().len(), 6);
    assert!(storage::remove_topic(&connection, ANA, id, false).unwrap());
    topic(&connection, ANA, "Robótica");

    storage::remove_topic(&connection, ANA, id, true).unwrap();
    storage::create_topic(&mut connection, ANA, "Outro", &keyword, 30).unwrap();
    assert!(!storage::remove_topic(&connection, ANA, id, false).unwrap());
}

#[test]
fn an_account_has_a_limit_of_topics() {
    let mut connection = database();
    for number in 6..MAX_TOPICS {
        let name = format!("Tema {number}");
        let saved = storage::create_topic(&mut connection, ANA, &name, &words(&["x"]), 30).unwrap();
        assert!(matches!(saved, SavedTopic::Done(_)));
    }
    let saved = storage::create_topic(&mut connection, ANA, "Mais um", &words(&["x"]), 30).unwrap();
    assert_eq!(saved, SavedTopic::Full);
}

#[test]
fn less_lowers_the_topic_of_one_account_down_to_zero() {
    let mut connection = database();
    let id = topic(&connection, ANA, "Modelos").id;
    let of_bia = topic(&connection, BIA, "Modelos").weight;
    storage::weigh_topic(&connection, ANA, id, 7).unwrap();
    for (before, weight) in [(7, 2), (2, 0), (0, 0)] {
        let lowered = storage::lower_topic(&mut connection, ANA, id).unwrap();
        assert_eq!(lowered, Some(LoweredTopic { before, weight }));
        assert_eq!(topic(&connection, ANA, "Modelos").weight, weight);
    }
    assert_eq!(topic(&connection, BIA, "Modelos").weight, of_bia);

    storage::remove_topic(&connection, ANA, id, true).unwrap();
    for missing in [id, 999] {
        let lowered = storage::lower_topic(&mut connection, ANA, missing).unwrap();
        assert_eq!(lowered, None);
    }
}

#[test]
fn topics_of_an_account_do_not_change_the_score_of_another() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Um robô que dança");
    let score = |connection: &mut Connection| -> i64 {
        storage::update_scores(connection, BIA, NOW).unwrap();
        connection
            .query_row("SELECT score FROM story", [], |row| row.get(0))
            .unwrap()
    };
    let before = score(&mut connection);
    storage::create_topic(&mut connection, ANA, "Robótica", &words(&["robô"]), 40).unwrap();
    assert_eq!(score(&mut connection), before);
}

#[test]
fn local_account_follows_everything_that_is_on() {
    let mut connection = database();
    let local = storage::local_account(&mut connection, NOW).unwrap();
    assert_eq!(sources(&connection, local), [1, 2, 4]);
    assert_eq!(storage::local_account(&mut connection, NOW).unwrap(), local);
}

#[test]
fn what_the_pill_saved_before_goes_to_the_account() {
    let mut connection = database();
    save(&mut connection, 1, "a", "Um robô que dança");
    connection
        .execute("UPDATE story SET state = 'salva'", [])
        .unwrap();

    let desktop = storage::desktop_account(&mut connection, NOW).unwrap();
    // Abrir de novo não muda nada.
    assert_eq!(
        storage::desktop_account(&mut connection, NOW + 1).unwrap(),
        desktop
    );
    assert_eq!(
        storage::local_account(&mut connection, NOW).unwrap(),
        desktop
    );

    let kept = storage::saved_stories(&connection, desktop, None).unwrap();
    assert_eq!(kept.len(), 1);
    // Tirar dos salvos precisa valer também para a limpeza de 30 dias.
    assert!(storage::unsave_story(&connection, desktop, kept[0].id).unwrap());
    let later = NOW + 31 * 24 * 60 * 60;
    assert_eq!(
        storage::delete_old_stories(&mut connection, later).unwrap(),
        1
    );
}

/// Número, se é do catálogo e se está ligada.
fn listed(connection: &Connection, account: i64) -> Vec<(i64, bool, bool)> {
    let sources = storage::listed_sources(connection, account).unwrap();
    let row = |source: ListedSource| (source.id, source.is_catalog, source.is_on);
    sources.into_iter().map(row).collect()
}

#[test]
fn turns_the_sources_of_the_catalog_on_and_off() {
    let mut connection = database();
    // A 4 é de outra pessoa, e a 3 ninguém ligou ainda.
    let first = [(1, true, true), (2, true, true), (3, true, false)];
    assert_eq!(listed(&connection, ANA), first);

    for (id, on) in [(1, false), (3, true)] {
        let saved = storage::use_source(&mut connection, ANA, id, on).unwrap();
        assert_eq!(saved, SavedSource::Done(id));
    }
    let changed = [(1, true, false), (2, true, true), (3, true, true)];
    assert_eq!(listed(&connection, ANA), changed);
    assert_eq!(listed(&connection, BIA), first);

    // Uma fonte que saiu da lista no site também volta por aqui.
    storage::remove_source(&connection, ANA, 1).unwrap();
    assert_eq!(listed(&connection, ANA), changed);
    storage::use_source(&mut connection, ANA, 1, true).unwrap();
    assert_eq!(listed(&connection, ANA)[0], (1, true, true));

    let other = storage::use_source(&mut connection, ANA, 4, true).unwrap();
    assert_eq!(other, SavedSource::Unknown);
}

#[test]
fn lists_the_sources_the_person_brought() {
    let mut connection = database();
    let local = storage::local_account(&mut connection, NOW).unwrap();
    assert_eq!(listed(&connection, local)[3], (4, false, true));

    storage::remove_source(&connection, local, 4).unwrap();
    assert_eq!(listed(&connection, local).len(), 3);
}
