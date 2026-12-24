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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notify {
    All,
    Important,
    Never,
}

impl Notify {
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
    pub notify: Notify,
}
