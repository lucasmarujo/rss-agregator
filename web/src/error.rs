//! Transforma erros em páginas.

use askama::Template;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use serde::Serialize;

use crate::data::RepositoryError;
use crate::t;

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

/// Uma mudança que não foi feita. Quem lê é o script da página, que mostra a mensagem.
#[derive(Debug)]
pub enum Refusal {
    /// Falta algo no que a pessoa mandou, ou ela não pode fazer isso.
    Because(&'static str),
    Failed(String),
    NotFound,
    Busy,
    Repository(RepositoryError),
}

#[derive(Serialize)]
struct RefusalMessage {
    message: String,
}

impl From<RepositoryError> for Refusal {
    fn from(error: RepositoryError) -> Self {
        Self::Repository(error)
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Because(reason) => (StatusCode::UNPROCESSABLE_ENTITY, reason.into()),
            Self::Failed(reason) => (StatusCode::UNPROCESSABLE_ENTITY, reason),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                t(
                    "Isto não está mais na sua conta. Recarregue a página.",
                    "This is no longer in your account. Reload the page.",
                )
                .into(),
            ),
            Self::Busy => (
                StatusCode::SERVICE_UNAVAILABLE,
                t(
                    "Muita gente está testando fontes agora. Tente de novo em instantes.",
                    "Many people are testing sources right now. Try again in a moment.",
                )
                .into(),
            ),
            Self::Repository(error) => {
                eprintln!("Erro ao salvar: {error}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    t(
                        "Não conseguimos salvar agora. Tente de novo daqui a pouco.",
                        "We could not save right now. Try again in a little while.",
                    )
                    .into(),
                )
            }
        };
        (status, Json(RefusalMessage { message })).into_response()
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
                t("Página não encontrada", "Page not found"),
                t(
                    "O endereço pode ter mudado. Volte para as notícias de hoje e procure pelo título.",
                    "The address may have changed. Go back to today's news and search for the title.",
                ),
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
        t("Algo deu errado", "Something went wrong"),
        t(
            "Não conseguimos mostrar esta página agora. Tente de novo daqui a pouco.",
            "We could not show this page right now. Try again in a little while.",
        ),
    )
}
