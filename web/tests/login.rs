//! Login completo, com um servidor que faz o papel do Google.

use std::path::Path;
use std::sync::Arc;

use axum::extract::Form;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::{Client, Response, Url, redirect};
use rss_agregator::feed::Fetcher;
use rss_agregator::storage;
use rss_agregator_web::auth::{Access, Endpoints, Google, Login};
use rss_agregator_web::data::{AccountChoices, SampleFeed};
use rss_agregator_web::routes;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;

const PAGES: [&str; 8] = [
    "/",
    "/articles/1",
    "/topics",
    "/topics/2",
    "/topics/2/edit",
    "/sources",
    "/sources/new",
    "/settings",
];

async fn serve(app: Router) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{address}")
}

#[derive(Deserialize)]
struct Exchange {
    code: String,
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    grant_type: String,
}

#[derive(Serialize)]
struct AccessToken {
    access_token: String,
}

#[derive(Serialize)]
struct Profile {
    sub: &'static str,
    email: &'static str,
    email_verified: bool,
    name: &'static str,
}

/// Só aceita o código "good" ou "unverified", com os dados certos do site.
async fn exchange(Form(form): Form<Exchange>) -> impl IntoResponse {
    let known = ["good", "unverified"].contains(&form.code.as_str());
    let valid = known
        && form.client_id == "id"
        && form.client_secret == "secret"
        && form.redirect_uri == "https://site.example/auth/google/callback"
        && form.grant_type == "authorization_code";
    if !valid {
        return StatusCode::BAD_REQUEST.into_response();
    }
    Json(AccessToken {
        access_token: form.code,
    })
    .into_response()
}

async fn profile(headers: HeaderMap) -> impl IntoResponse {
    let token = headers["authorization"].to_str().unwrap();
    Json(Profile {
        sub: "42",
        email: "ana@example.com",
        email_verified: token == "Bearer good",
        name: "Ana <b>",
    })
}

async fn site_with(login: Login) -> String {
    let static_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("static");
    let database = || storage::open(Path::new(":memory:")).unwrap();
    let access = Arc::new(Access::new(login, true, database()));
    let choices = AccountChoices::new(database(), Fetcher::new().unwrap());
    serve(routes::router(
        Arc::new(SampleFeed::new()),
        Arc::new(choices),
        access,
        &static_dir,
    ))
    .await
}

async fn site() -> String {
    let fake = Router::new()
        .route("/token", post(exchange))
        .route("/profile", get(profile));
    let google = serve(fake).await;
    let endpoint = |path| Url::parse(&format!("{google}/{path}")).unwrap();
    let endpoints = Endpoints {
        authorize: endpoint("authorize"),
        token: endpoint("token"),
        profile: endpoint("profile"),
    };
    let google = Google::new(
        "id".into(),
        "secret".into(),
        "https://site.example",
        endpoints,
    );
    site_with(Login::Google(Box::new(google.unwrap()))).await
}

/// Não segue os redirecionamentos, para o teste ver cada passo.
fn browser() -> Client {
    Client::builder()
        .redirect(redirect::Policy::none())
        .build()
        .unwrap()
}

async fn open(url: String, cookie: &str) -> Response {
    let request = browser().get(url).header("cookie", cookie);
    request.send().await.unwrap()
}

fn location(response: &Response) -> &str {
    response.headers()["location"].to_str().unwrap()
}

/// O cookie que a resposta manda guardar, só com nome e valor.
fn new_cookie(response: &Response, name: &str) -> String {
    let cookies = response.headers().get_all("set-cookie");
    let mut cookies = cookies.iter().map(|value| value.to_str().unwrap());
    let cookie = cookies.find(|value| value.starts_with(&format!("{name}=")));
    let cookie = cookie.unwrap_or_else(|| panic!("faltou o cookie {name}"));
    assert!(cookie.contains("HttpOnly") && cookie.contains("Secure"));
    cookie.split(';').next().unwrap().into()
}

/// Começa o login e devolve o cookie e o código que voltam juntos do Google.
async fn start(site: &str) -> (String, String) {
    let request = browser().post(format!("{site}/auth/google"));
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let url = Url::parse(location(&response)).unwrap();
    let query = |name| url.query_pairs().find(|(key, _)| key == name).unwrap().1;
    assert_eq!(url.path(), "/authorize");
    assert_eq!(query("scope"), "openid email profile");
    assert_eq!(
        query("redirect_uri"),
        "https://site.example/auth/google/callback"
    );
    (new_cookie(&response, "login"), query("state").into_owned())
}

