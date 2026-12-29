//! Rotas do site, com um arquivo por página.

mod article;
mod home;
mod login;
mod manifest;
mod privacy;
mod settings;
mod sources;
mod topic;
mod topics;

use std::path::Path;
use std::sync::Arc;

use askama::Template;
use axum::response::Html;
use axum::routing::{get, post};
use axum::{Router, middleware};
use tower_http::services::ServeDir;

use crate::auth::Access;
use crate::data::{FeedRepository, RepositoryError};
use crate::error::AppError;

type Feed = Arc<dyn FeedRepository>;
type Page = Result<Html<String>, AppError>;

pub fn router(feed: Feed, access: Arc<Access>, static_dir: &Path) -> Router {
    let pages = Router::new()
        .route("/", get(home::show))
        .route("/articles/{id}", get(article::show))
        .route("/topics", get(topics::show))
        .route("/topics/{id}", get(topic::show))
        .route("/topics/{id}/edit", get(topics::edit))
        .route("/sources", get(sources::show))
        .route("/sources/new", get(sources::add))
        .route("/sources/{id}/edit", get(sources::edit))
        .route("/settings", get(settings::show))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&access),
            login::require_account,
        ))
        .with_state(feed);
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
}

/// Lê os dados fora da thread que atende os pedidos, porque o banco pode demorar.
async fn read<T: Send + 'static>(
    feed: Feed,
    query: impl FnOnce(&dyn FeedRepository) -> Result<T, RepositoryError> + Send + 'static,
) -> Result<T, AppError> {
    let result = tokio::task::spawn_blocking(move || query(&*feed))
        .await
        .map_err(|error| RepositoryError(error.to_string()))?;
    Ok(result?)
}

fn render(template: impl Template) -> Page {
    Ok(Html(template.render()?))
}
