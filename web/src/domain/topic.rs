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

/// Os temas que já vêm prontos, em português e em inglês.
const READY: [(&str, &str); 6] = [
    ("Modelos", "Models"),
    ("Agentes", "Agents"),
    ("Ferramentas de código", "Coding tools"),
    ("Pesquisa", "Research"),
    ("Negócios", "Business"),
    ("Segurança e leis", "Safety and law"),
];

impl Topic {
    pub const MAX_WEIGHT: u8 = 40;
    /// Peso de um tema que a pessoa ainda não ajustou, igual ao da coleta.
    pub const INITIAL_WEIGHT: u8 = 30;

    /// O nome no idioma da página, se o tema for um dos prontos. Os da pessoa ficam como ela escreveu.
    pub fn shown_name(&self) -> &str {
        READY
            .iter()
            .find(|(portuguese, english)| self.name == *portuguese || self.name == *english)
            .map_or(&self.name, |(portuguese, english)| t(portuguese, english))
    }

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
    use crate::lang::Lang;

    #[test]
    fn ready_topics_follow_the_language() {
        let topic = |name: &str| Topic {
            id: 1,
            name: name.into(),
            keywords: Vec::new(),
            weight: Topic::INITIAL_WEIGHT,
            enabled: true,
        };
        let english = |name: &str| Lang::English.run(|| topic(name).shown_name().to_owned());
        assert_eq!(topic("Modelos").shown_name(), "Modelos");
        assert_eq!(english("Modelos"), "Models");
        // Quem salva o tema com o site em inglês grava o nome em inglês.
        assert_eq!(topic("Models").shown_name(), "Modelos");
        assert_eq!(english("Robótica"), "Robótica");
    }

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
