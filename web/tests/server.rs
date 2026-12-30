//! Liga o servidor numa porta livre e faz pedidos HTTP de verdade.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rss_agregator::feed::Fetcher;
use rss_agregator::storage;
use rss_agregator_web::auth::{Access, Login};
use rss_agregator_web::config::SITE_NAME;
use rss_agregator_web::data::{AccountChoices, FeedRepository, RepositoryError, SampleFeed};
use rss_agregator_web::domain::{Article, ReadySource, Search, Source, Topic};
use rss_agregator_web::routes;
use tokio::net::TcpListener;

async fn get(path: &'static str) -> String {
    get_from(Arc::new(SampleFeed::new()), path).await
}

async fn get_from(feed: Arc<dyn FeedRepository>, path: &'static str) -> String {
    get_with(feed, path, "").await
}

/// Abre a página como quem escolheu o inglês.
async fn get_in_english(path: &'static str) -> String {
    get_with(Arc::new(SampleFeed::new()), path, "mode=dark; lang=en").await
}

async fn get_with(
    feed: Arc<dyn FeedRepository>,
    path: &'static str,
    cookie: &'static str,
) -> String {
    let static_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("static");
    let database = || storage::open(Path::new(":memory:")).unwrap();
    let access = Arc::new(Access::new(Login::Off, false, database()));
    let choices = Arc::new(AccountChoices::new(database(), Fetcher::new().unwrap()));
    let app = routes::router(feed, choices, access, &static_dir);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await });
    let response = tokio::task::spawn_blocking(move || request(address, path, cookie))
        .await
        .unwrap();
    server.abort();
    response
}

fn request(address: SocketAddr, path: &str, cookie: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    String::from_utf8_lossy(&response).into_owned()
}

#[tokio::test]
async fn home_shows_the_news() {
    let response = get("/").await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("content-type: text/html"), "{response}");
    for text in [
        SITE_NAME,
        "Google finalmente admite",
        "Tecnoblog, há 1 h",
        "8 notícias das suas fontes",
        "Claude Opus 5.6 e Sonnet 5.6 chegam junto",
        "href=\"/articles/1\"",
        "href=\"/articles/3\"",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
}

#[tokio::test]
async fn search_covers_the_lead_without_repeating_it() {
    let response = get("/").await;
    assert!(response.contains("id=\"search\""), "{response}");
    let copy = "<li class=\"news with-photo lead-copy\" hidden>";
    let (_, item) = response.split_once(copy).unwrap();
    let (item, _) = item.split_once("</li>").unwrap();
    assert!(item.contains("Google finalmente admite"), "{item}");
}

#[tokio::test]
async fn search_results_have_the_story_actions() {
    let response = get("/").await;
    // A notícia 1 e o vídeo 2 já estão salvos, e a notícia 3 não.
    for (id, label) in [
        (1, "Tirar dos salvos"),
        (2, "Tirar dos salvos"),
        (3, "Salvar"),
    ] {
        let button = format!("aria-describedby=\"title-{id}\">{label}</button>");
        assert!(response.contains(&button), "faltou {button} em {response}");
        let title = format!("<h3 id=\"title-{id}\">");
        assert_eq!(response.matches(&title).count(), 1, "{title}");
    }
}

#[tokio::test]
async fn header_icons_exist() {
    let response = get("/").await;
    let icons: Vec<&str> = response
        .split("<link rel=\"icon\" href=\"")
        .skip(1)
        .filter_map(|link| link.split('"').next())
        .collect();
    assert!(icons.len() >= 2, "{response}");
    for icon in icons {
        let file = get(icon.to_owned().leak()).await;
        assert!(file.contains("content-type: image/png"), "{icon}");
    }
}

#[tokio::test]
async fn home_shows_videos_between_the_news() {
    let response = get("/").await;
    let link = "href=\"https://www.youtube.com/watch?v=sIHSBcusXvQ\" target=\"_blank\"";
    let places = [
        "OpenAI encerra testes",
        "Vídeos dos seus canais",
        link,
        "Lucas Marujo no YouTube, há 3 dias",
        "Mais notícias",
        "Gemini repete",
    ]
    .map(|text| {
        response
            .find(text)
            .unwrap_or_else(|| panic!("faltou {text:?} em {response}"))
    });
    assert!(places.is_sorted(), "fora de ordem: {places:?}");
}

