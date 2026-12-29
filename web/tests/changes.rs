//! Mudanças nas fontes e nos temas, do pedido HTTP até a página, com duas contas no mesmo banco.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use reqwest::{Client, Method, StatusCode, redirect};
use rss_agregator::feed::{Adapter, Fetcher};
use rss_agregator::pipeline;
use rss_agregator::scheduler::unix_now;
use rss_agregator::storage::{self, GoogleProfile, NewSource, SavedSource};
use rss_agregator_web::auth::{Access, Endpoints, Google, Login, SESSION_COOKIE, Token};
use rss_agregator_web::data::{AccountChoices, StoredFeed};
use rss_agregator_web::domain::{Notify, SourceForm};
use rss_agregator_web::routes;
use tokio::net::TcpListener;

const ANA: i64 = 1;

/// Site com as fontes prontas, uma notícia da OpenAI e uma da Hugging Face.
struct Site {
    address: String,
    choices: Arc<AccountChoices>,
    ana: String,
    bia: String,
    dir: PathBuf,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Site {
    async fn open(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("rss-web-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let database = dir.join("feed.db");
        let mut connection = storage::open_for_collecting(&database).unwrap();
        let now = unix_now();
        for (source, title) in [(1, "Um robô que dança"), (5, "Receita de bolo")] {
            let article = pipeline::Article {
                external_id: title.into(),
                canonical_url: format!("https://example.com/{source}"),
                title: title.into(),
                summary: None,
                author: None,
                image_url: None,
                published_at: Some(now - 60),
            };
            let transaction = connection.transaction().unwrap();
            storage::save_articles(&transaction, source, &[article], now).unwrap();
            transaction.commit().unwrap();
        }

        let google = Google::new(
            "id".into(),
            "secret".into(),
            "https://site.example",
            Endpoints::google().unwrap(),
        );
        let login = Login::Google(Box::new(google.unwrap()));
        let access = Access::new(login, true, storage::open(&database).unwrap());
        let enter = |id: &str| {
            let token = Token::random().unwrap();
            let profile = GoogleProfile {
                id: id.into(),
                email: format!("{id}@example.com"),
                name: id.into(),
            };
            access.sign_in(&profile, &token, now).unwrap();
            let cookie = rss_agregator_web::auth::cookie(SESSION_COOKIE, &token, 60, true);
            cookie.split(';').next().unwrap().to_owned()
        };
        let (ana, bia) = (enter("ana"), enter("bia"));

        let choices = Arc::new(AccountChoices::new(
            storage::open(&database).unwrap(),
            Fetcher::new().unwrap(),
        ));
        let app = routes::router(
            Arc::new(StoredFeed::new(storage::open(&database).unwrap())),
            Arc::clone(&choices),
            Arc::new(access),
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("static"),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self {
            address,
            choices,
            ana,
            bia,
            dir,
        }
    }

    /// Faz um pedido e devolve o código e o corpo. Sem `body`, o pedido vai vazio.
    async fn ask(
        &self,
        method: Method,
        path: &str,
        who: &str,
        body: Option<&str>,
    ) -> (StatusCode, String) {
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .no_proxy()
            .build()
            .unwrap();
        let mut request = client
            .request(method, format!("{}{path}", self.address))
            .header("cookie", who);
        if let Some(body) = body {
            request = request
                .header("content-type", "application/json")
                .body(body.to_owned());
        }
        let response = request.send().await.unwrap();
        (response.status(), response.text().await.unwrap())
    }

    async fn page(&self, path: &str, who: &str) -> String {
        self.ask(Method::GET, path, who, None).await.1
    }

    /// Faz a mudança com a conta da Ana e confere que deu certo.
    async fn change(&self, method: Method, path: &str, body: Option<&str>) {
        let (status, text) = self.ask(method, path, &self.ana, body).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{path}: {text}");
    }
}

#[tokio::test]
async fn sources_change_only_the_news_of_who_changed() {
    let site = Site::open("sources").await;
    for who in [&site.ana, &site.bia] {
        let home = site.page("/", who).await;
        assert!(home.contains("Um robô que dança") && home.contains("Receita de bolo"));
    }

    site.change(Method::DELETE, "/sources/1", None).await;
    let home = site.page("/", &site.ana).await;
    assert!(!home.contains("Um robô que dança") && home.contains("Receita de bolo"));
    let sources = site.page("/sources", &site.ana).await;
    assert!(!sources.contains("<h2>OpenAI</h2>"), "{sources}");
    let ready = site.page("/sources/new", &site.ana).await;
    assert!(ready.contains("aria-label=\"Seguir OpenAI\""), "{ready}");
    assert!(
        site.page("/", &site.bia)
            .await
            .contains("Um robô que dança")
    );

    site.change(Method::PUT, "/sources/1/follow", None).await;
    assert!(
        site.page("/", &site.ana)
            .await
            .contains("Um robô que dança")
    );

    let paused = Some(r#"{"paused":true}"#);
    site.change(Method::PUT, "/sources/5/paused", paused).await;
    assert!(!site.page("/", &site.ana).await.contains("Receita de bolo"));
    let sources = site.page("/sources", &site.ana).await;
    assert!(sources.contains("<span class=\"notify\">Pausada</span>"));
}

#[tokio::test]
async fn edits_a_source() {
    let site = Site::open("edit").await;
    let form = r#"{"name":" Blog <b> ","topics":[5,999],"notify":"never","shorts":true}"#;
    site.change(Method::PUT, "/sources/5", Some(form)).await;

    let page = site.page("/sources/5/edit", &site.ana).await;
    for text in [
        "value=\"Blog &#60;b&#62;\"",
        "value=\"5\" checked><span>Negócios</span>",
        "value=\"never\" checked>",
    ] {
        assert!(page.contains(text), "faltou {text} em {page}");
    }
    let topic = site.page("/topics/5", &site.ana).await;
    assert!(topic.contains("Receita de bolo"), "{topic}");
    assert!(topic.contains(">Salvar</button>"), "{topic}");
    let story = address_of(&site, "Receita de bolo").await;
    site.change(Method::PUT, &format!("{story}/saved"), None)
        .await;
    let topic = site.page("/topics/5", &site.ana).await;
    assert!(topic.contains(">Tirar dos salvos</button>"), "{topic}");
    let other = site.page("/sources", &site.bia).await;
    assert!(other.contains("<h2>Hugging Face</h2>"), "{other}");
}

#[tokio::test]
async fn topics_are_created_changed_and_restored() {
    let site = Site::open("topics").await;
    let form = r#"{"name":"Autômatos","keywords":["robô"],"weight":30}"#;
    site.change(Method::POST, "/topics", Some(form)).await;
    let again = site.ask(Method::POST, "/topics", &site.ana, Some(form));
    let (status, text) = again.await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(text, r#"{"message":"Você já tem um tema com este nome."}"#);

    let topics = site.page("/topics", &site.ana).await;
    let (before, _) = topics.split_once("\">Autômatos</a>").unwrap();
    let id: i64 = before.rsplit('/').next().unwrap().parse().unwrap();
    let path = format!("/topics/{id}");
    let page = site.page(&path, &site.ana).await;
    assert!(page.contains("Um robô que dança"), "{page}");
    assert!(!site.page("/topics", &site.bia).await.contains("Autômatos"));
    let (status, _) = site.ask(Method::GET, &path, &site.bia, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let weight = Some(r#"{"weight":7}"#);
    site.change(Method::PUT, &format!("{path}/weight"), weight)
        .await;
    let off = Some(r#"{"enabled":false}"#);
    site.change(Method::PUT, &format!("{path}/enabled"), off)
        .await;
    let topics = site.page("/topics", &site.ana).await;
    let row = format!("<li class=\"topic-row off\" data-id=\"{id}\"");
    assert!(topics.contains(&row), "{topics}");
    assert!(topics.contains("max=\"40\" value=\"7\""), "{topics}");

    let form = r#"{"name":"Cozinha","keywords":["bolo"],"weight":9}"#;
    site.change(Method::PUT, &path, Some(form)).await;
    let page = site.page(&path, &site.ana).await;
    assert!(page.contains("Receita de bolo") && !page.contains("Um robô que dança"));

    site.change(Method::DELETE, &path, None).await;
    assert!(!site.page("/topics", &site.ana).await.contains("Cozinha"));
    site.change(Method::PUT, &format!("{path}/restore"), None)
        .await;
    assert!(site.page("/topics", &site.ana).await.contains("Cozinha"));
}

/// Endereço da notícia que tem este título, tirado da página Hoje.
async fn address_of(site: &Site, title: &str) -> String {
    let home = site.page("/", &site.ana).await;
    let (before, _) = home.split_once(&format!("\">{title}</a>")).unwrap();
    let (_, path) = before.rsplit_once("href=\"").unwrap();
    path.to_owned()
}

#[tokio::test]
async fn a_story_is_saved_only_in_the_account_of_who_saved() {
    let site = Site::open("saved").await;
    let path = address_of(&site, "Um robô que dança").await;
    let saved = format!("{path}/saved");
    let page = site.page(&path, &site.ana).await;
    assert!(page.contains("type=\"button\">Salvar</button>"), "{page}");

    // O segundo clique não muda nada.
    for _ in 0..2 {
        site.change(Method::PUT, &saved, None).await;
    }
    let page = site.page(&path, &site.ana).await;
    assert!(page.contains(" data-saved>") && page.contains(">Tirar dos salvos</button>"));
    let other = site.page(&path, &site.bia).await;
    assert!(other.contains(">Salvar</button>"), "{other}");

    // Ela continua abrindo depois que a pessoa deixa a fonte.
    site.change(Method::DELETE, "/sources/1", None).await;
    let page = site.page(&path, &site.ana).await;
    assert!(page.contains("Um robô que dança") && page.contains("Ler em OpenAI"));

    for _ in 0..2 {
        site.change(Method::DELETE, &saved, None).await;
    }
    let (status, _) = site.ask(Method::GET, &path, &site.ana, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Tirar por engano tem volta.
    site.change(Method::PUT, &saved, None).await;
    let (status, _) = site.ask(Method::GET, &path, &site.ana, None).await;
    assert_eq!(status, StatusCode::OK);
    let missing = "/articles/999/saved";
    let (status, _) = site.ask(Method::PUT, missing, &site.ana, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let other = site.page(&path, &site.bia).await;
    assert!(other.contains(">Salvar</button>"), "{other}");
}

#[tokio::test]
async fn less_lowers_the_topic_of_the_story_for_who_asked() {
    let site = Site::open("less").await;
    let path = address_of(&site, "Um robô que dança").await;
    let page = site.page(&path, &site.ana).await;
    assert!(
        !page.contains("class=\"button soft less-topic\""),
        "sem tema: {page}"
    );

    let form = r#"{"name":"Robótica","keywords":["robô"],"weight":8}"#;
    site.change(Method::POST, "/topics", Some(form)).await;
    let page = site.page(&path, &site.ana).await;
    let (_, button) = page.split_once("class=\"button soft less-topic\"").unwrap();
    let (_, id) = button.split_once("data-topic=\"").unwrap();
    let less = format!("/topics/{}/less", id.split_once('"').unwrap().0);
    for answer in [
        r#"{"before":8,"weight":3}"#,
        r#"{"before":3,"weight":0}"#,
        r#"{"before":0,"weight":0}"#,
    ] {
        let (status, text) = site.ask(Method::POST, &less, &site.ana, None).await;
        assert_eq!((status, text.as_str()), (StatusCode::OK, answer));
    }
    let topics = site.page("/topics", &site.ana).await;
    assert!(topics.contains("max=\"40\" value=\"0\""), "{topics}");
    // O tema é da Ana, então Bia não mexe nele.
    let (status, _) = site.ask(Method::POST, &less, &site.bia, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn refuses_what_is_not_valid() {
    let site = Site::open("invalid").await;
    for (method, path, body) in [
        (
            Method::POST,
            "/topics",
            r#"{"name":"","keywords":["a"],"weight":1}"#,
        ),
        (
            Method::POST,
            "/topics",
            r#"{"name":"a","keywords":[],"weight":1}"#,
        ),
        (Method::PUT, "/topics/1/weight", r#"{"weight":41}"#),
        (Method::PUT, "/topics/1/weight", r#"{"weight":-1}"#),
        (
            Method::PUT,
            "/sources/1",
            r#"{"name":" ","topics":[],"notify":"all","shorts":true}"#,
        ),
        (
            Method::PUT,
            "/sources/1",
            r#"{"name":"a","topics":[],"notify":"x","shorts":true}"#,
        ),
        // Endereços da rede interna e textos que não são links.
        (
            Method::POST,
            "/sources/test",
            r#"{"link":"http://127.0.0.1:1/feed"}"#,
        ),
        (
            Method::POST,
            "/sources/test",
            r#"{"link":"http://169.254.169.254/"}"#,
        ),
        (
            Method::POST,
            "/sources/test",
            r#"{"link":"qualquer coisa"}"#,
        ),
        (
            Method::POST,
            "/sources",
            r#"{"link":"http://[::1]/","name":"a","topics":[],"notify":"all","shorts":true}"#,
        ),
    ] {
        let (status, text) = site.ask(method, path, &site.ana, Some(body)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}: {text}");
    }
    let long = format!(r#"{{"link":"https://example.com/{}"}}"#, "a".repeat(300));
    let (_, text) = site
        .ask(Method::POST, "/sources/test", &site.ana, Some(&long))
        .await;
    assert!(text.contains("comprido demais"), "{text}");

    // Sem dizer que é JSON, o pedido poderia vir de um formulário de outro site.
    let client = Client::new();
    let response = client
        .post(format!("{}/topics", site.address))
        .header("cookie", &site.ana)
        .body(r#"{"name":"a","keywords":["a"],"weight":1}"#)
        .send();
    let status = response.await.unwrap().status();
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
}

#[tokio::test]
async fn nobody_changes_what_belongs_to_another_account() {
    let site = Site::open("other").await;
    let source = NewSource {
        name: "Secreto".into(),
        url: "https://secret.example/feed?token=1".into(),
        adapter: Adapter::Rss,
        external_ref: None,
    };
    let form = SourceForm {
        name: "Secreto".into(),
        topics: Vec::new(),
        notify: Notify::All,
        shorts: true,
    };
    let saved = site.choices.add_source(ANA, &source, form).unwrap();
    let SavedSource::Done(id) = saved else {
        panic!("a fonte não entrou");
    };
    assert!(site.page("/sources", &site.ana).await.contains("Secreto"));

    for page in ["/sources", "/sources/new"] {
        assert!(!site.page(page, &site.bia).await.contains("Secreto"));
    }
    for (method, path, body) in [
        (Method::GET, "/edit", None),
        (Method::PUT, "/follow", None),
        (Method::PUT, "/paused", Some(r#"{"paused":true}"#)),
        (Method::DELETE, "", None),
    ] {
        let path = format!("/sources/{id}{path}");
        let (status, text) = site.ask(method, &path, &site.bia, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {text}");
        assert!(!text.contains("Secreto"), "{text}");
    }
}

#[tokio::test]
async fn changes_need_a_session() {
    let site = Site::open("session").await;
    for (method, path) in [
        (Method::POST, "/sources"),
        (Method::POST, "/sources/test"),
        (Method::PUT, "/sources/1/follow"),
        (Method::DELETE, "/sources/1"),
        (Method::PUT, "/articles/1/saved"),
        (Method::DELETE, "/articles/1/saved"),
        (Method::POST, "/topics"),
        (Method::PUT, "/topics/1/weight"),
        (Method::POST, "/topics/1/less"),
        (Method::DELETE, "/topics/1"),
    ] {
        let (status, _) = site.ask(method, path, "session=x", Some("{}")).await;
        assert_eq!(status, StatusCode::SEE_OTHER, "{path}");
    }
    assert!(site.page("/sources", &site.ana).await.contains("OpenAI"));
}
