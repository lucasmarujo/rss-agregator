//! Escolha do leitor de cada fonte.

use reqwest::Url;

use super::{FeedError, FeedItem, hackernews, rss};

/// Os adaptadores que já existem. Cada um traduz uma plataforma para [`FeedItem`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adapter {
    Rss,
    HackerNews,
    YouTube,
}

impl Adapter {
    /// Acha o adaptador pelo nome guardado no banco, na coluna `kind`.
    pub fn from_kind(kind: &str) -> Option<Self> {
        match kind {
            "rss" => Some(Self::Rss),
            "hackernews" => Some(Self::HackerNews),
            "youtube" => Some(Self::YouTube),
            _ => None,
        }
    }

    /// Nome para guardar no banco, na coluna `kind`.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Rss => "rss",
            Self::HackerNews => "hackernews",
            Self::YouTube => "youtube",
        }
    }

    /// Lê os itens de uma resposta. `url` é o endereço de onde ela veio.
    pub fn parse(self, bytes: &[u8], url: &Url) -> Result<Vec<FeedItem>, FeedError> {
        match self {
            Self::Rss | Self::YouTube => rss::parse(bytes, url),
            Self::HackerNews => hackernews::parse(bytes),
        }
    }
}
