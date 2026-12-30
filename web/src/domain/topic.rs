use crate::t;

/// Assunto que o leitor acompanha, achado pelas palavras-chave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub id: u64,
    pub name: String,
    pub keywords: Vec<String>,
    /// Quanto o tema conta na escolha das notícias, de 0 a [`Topic::MAX_WEIGHT`].
    pub weight: u8,
    /// Desligado, ele não conta na escolha das notícias.
    pub enabled: bool,
}

impl Topic {
    pub const MAX_WEIGHT: u8 = 40;
    /// Peso de um tema que a pessoa ainda não ajustou, igual ao da coleta.
    pub const INITIAL_WEIGHT: u8 = 30;

    /// Junta as palavras numa frase: "agent, MCP ou tool use".
    pub fn keywords_text(&self) -> String {
        match self.keywords.as_slice() {
            [] => String::new(),
            [only] => only.clone(),
            [rest @ .., last] => format!("{} {} {last}", rest.join(", "), t("ou", "or")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_keywords_as_a_sentence() {
        let text = |words: &[&str]| {
            Topic {
                id: 1,
                name: "Tema".into(),
                keywords: words.iter().map(|word| word.to_string()).collect(),
                weight: Topic::INITIAL_WEIGHT,
                enabled: true,
            }
            .keywords_text()
        };
        assert_eq!(text(&[]), "");
        assert_eq!(text(&["paper"]), "paper");
        assert_eq!(
            text(&["agent", "MCP", "tool use"]),
            "agent, MCP ou tool use"
        );
    }
}
