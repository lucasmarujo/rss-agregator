use super::{Source, Topic};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub id: u64,
    pub title: String,
    pub summary: String,
    pub topic: Topic,
    pub source: Source,
    /// Endereço para ler na fonte.
    pub url: String,
    /// Data curta, como "há 1 h".
    pub published: String,
}
