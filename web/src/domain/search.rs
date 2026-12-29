/// O que a pessoa procura nas notícias dos últimos dias.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// As palavras, como a pessoa escreveu.
    pub text: String,
    /// Quantos dias para trás.
    pub days: u8,
    pub topic: Option<u64>,
    pub source: Option<u64>,
}

impl Search {
    /// Por quanto tempo uma notícia que ninguém salvou fica guardada.
    pub const MAX_DAYS: u8 = 30;

    /// Diz se a pessoa já escolheu algo. Sem isso, a página só mostra o campo.
    pub fn is_started(&self) -> bool {
        !self.text.is_empty()
            || self.days < Self::MAX_DAYS
            || self.topic.is_some()
            || self.source.is_some()
    }
}
