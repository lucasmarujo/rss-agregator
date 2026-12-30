use super::{Source, SourceKind, Topic};

/// Parte do resumo mostrado na página da notícia. Nunca é o texto completo da matéria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// Subtítulo do site, que já vem no idioma da página.
    Label(String),
    /// Subtítulo da própria notícia.
    Heading(String),
    Paragraph(String),
    Quote(String),
    List(Vec<String>),
}

/// Um número de destaque, como "Até 40%", e o que ele quer dizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figure {
    pub value: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Article {
    pub id: u64,
    pub title: String,
    pub summary: String,
    /// Uma frase a mais, que aparece na manchete do Jornal.
    pub detail: Option<String>,
    /// Vazio quando nenhuma palavra dos temas aparece na notícia.
    pub topic: Option<Topic>,
    pub source: Source,
    /// Endereço para ler na fonte.
    pub url: String,
    pub author: Option<String>,
    /// Endereço da foto, no site da fonte.
    pub image: Option<String>,
    /// Data curta, como "há 1 h".
    pub published: String,
    /// Data completa, quando a fonte informa.
    pub published_full: Option<String>,
    /// Vazio enquanto a página da notícia não foi lida, ou se ela não abriu.
    pub blocks: Vec<Block>,
    /// A fonte só mostra a notícia inteira para quem assina.
    pub partial: bool,
    /// Aparecem na notícia aberta do Jornal.
    pub figures: Vec<Figure>,
}

impl Article {
    /// Tudo que vem de um canal do YouTube é vídeo.
    pub fn is_video(&self) -> bool {
        self.source.kind == SourceKind::Youtube
    }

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

/// De quantas em quantas notícias as sem foto descem.
const PHOTO_GROUP: usize = 6;
/// Até onde procurar uma manchete com descrição.
const LEAD_CHOICES: usize = 3;

/// Põe as notícias com foto na frente dentro de cada grupo.
/// Assim, as sem foto descem um pouco, mas não vão todas para o fim da lista.
pub fn photos_first(articles: &mut [Article]) {
    for group in articles.chunks_mut(PHOTO_GROUP) {
        // A ordenação mantém a ordem de quem empata.
        group.sort_by_key(|article| article.image.is_none());
    }
}

/// Tira a manchete da lista: a primeira que tem descrição, se houver uma no começo.
pub fn take_lead(articles: &mut Vec<Article>) -> Option<Article> {
    let lead = articles
        .iter()
        .take(LEAD_CHOICES)
        .position(|article| !article.summary.is_empty())
        .unwrap_or(0);
    (!articles.is_empty()).then(|| articles.remove(lead))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{FeedRepository, SampleFeed};

    fn story(id: u64, photo: bool, summary: &str) -> Article {
        let sample = SampleFeed::new().article(1, 1).unwrap().unwrap();
        Article {
            id,
            summary: summary.into(),
            image: photo.then(|| "foto".into()),
            ..sample
        }
    }

    #[test]
    fn stories_without_a_photo_go_down_but_not_to_the_end() {
        let mut articles: Vec<_> = (1..=9).map(|id| story(id, id % 3 != 1, "")).collect();
        photos_first(&mut articles);
        let ids: Vec<_> = articles.iter().map(|article| article.id).collect();
        assert_eq!(ids, [2, 3, 5, 6, 1, 4, 8, 9, 7]);
    }

    #[test]
    fn lead_has_a_summary_when_one_of_the_first_has() {
        let mut articles = vec![story(1, true, ""), story(2, true, "texto")];
        assert_eq!(take_lead(&mut articles).unwrap().id, 2);
        assert_eq!(take_lead(&mut articles).unwrap().id, 1);
        assert_eq!(take_lead(&mut articles), None);
    }
}
