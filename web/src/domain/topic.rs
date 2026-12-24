/// Assunto que o leitor acompanha, achado pelas palavras-chave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub id: u64,
    pub name: String,
    pub keywords: Vec<String>,
}

impl Topic {
    /// Junta as palavras numa frase: "agent, MCP ou tool use".
    pub fn keywords_text(&self) -> String {
        match self.keywords.as_slice() {
            [] => String::new(),
            [only] => only.clone(),
            [rest @ .., last] => format!("{} ou {last}", rest.join(", ")),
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
