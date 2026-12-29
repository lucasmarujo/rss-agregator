use serde::Deserialize;

use super::{Notify, Topic};

const MAX_NAME: usize = 80;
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
            name: check_name(&self.name)?,
            ..self
        })
    }
}

impl TopicForm {
    pub fn check(self) -> Result<Self, &'static str> {
        let name = check_name(&self.name)?;
        let keywords: Vec<_> = self.keywords.iter().map(|word| one_line(word)).collect();
        // Uma palavra só de sinais nunca combinaria com notícia nenhuma.
        if keywords.is_empty() || !keywords.iter().all(|word| has_letters(word)) {
            return Err("Escreva pelo menos uma palavra, com letras ou números.");
        }
        if keywords.len() > MAX_KEYWORDS {
            return Err("São palavras demais. O máximo é 30 por tema.");
        }
        if keywords
            .iter()
            .any(|word| word.chars().count() > MAX_KEYWORD)
        {
            return Err("Uma das palavras é comprida demais. O máximo é 60 letras.");
        }
        Ok(Self {
            name,
            keywords,
            weight: check_weight(self.weight)?,
        })
    }
}

pub fn check_weight(weight: u8) -> Result<u8, &'static str> {
    if weight > Topic::MAX_WEIGHT {
        return Err("O peso vai de 0 a 40.");
    }
    Ok(weight)
}

fn check_name(name: &str) -> Result<String, &'static str> {
    let name = one_line(name);
    if !has_letters(&name) {
        return Err("Escreva um nome, com letras ou números.");
    }
    if name.chars().count() > MAX_NAME {
        return Err("O nome é comprido demais. O máximo é 80 letras.");
    }
    Ok(name)
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn has_letters(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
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
