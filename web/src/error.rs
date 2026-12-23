//! Transforma erros em páginas.

use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

use crate::data::RepositoryError;

#[derive(Debug)]
pub enum AppError {
    NotFound,
    Repository(RepositoryError),
    Render(askama::Error),
}

impl From<RepositoryError> for AppError {
    fn from(error: RepositoryError) -> Self {
        Self::Repository(error)
    }
}

impl From<askama::Error> for AppError {
    fn from(error: askama::Error) -> Self {
        Self::Render(error)
    }
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorPage {
    current: &'static str,
    title: &'static str,
    message: &'static str,
}

/// O detalhe do erro fica no terminal. Quem visita o site vê só a página.
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, title, message) = match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "Página não encontrada",
                "O endereço pode ter mudado. Volte para as notícias de hoje e procure pelo título.",
            ),
            Self::Repository(error) => {
                eprintln!("Erro nos dados: {error}");
                internal_error()
            }
            Self::Render(error) => {
                eprintln!("Erro ao montar a página: {error}");
                internal_error()
            }
        };
        match (ErrorPage {
            current: "",
            title,
            message,
        })
        .render()
        {
            Ok(html) => (status, Html(html)).into_response(),
            Err(_) => (status, title).into_response(),
        }
    }
}

fn internal_error() -> (StatusCode, &'static str, &'static str) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Algo deu errado",
        "Não conseguimos mostrar esta página agora. Tente de novo daqui a pouco.",
    )
}
