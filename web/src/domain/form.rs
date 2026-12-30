use rss_agregator::form::{check_name, has_letters, one_line};
use serde::Deserialize;

use super::{Notify, Topic};
use crate::t;

const MAX_KEYWORDS: usize = 30;
const MAX_KEYWORD: usize = 60;

/// O que a pessoa escolheu para uma fonte.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SourceForm {
    pub name: String,
    pub topics: Vec<i64>,
    pub notify: Notify,
    pub shorts: bool,
}

/// O que a pessoa escolheu para um tema.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TopicForm {
    pub name: String,
    pub keywords: Vec<String>,
    pub weight: u8,
}

/// Confere o que chegou do navegador. O erro é o texto que a pessoa lê.
impl SourceForm {
    pub fn check(self) -> Result<Self, &'static str> {
        Ok(Self {
            name: read_name(&self.name)?,
            ..self
        })
    }
}

impl TopicForm {
    pub fn check(self) -> Result<Self, &'static str> {
        let name = read_name(&self.name)?;
        let keywords: Vec<_> = self.keywords.iter().map(|word| one_line(word)).collect();
        // Uma palavra só de sinais nunca combinaria com notícia nenhuma.
        if keywords.is_empty() || !keywords.iter().all(|word| has_letters(word)) {
            return Err(t(
                "Escreva pelo menos uma palavra, com letras ou números.",
                "Write at least one word, with letters or numbers.",
            ));
        }
        if keywords.len() > MAX_KEYWORDS {
            return Err(t(
                "São palavras demais. O máximo é 30 por tema.",
                "That is too many words. The limit is 30 per topic.",
            ));
        }
        if keywords
            .iter()
            .any(|word| word.chars().count() > MAX_KEYWORD)
        {
            return Err(t(
                "Uma das palavras é comprida demais. O máximo é 60 letras.",
                "One of the words is too long. The limit is 60 characters.",
            ));
        }
        Ok(Self {
            name,
            keywords,
            weight: check_weight(self.weight)?,
        })
    }
}

/// Confere o nome. O motivo vem do núcleo em português.
fn read_name(name: &str) -> Result<String, &'static str> {
    check_name(name).map_err(|reason| {
        let english = if has_letters(name) {
            "The name is too long. The limit is 80 characters."
        } else {
            "Write a name, with letters or numbers."
        };
        t(reason, english)
    })
}

pub fn check_weight(weight: u8) -> Result<u8, &'static str> {
    if weight > Topic::MAX_WEIGHT {
        return Err(t("O peso vai de 0 a 40.", "The weight goes from 0 to 40."));
    }
    Ok(weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn topic(name: &str, keywords: &[&str], weight: u8) -> Result<TopicForm, &'static str> {
        TopicForm {
            name: name.into(),
            keywords: keywords.iter().map(|word| word.to_string()).collect(),
            weight,
        }
        .check()
    }

    #[test]
    fn cleans_the_spaces() {
        let form = topic("  Meu \n tema ", &[" tool   use ", "C++"], 40).unwrap();
        assert_eq!(form.name, "Meu tema");
        assert_eq!(form.keywords, ["tool use", "C++"]);
    }

    #[test]
    fn refuses_what_does_not_fit() {
        let long = "a".repeat(81);
        let many = vec!["a"; 31];
        for result in [
            topic(" ", &["a"], 1),
            topic("--", &["a"], 1),
            topic(&long, &["a"], 1),
            topic("a", &[], 1),
            topic("a", &["a", " , "], 1),
            topic("a", &[&long[..61]], 1),
            topic("a", &many, 1),
            topic("a", &["a"], 41),
        ] {
            assert!(result.is_err(), "{result:?}");
        }
        assert!(topic(&long[..80], &["a"; 30], 0).is_ok());
    }
}
