use serde::Deserialize;

/// Que tipo de endereço a fonte tem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Youtube,
    Feed,
}

impl SourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Youtube => "Canal do YouTube",
            Self::Feed => "RSS",
        }
    }
}

/// Quando a fonte pode mandar um aviso para o computador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notify {
    All,
    Important,
    Never,
}

impl Notify {
    pub const EVERY: [Self; 3] = [Self::All, Self::Important, Self::Never];

    /// Valor usado no formulário.
    pub fn value(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Important => "important",
            Self::Never => "never",
        }
    }

    /// Texto da escolha no formulário.
    pub fn option(self) -> &'static str {
        match self {
            Self::All => "De tudo",
            Self::Important => "Só o importante",
            Self::Never => "Nunca",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Avisa de tudo",
            Self::Important => "Avisa só o importante",
            Self::Never => "Só na lista",
        }
    }
}

/// De onde a notícia vem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: u64,
    pub name: String,
    pub kind: SourceKind,
    /// Endereço sem "https://".
    pub link: String,
    pub notify: Notify,
    pub topic_ids: Vec<u64>,
    /// Só vale para canais do YouTube.
    pub shorts: bool,
    /// As notícias dela não aparecem até a pessoa retomar.
    pub paused: bool,
}

/// Uma fonte pronta, para seguir com um clique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadySource {
    pub id: u64,
    pub name: String,
}