#[tokio::test]
async fn video_page_opens_on_youtube() {
    let response = get("/articles/2").await;
    assert!(response.contains("Assistir no YouTube"), "{response}");
    let article = get("/articles/1").await;
    assert!(!article.contains("youtube.com/watch"), "{article}");
}

#[tokio::test]
async fn unknown_page_answers_404() {
    for path in [
        "/nao-existe",
        "/articles/999",
        "/articles/abc",
        "/topics/999",
        "/topics/abc",
        "/topics/999/edit",
        "/topics/abc/edit",
        "/topics/n1/edit",
        "/sources/999/edit",
        "/sources/abc/edit",
        "/sources/n1/edit",
    ] {
        let response = get(path).await;
        assert!(response.starts_with("HTTP/1.1 404 Not Found"), "{response}");
        assert!(response.contains("Página não encontrada"), "{response}");
    }
}

#[tokio::test]
async fn serves_static_files_only() {
    let font = get("/static/fonts/Barlow-ExtraBold.woff2").await;
    assert!(font.starts_with("HTTP/1.1 200 OK"), "fonte não encontrada");
    assert!(font.contains("content-type: font/woff2"), "tipo errado");
    for path in ["/static/../Cargo.toml", "/static/%2e%2e/Cargo.toml"] {
        let response = get(path).await;
        assert!(response.starts_with("HTTP/1.1 404 Not Found"), "{response}");
    }
}

#[tokio::test]
async fn manifest_lets_the_site_be_installed() {
    assert!(get("/").await.contains("href=\"/site.webmanifest\""));
    let response = get("/site.webmanifest").await;
    assert!(response.contains("content-type: application/manifest+json"));
    let name = format!("\"name\": \"{SITE_NAME}\"");
    assert!(response.contains(&name), "faltou {name} em {response}");
    for icon in ["/static/img/icon-192.png", "/static/img/icon-512.png"] {
        assert!(response.contains(icon), "faltou {icon} em {response}");
        assert!(get(icon).await.contains("content-type: image/png"));
    }
    // A aba do navegador usa o mesmo desenho.
    for icon in [
        "/static/img/icon-16.png",
        "/static/img/hat-32.png",
        "/static/img/icon-48.png",
    ] {
        assert!(get("/").await.contains(&format!("href=\"{icon}")));
        assert!(get(icon).await.contains("content-type: image/png"));
    }
}

