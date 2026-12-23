//! Rotas do site, com um arquivo por página.

mod home;

use axum::Router;
use axum::routing::get;

pub fn router() -> Router {
    Router::new().route("/", get(home::show))
}
