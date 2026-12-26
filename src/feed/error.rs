//! Erros da coleta.

use std::error::Error;
use std::fmt;
use std::time::Duration;

use feed_rs::parser::ParseFeedError;

/// O que pode dar errado ao buscar ou ler uma fonte.
#[derive(Debug)]
pub enum FeedError {
    /// O conteúdo recebido não é um feed que sabemos ler.
    InvalidFeed(ParseFeedError),
    /// O endereço não é `http` ou `https`, ou aponta para a rede interna.
    BlockedAddress,
    Timeout,
    TooLarge,
    TooManyRedirects,
    /// O site respondeu com erro, e pode ter dito quanto tempo esperar.
    Status {
        status: u16,
        retry_after: Option<Duration>,
    },
    /// O que a pessoa escreveu não é um link.
    InvalidLink,
    /// A página abriu, mas não anuncia nenhum feed.
    FeedNotFound,
    /// O feed funciona, mas não tem nada para mostrar.
    EmptyFeed,
    /// O link parece ser do YouTube, mas não leva a um canal.
    ChannelNotFound,
    Network(reqwest::Error),
}

impl fmt::Display for FeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFeed(_) => f.write_str("o conteúdo não é um feed válido"),
            Self::BlockedAddress => f.write_str("este endereço não pode ser acessado"),
            Self::Timeout => f.write_str("o site demorou demais para responder"),
            Self::TooLarge => f.write_str("o conteúdo passa do tamanho permitido"),
            Self::TooManyRedirects => f.write_str("o site redirecionou vezes demais"),
            Self::Status { status, .. } => write!(f, "o site respondeu com o erro {status}"),
            Self::InvalidLink => f.write_str("isto não parece um link"),
            Self::FeedNotFound => f.write_str("não achei um feed neste endereço"),
            Self::EmptyFeed => f.write_str("este feed está vazio"),
            Self::ChannelNotFound => f.write_str("não achei este canal no YouTube"),
            Self::Network(_) => f.write_str("não foi possível conectar ao site"),
        }
    }
}

impl Error for FeedError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidFeed(error) => Some(error),
            Self::Network(error) => Some(error),
            _ => None,
        }
    }
}

impl From<ParseFeedError> for FeedError {
    fn from(error: ParseFeedError) -> Self {
        Self::InvalidFeed(error)
    }
}
