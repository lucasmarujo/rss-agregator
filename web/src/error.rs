//! Transforma erros em respostas para o navegador.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::data::RepositoryError;

#[derive(Debug)]
pub enum AppError {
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

/// O detalhe do erro fica no terminal. Quem visita o site vê só uma frase.
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Repository(error) => eprintln!("Erro nos dados: {error}"),
            Self::Render(error) => eprintln!("Erro ao montar a página: {error}"),
        }
        (StatusCode::INTERNAL_SERVER_ERROR, "Algo deu errado").into_response()
    }
}