async fn finish(site: &str, cookie: &str, code: &str, state: &str) -> Response {
    let url = format!("{site}/auth/google/callback?code={code}&state={state}");
    open(url, cookie).await
}

async fn signed_in(site: &str) -> String {
    let (cookie, state) = start(site).await;
    let response = finish(site, &cookie, "good", &state).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/");
    new_cookie(&response, "session")
}

#[tokio::test]
async fn every_page_asks_for_an_account() {
    let site = site().await;
    let invented = format!("session={}", "a".repeat(64));
    for path in PAGES {
        for cookie in ["", "session=x", invented.as_str()] {
            let response = open(format!("{site}{path}"), cookie).await;
            assert_eq!(response.status(), StatusCode::SEE_OTHER, "{path}");
            assert_eq!(location(&response), "/login", "{path}");
        }
    }
}

#[tokio::test]
async fn login_page_and_its_files_are_open() {
    let site = site().await;
    for path in [
        "/login",
        "/privacidade",
        "/health",
        "/site.webmanifest",
        "/static/css/base.css",
    ] {
        let response = open(format!("{site}{path}"), "").await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
    }
    let page = open(format!("{site}/login"), "")
        .await
        .text()
        .await
        .unwrap();
    assert!(page.contains("Entrar com o Google"), "{page}");
    assert!(page.contains("href=\"/privacidade\""), "{page}");
    assert!(!page.contains("href=\"/settings\""), "{page}");
}

#[tokio::test]
async fn privacy_page_says_what_is_stored() {
    let site = site().await;
    let page = open(format!("{site}/privacidade"), "").await;
    let page = page.text().await.unwrap();
    for text in ["o seu nome, o seu e-mail", "30 dias", "Apagar a sua conta"] {
        assert!(page.contains(text), "{text}");
    }
    assert!(!page.contains("href=\"/settings\""), "{page}");
}

#[tokio::test]
async fn signing_in_opens_every_page() {
    let site = site().await;
    let session = signed_in(&site).await;
    for path in PAGES {
        let response = open(format!("{site}{path}"), &session).await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert_eq!(response.headers()["cache-control"], "private, no-cache");
    }
    let settings = open(format!("{site}/settings"), &session).await;
    let settings = settings.text().await.unwrap();
    assert!(settings.contains("ana@example.com"), "{settings}");
    assert!(!settings.contains("Ana <b>"), "o nome virou HTML");

    let login = open(format!("{site}/login"), &session).await;
    assert_eq!(location(&login), "/");
}

#[tokio::test]
async fn signing_out_ends_the_session() {
    let site = site().await;
    let session = signed_in(&site).await;
    let request = browser().post(format!("{site}/logout"));
    let response = request.header("cookie", &session).send().await.unwrap();
    assert_eq!(location(&response), "/login");
    assert_eq!(new_cookie(&response, "session"), "session=");

    let response = open(format!("{site}/"), &session).await;
    assert_eq!(location(&response), "/login");
}

#[tokio::test]
async fn refuses_a_login_started_elsewhere() {
    let site = site().await;
    let (cookie, state) = start(&site).await;
    let (_, other) = start(&site).await;
    for (cookie, state) in [("", state.as_str()), (&cookie, &other), (&cookie, "")] {
        let response = finish(&site, cookie, "good", state).await;
        assert_refused(response).await;
    }
}

#[tokio::test]
async fn refuses_what_google_does_not_confirm() {
    let site = site().await;
    for code in ["wrong", "unverified"] {
        let (cookie, state) = start(&site).await;
        assert_refused(finish(&site, &cookie, code, &state).await).await;
    }
    let (cookie, state) = start(&site).await;
    let url = format!("{site}/auth/google/callback?error=access_denied&state={state}");
    assert_refused(open(url, &cookie).await).await;
}

async fn assert_refused(response: Response) {
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let cookies = response.headers().get_all("set-cookie");
    let session = |value: &reqwest::header::HeaderValue| value.as_bytes().starts_with(b"session=");
    assert!(!cookies.iter().any(session), "abriu uma sessão");
    let page = response.text().await.unwrap();
    assert!(page.contains("Não deu para entrar."), "{page}");
}

#[tokio::test]
async fn stays_closed_without_the_google_data() {
    let site = site_with(Login::Unavailable).await;
    let home = open(format!("{site}/"), "").await;
    assert_eq!(location(&home), "/login");
    let page = open(format!("{site}/login"), "")
        .await
        .text()
        .await
        .unwrap();
    assert!(page.contains("O login ainda não está pronto."), "{page}");
    assert!(!page.contains("Entrar com o Google"), "{page}");
}
