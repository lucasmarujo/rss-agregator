//! Rotas do site, com um arquivo por página.

mod article;
mod home;
mod login;
mod manifest;
mod privacy;
mod saved;
mod search;
mod settings;
mod sources;
mod topic;
mod topics;

use std::path::Path;
use std::sync::Arc;

use askama::Template;
use axum::extract::FromRef;
use axum::response::Html;
use axum::routing::{get, post, put};
use axum::{Extension, Router, middleware};
use tower_http::services::ServeDir;

use crate::auth::Access;
use crate::data::{AccountChoices, FeedRepository, RepositoryError};
use crate::error::{AppError, Refusal};
use crate::lang::{self, Lang};

type Feed = Arc<dyn FeedRepository>;
type Choices = Arc<AccountChoices>;
type Page = Result<Html<String>, AppError>;

/// Número da conta de quem fez o pedido. Só existe depois de `login::require_account`.
#[derive(Clone, Copy)]
struct Reader(i64);

/// O que as páginas leem e o que elas mudam. Cada rota pede só a parte que usa.
#[derive(Clone)]
struct Data {
    feed: Feed,
    choices: Choices,
}

impl FromRef<Data> for Feed {
    fn from_ref(data: &Data) -> Self {
        Arc::clone(&data.feed)
    }
}

impl FromRef<Data> for Choices {
    fn from_ref(data: &Data) -> Self {
        Arc::clone(&data.choices)
    }
}

pub fn router(feed: Feed, choices: Choices, access: Arc<Access>, static_dir: &Path) -> Router {
    let pages = Router::new()
        .route("/", get(home::show))
        .route("/articles/{id}", get(article::show))
        .route(
            "/articles/{id}/saved",
            put(article::save).delete(article::unsave),
        )
        .route("/saved", get(saved::show))
        .route("/search", get(search::show))
        .route("/topics", get(topics::show).post(topics::create))
        .route(
            "/topics/{id}",
            get(topic::show).put(topics::change).delete(topics::remove),
        )
        .route("/topics/{id}/edit", get(topics::edit))
        .route("/topics/{id}/weight", put(topics::weigh))
        .route("/topics/{id}/less", post(topics::lower))
        .route("/topics/{id}/enabled", put(topics::turn))
        .route("/topics/{id}/restore", put(topics::restore))
        .route("/sources", get(sources::show).post(sources::create))
        .route("/sources/test", post(sources::test))
        .route("/sources/new", get(sources::add))
        .route(
            "/sources/{id}",
            put(sources::change).delete(sources::remove),
        )
        .route("/sources/{id}/edit", get(sources::edit))
        .route("/sources/{id}/follow", put(sources::follow))
        .route("/sources/{id}/paused", put(sources::pause))
        .route("/settings", get(settings::show))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&access),
            login::require_account,
        ))
        .with_state(Data { feed, choices });
    let login = Router::new()
        .route("/login", get(login::show))
        .route("/auth/google", post(login::start))
        .route("/auth/google/callback", get(login::finish))
        .route("/logout", post(login::sign_out))
        .with_state(access);
    Router::new()
        .merge(pages)
        .merge(login)
        .route("/privacidade", get(privacy::show))
        .route("/health", get(|| async { "ok" }))
        .route("/site.webmanifest", get(manifest::show))
        .nest_service("/static", ServeDir::new(static_dir))
        .fallback(|| async { AppError::NotFound })
        .layer(middleware::from_fn(lang::choose))
}

/// Lê os dados fora da thread que atende os pedidos, porque o banco pode demorar.
async fn read<T: Send + 'static>(
    feed: Feed,
    query: impl FnOnce(&dyn FeedRepository) -> Result<T, RepositoryError> + Send + 'static,
) -> Result<T, AppError> {
    Ok(blocking(move || query(&*feed)).await?)
}

/// Grava uma mudança da conta, também fora da thread que atende os pedidos.
async fn save<T: Send + 'static>(
    choices: Choices,
    Extension(Reader(account)): Extension<Reader>,
    action: impl FnOnce(&AccountChoices, i64) -> Result<T, RepositoryError> + Send + 'static,
) -> Result<T, Refusal> {
    Ok(blocking(move || action(&choices, account)).await?)
}

async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T, RepositoryError> + Send + 'static,
) -> Result<T, RepositoryError> {
    let lang = Lang::current();
    tokio::task::spawn_blocking(move || lang.run(action))
        .await
        .map_err(|error| RepositoryError(error.to_string()))?
}

fn render(template: impl Template) -> Page {
    Ok(Html(template.render()?))
}
