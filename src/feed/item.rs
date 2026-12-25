//! Item comum do núcleo: todo adaptador traduz a plataforma dele para cá.

/// Uma publicação como veio da fonte.
///
/// Os textos ainda não são confiáveis e podem ter HTML. Quem limpa é o `pipeline`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedItem {
    /// Identificador do item dentro da fonte.
    pub external_id: String,
    /// Endereço da publicação, sempre `http` ou `https`.
    pub url: String,
    /// Alguns feeds, como os de microblog, não têm título.
    pub title: Option<String>,
    pub summary: Option<String>,
    pub author: Option<String>,
    /// Endereço da imagem, sempre `http` ou `https`.
    pub image_url: Option<String>,
    /// Data da publicação, em segundos desde 1970 (UTC).
    pub published_at: Option<i64>,
}
