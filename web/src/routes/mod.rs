//! Rotas do site, com um arquivo por página.

mod home;

use std::path::Path;

use axum::Router;
use axum::routing::get;
use tower_http::services::ServeDir;

pub fn router(static_dir: &Path) -> Router {
    Router::new()
        .route("/", get(home::show))
        .nest_service("/static", ServeDir::new(static_dir))
}