struct FakeFeed(Result<(), &'static str>);

impl FakeFeed {
    fn answer<T>(&self) -> Result<Vec<T>, RepositoryError> {
        match self.0 {
            Ok(()) => Ok(Vec::new()),
            Err(reason) => Err(RepositoryError(reason.into())),
        }
    }
}

impl FeedRepository for FakeFeed {
    fn articles(&self, _account: i64) -> Result<Vec<Article>, RepositoryError> {
        self.answer()
    }

    fn ready_sources(&self, _account: i64) -> Result<Vec<ReadySource>, RepositoryError> {
        self.answer()
    }

    fn search(&self, _: i64, _: &Search) -> Result<Vec<Article>, RepositoryError> {
        self.answer()
    }

    fn saved(&self, _account: i64) -> Result<Vec<Article>, RepositoryError> {
        self.answer()
    }

    fn is_saved(&self, _: i64, _: u64) -> Result<bool, RepositoryError> {
        Ok(false)
    }

    fn sources(&self, _account: i64) -> Result<Vec<Source>, RepositoryError> {
        self.answer()
    }

    fn topics(&self, _account: i64) -> Result<Vec<Topic>, RepositoryError> {
        self.answer()
    }
}

#[tokio::test]
async fn home_without_news_says_so() {
    let response = get_from(Arc::new(FakeFeed(Ok(()))), "/").await;
    assert!(response.contains("Nenhuma notícia por enquanto."));
}

#[tokio::test]
async fn saved_page_shows_news_and_videos() {
    let response = get("/saved").await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    for text in [
        "href=\"/saved\" aria-current=\"page\"",
        "2 notícias guardadas.",
        "value=\"videos\"",
        "<li class=\"news with-photo\" data-id=\"1\">",
        "<li class=\"news with-photo video\" data-id=\"2\">",
        ">Ler</a>",
        ">Assistir</a>",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
    assert!(!response.contains("data-id=\"3\""), "{response}");
}

#[tokio::test]
async fn search_page_starts_with_the_field_and_the_filters() {
    let response = get("/search").await;
    for text in [
        "Procure em tudo",
        "<option value=\"\">Últimos 30 dias</option>",
        "<option value=\"2\">Agentes</option>",
        "<option value=\"\">Todas as fontes</option>",
        "class=\"search-tab\" href=\"/search\" aria-current=\"page\"",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
    assert!(!response.contains("class=\"rows\""), "{response}");
}

#[tokio::test]
async fn search_page_shows_what_it_found() {
    let response = get("/search?q=GEMINI&topic=2&days=7&source=").await;
    for text in [
        "1 resultado para “GEMINI”.",
        "value=\"GEMINI\"",
        "<option value=\"2\" selected>Agentes</option>",
        "<option value=\"7\" selected>Últimos 7 dias</option>",
        "href=\"/articles/6\"",
        ">Menos disso</button>",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
    assert!(!response.contains("Amazon deve"), "{response}");
}

#[tokio::test]
async fn search_page_survives_strange_addresses() {
    let nothing = get("/search?q=%3Cb%3Ezzz").await;
    assert!(
        nothing.contains("Nada encontrado para “&#60;b&#62;zzz”."),
        "{nothing}"
    );
    // Filtros que não existem e nomes repetidos não viram erro.
    for path in ["/search?topic=999&days=x&source=-1", "/search?q=a&q=b"] {
        let response = get(path).await;
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(response.contains("Procure em tudo"), "{path}: {response}");
    }
}

#[tokio::test]
async fn saved_page_without_news_says_so() {
    let response = get_from(Arc::new(FakeFeed(Ok(()))), "/saved").await;
    assert!(response.contains("Nada salvo ainda."), "{response}");
    assert!(!response.contains("saved-filter"), "{response}");
}

#[tokio::test]
async fn article_shows_the_summary_and_the_source() {
    let response = get("/articles/1").await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    for text in [
        "Yuri Hildebrand, Tecnoblog",
        "22 de dezembro de 2026, 18:48",
        "<strong>Até 40%</strong> de queda no tráfego",
        "<h2>O que os números mostram</h2>",
        "<blockquote>Os cliques caem quase pela metade.</blockquote>",
        "<ul class=\"points\"><li>Os números brasileiros",
        "Resumo feito com trechos da notícia",
        "rel=\"noopener noreferrer\">Tecnoblog</a>.",
        "href=\"https://tecnoblog.net/\" target=\"_blank\" rel=\"noopener noreferrer\"",
        "href=\"/articles/3\"",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
    assert!(
        !response.contains("href=\"/articles/1\""),
        "sugeriu a si mesma"
    );
}

#[tokio::test]
async fn article_shows_the_summary_only_once() {
    let response = get("/articles/7").await;
    assert!(!response.contains("Em números"), "{response}");
    let summary = "<p class=\"summary\">Panos Panay fala";
    assert_eq!(response.matches(summary).count(), 1, "{response}");
    assert!(!response.contains("class=\"long\""), "{response}");
    // Sem o texto da notícia, a página avisa e continua mostrando a fonte.
    assert!(response.contains("Resumo parcial."), "{response}");
    assert!(
        response.contains("Texto completo em <a href="),
        "{response}"
    );
}

#[tokio::test]
async fn topic_shows_only_its_news() {
    let response = get("/topics/2").await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    for text in [
        "<h1 tabindex=\"-1\">Agentes</h1>",
        "Mostra o que fala de agent, MCP ou tool use.",
        "href=\"/topics/2/edit\">Editar tema</a>",
        "id=\"leave-topic\" type=\"button\" data-id=\"2\" data-name=\"Agentes\"",
        "Gemini repete",
        "href=\"/articles/6\"",
        "<p class=\"topic\"><a href=\"/topics/2\">Agentes</a></p>",
        "type=\"button\" aria-describedby=\"title-6\">Salvar</button>",
        "class=\"less-topic\" type=\"button\" data-topic=\"2\"",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
    assert!(!response.contains("Amazon deve"), "{response}");
}

#[tokio::test]
async fn topic_names_link_to_their_page() {
    for path in ["/", "/articles/1"] {
        let response = get(path).await;
        for link in ["href=\"/topics/5\"", "href=\"/topics/1\""] {
            assert!(response.contains(link), "faltou {link} em {path}");
        }
    }
}

#[tokio::test]
async fn topics_lists_every_topic_with_its_weight() {
    let response = get("/topics").await;
    for topic in SampleFeed::new().topics(1).unwrap() {
        let link = format!("<a href=\"/topics/{}\">{}</a>", topic.id, topic.name);
        assert!(response.contains(&link), "faltou {link} em {response}");
    }
    for text in [
        "<span class=\"keywords\">agent, MCP, tool use</span>",
        "href=\"/topics/2/edit\"",
        "min=\"0\" max=\"40\" value=\"30\"",
        "<label class=\"field-label\" for=\"topic-keywords\">Palavras que o tema procura</label>",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
}

#[tokio::test]
async fn topics_says_when_the_list_is_empty() {
    let message = "class=\"message no-topics\">Nenhum tema por enquanto.";
    let empty = get_from(Arc::new(FakeFeed(Ok(()))), "/topics").await;
    assert!(empty.contains(message), "{empty}");
    assert!(!get("/topics").await.contains(message));
}

#[tokio::test]
async fn edit_topic_page_fills_the_form() {
    let response = get("/topics/2/edit").await;
    for text in [
        "As notícias com estas palavras entram em Agentes.",
        "value=\"Agentes\"",
        "value=\"agent, MCP, tool use\"",
        "min=\"0\" max=\"40\" value=\"30\"",
        "data-name=\"Agentes\"",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
}

#[tokio::test]
async fn sources_lists_every_source() {
    let response = get("/sources").await;
    for source in SampleFeed::new().sources(1).unwrap() {
        let title = format!("<h2>{}</h2>", source.name);
        assert!(response.contains(&title), "faltou {title} em {response}");
    }
    for text in [
        "<span class=\"kind\">Canal do YouTube</span>, <span class=\"notify\">Avisa de tudo</span>",
        "<span class=\"kind\">RSS</span>, <span class=\"notify\">Avisa só o importante</span>",
        "href=\"/sources/3/edit\"",
        "class=\"pause\"",
        "class=\"remove\"",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
}

#[tokio::test]
async fn sources_says_when_the_list_is_empty() {
    let message = "class=\"message no-sources\">Nenhuma fonte por enquanto.";
    let empty = get_from(Arc::new(FakeFeed(Ok(()))), "/sources").await;
    assert!(empty.contains(message), "{empty}");
    assert!(!get("/sources").await.contains(message));
}

#[tokio::test]
async fn new_source_page_has_the_form_choices() {
    let response = get("/sources/new").await;
    for text in [
        "Cole o link ou o @. Testamos antes de salvar.",
        "aria-label=\"Seguir arXiv cs.AI\"",
        "name=\"shorts\" checked>",
        "<span>Agentes</span>",
        "value=\"important\" checked><span>Só o importante</span>",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
}

#[tokio::test]
async fn edit_source_page_fills_the_form() {
    let response = get("/sources/3/edit").await;
    for text in [
        "value=\"Lucas Marujo\"",
        "value=\"2\" checked><span>Agentes</span>",
        "value=\"1\"><span>Modelos</span>",
        "value=\"all\" checked>",
        "name=\"shorts\">",
        "data-channel",
    ] {
        assert!(response.contains(text), "faltou {text:?} em {response}");
    }
}

#[tokio::test]
async fn data_error_hides_the_details() {
    for path in [
        "/",
        "/sources",
        "/sources/new",
        "/sources/1/edit",
        "/articles/1",
        "/saved",
        "/search",
        "/topics",
        "/topics/2",
        "/topics/2/edit",
    ] {
        let response = get_from(Arc::new(FakeFeed(Err("segredo interno"))), path).await;
        assert!(response.starts_with("HTTP/1.1 500"), "{response}");
        assert!(response.contains("Algo deu errado"), "{response}");
        assert!(!response.contains("segredo interno"));
    }
}

#[tokio::test]
async fn settings_offers_the_two_styles() {
    let response = get("/settings").await;
    for style in ["orla", "jornal"] {
        let choice = format!("name=\"style\" value=\"{style}\"");
        assert!(response.contains(&choice), "faltou {choice} em {response}");
    }
}

#[tokio::test]
async fn settings_offers_light_and_dark() {
    let response = get("/settings").await;
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    for mode in ["light", "dark"] {
        let choice = format!("name=\"mode\" value=\"{mode}\"");
        assert!(response.contains(&choice), "faltou {choice} em {response}");
    }
    assert_eq!(response.matches("name=\"mode\"").count(), 2, "{response}");
}

#[tokio::test]
async fn settings_offers_the_reading_choices() {
    let response = get("/settings").await;
    for name in ["images", "newtab"] {
        let choice = format!("role=\"switch\" name=\"{name}\"");
        assert!(response.contains(&choice), "faltou {choice} em {response}");
    }
}

#[tokio::test]
async fn menu_marks_only_the_current_page() {
    for (path, name) in [
        ("/", "Hoje"),
        ("/saved", "Salvos"),
        ("/topics", "Temas"),
        ("/topics/2/edit", "Temas"),
        ("/sources", "Suas fontes"),
        ("/sources/new", "Suas fontes"),
        ("/sources/3/edit", "Suas fontes"),
        ("/settings", "Configurações"),
        ("/search", "Busca"),
    ] {
        let response = get(path).await;
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        let (_, current) = response.split_once("aria-current=\"page\"").unwrap();
        let (link, rest) = current.split_once("</a>").unwrap();
        assert!(link.contains(name), "{path} marcou {link}");
        assert!(!rest.contains("aria-current"), "{path} marcou duas abas");
    }
    assert!(!get("/nao-existe").await.contains("aria-current"));
}

#[tokio::test]
async fn news_show_the_photo_of_the_source() {
    let photo = "<img src=\"https://images.example/lead.jpg?w=1&#38;h=2\" alt=\"\" loading=\"lazy\" decoding=\"async\" referrerpolicy=\"no-referrer\">";
    let home = get("/").await;
    // A manchete e a cópia dela que a busca usa.
    assert_eq!(home.matches(photo).count(), 2, "{home}");
    assert!(home.contains("https://i.ytimg.com/vi/sIHSBcusXvQ/hqdefault.jpg"));
    assert!(get("/articles/1").await.contains(photo));
}

#[tokio::test]
async fn news_without_a_photo_leave_no_empty_frame() {
    for path in ["/articles/7", "/topics/6"] {
        let response = get(path).await;
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(!response.contains("article-photo"), "{path}");
        assert!(!response.contains("<div class=\"photo\"></div>"), "{path}");
    }
}

#[tokio::test]
async fn pages_are_in_portuguese_until_someone_chooses() {
    let response = get("/").await;
    assert!(response.contains("<html lang=\"pt-BR\""), "{response}");
    // O globo mostra os dois idiomas e marca o da página.
    for option in [
        "lang=\"pt-BR\" aria-pressed=\"true\">Português",
        "lang=\"en\" aria-pressed=\"false\">English",
        "<span aria-hidden=\"true\">PT</span>",
    ] {
        assert!(response.contains(option), "faltou {option}: {response}");
    }
    let english = get_in_english("/").await;
    assert!(english.contains("lang=\"en\" aria-pressed=\"true\">English"));
    assert!(english.contains("<span aria-hidden=\"true\">EN</span>"));
}

#[tokio::test]
async fn the_whole_interface_changes_to_english() {
    // Um pedaço de cada página, e o texto em português que não pode sobrar.
    for (path, english, portuguese) in [
        ("/", "Search news", "Buscar notícias"),
        ("/", "8 stories from your sources", "das suas fontes"),
        ("/articles/1", "Read on Tecnoblog", "Ler em"),
        ("/saved", "Saved stories stay here", "As salvas"),
        ("/search?days=7", "Last 7 days", "Últimos 7 dias"),
        ("/topics", "Create topic", "Criar tema"),
        ("/topics/1", "Unfollow", "Deixar de seguir"),
        ("/topics/1/edit", "Delete topic", "Apagar tema"),
        ("/sources", "Add source", "Adicionar fonte"),
        ("/sources/new", "Only what matters", "Só o importante"),
        ("/settings", "Site style", "Estilo do site"),
        ("/privacidade", "What we store", "O que guardamos"),
        ("/nothing", "Page not found", "Página não encontrada"),
    ] {
        let response = get_in_english(path).await;
        assert!(response.contains("<html lang=\"en\""), "{path}");
        assert!(response.contains(english), "{path}: {response}");
        assert!(!response.contains(portuguese), "{path}: {response}");
    }
}

#[tokio::test]
async fn news_stay_in_their_own_language() {
    let response = get_in_english("/").await;
    assert!(response.contains("Google finalmente admite"), "{response}");
}
