//! Rotas do site, com um arquivo por página.

mod article;
mod home;
mod manifest;
mod settings;
mod sources;
mod topic;
mod topics;

use std::path::Path;
use std::sync::Arc;

use askama::Template;
use axum::Router;
use axum::response::Html;
use axum::routing::get;
use tower_http::services::ServeDir;

use crate::data::FeedRepository;
use crate::error::AppError;

type Feed = Arc<dyn FeedRepository>;
type Page = Result<Html<String>, AppError>;

pub fn router(feed: Feed, static_dir: &Path) -> Router {
    Router::new()
        .route("/", get(home::show))
        .route("/articles/{id}", get(article::show))
        .route("/topics", get(topics::show))
        .route("/topics/{id}", get(topic::show))
        .route("/topics/{id}/edit", get(topics::edit))
        .route("/sources", get(sources::show))
        .route("/sources/new", get(sources::add))
        .route("/sources/{id}/edit", get(sources::edit))
        .route("/settings", get(settings::show))
        .route("/site.webmanifest", get(manifest::show))
        .nest_service("/static", ServeDir::new(static_dir))
        .fallback(|| async { AppError::NotFound })
        .with_state(feed)
}

fn render(template: impl Template) -> Page {
    Ok(Html(template.render()?))
}
