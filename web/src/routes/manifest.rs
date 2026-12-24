//! Diz ao navegador como instalar o site: nome, ícones e cores.

use askama::Template;
use axum::http::header;
use axum::response::IntoResponse;

use crate::error::AppError;

#[derive(Template)]
#[template(path = "site.webmanifest", escape = "none")]
struct Manifest;

pub async fn show() -> Result<impl IntoResponse, AppError> {
    let content_type = [(header::CONTENT_TYPE, "application/manifest+json")];
    Ok((content_type, Manifest.render()?))
}
