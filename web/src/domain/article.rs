use super::{Source, Topic};

/// Parte do resumo mostrado na página da notícia. Nunca é o texto completo da matéria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading(String),
    Paragraph(String),
    Quote(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub id: u64,
    pub title: String,
    pub summary: String,
    /// Uma frase a mais, que aparece na manchete do Jornal.
    pub detail: Option<String>,
    pub topic: Topic,
    pub source: Source,
    /// Endereço para ler na fonte.
    pub url: String,
    pub author: Option<String>,
    /// Data curta, como "há 1 h".
    pub published: String,
    /// Data completa, quando a fonte informa.
    pub published_full: Option<String>,
    pub blocks: Vec<Block>,
}

impl Article {
    /// Quem escreveu e onde: "Yuri Hildebrand, Tecnoblog".
    pub fn byline(&self) -> String {
        match &self.author {
            Some(author) => format!("{author}, {}", self.source.name),
            None => self.source.name.clone(),
        }
    }

    pub fn date(&self) -> &str {
        self.published_full.as_deref().unwrap_or(&self.published)
    }
}
