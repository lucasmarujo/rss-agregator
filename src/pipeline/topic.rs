//! Descobre os temas de um texto pelas palavras de cada tema.

/// Temas prontos para comparar com muitos textos.
#[derive(Debug, Default)]
pub struct TopicMatcher {
    /// O `id` do tema e as palavras de cada termo dele.
    terms: Vec<(i64, Vec<String>)>,
}

impl TopicMatcher {
    /// Recebe pares de `id` do tema e termo. Um termo pode ter várias palavras.
    pub fn new(terms: impl IntoIterator<Item = (i64, String)>) -> Self {
        let mut terms: Vec<_> = terms
            .into_iter()
            .map(|(topic, term)| (topic, words(&term)))
            // Um termo só de pontuação combinaria com tudo.
            .filter(|(_, term)| !term.is_empty())
            .collect();
        terms.sort();
        Self { terms }
    }

    /// Devolve os temas que aparecem em algum dos textos, sem repetir.
    pub fn find(&self, texts: &[&str]) -> Vec<i64> {
        let texts: Vec<_> = texts.iter().map(|text| words(text)).collect();
        let mut found: Vec<i64> = self
            .terms
            .iter()
            .filter(|(_, term)| texts.iter().any(|text| contains(text, term)))
            .map(|(topic, _)| *topic)
            .collect();
        // Os termos já estão em ordem de tema.
        found.dedup();
        found
    }
}

fn contains(text: &[String], term: &[String]) -> bool {
    text.windows(term.len())
        .any(|part| part.iter().zip(term).all(|(word, term)| same(word, term)))
}

/// Aceita também o plural com `s`, como em `agents` e `modelos`.
fn same(word: &str, term: &str) -> bool {
    word.strip_prefix(term)
        .is_some_and(|end| end.is_empty() || end == "s")
}

/// Separa as palavras, sem maiúsculas nem acentos. `C++` e `C#` contam como palavras.
pub(super) fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '+' | '#')))
        // O `#` do começo é de hashtag.
        .map(|word| word.trim_start_matches(['+', '#']))
        .filter(|word| !word.is_empty())
        .map(|word| {
            word.chars()
                .flat_map(char::to_lowercase)
                .map(without_accent)
                .collect()
        })
        .collect()
}

fn without_accent(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(term: &str, text: &str) -> bool {
        !TopicMatcher::new([(1, term.to_owned())])
            .find(&[text])
            .is_empty()
    }

    #[test]
    fn finds_whole_words_in_any_form() {
        for (term, text) in [
            ("GPT", "Meet GPT-6.3 today"),
            ("gpt", "GPT"),
            ("agent", "Building agents, step by step"),
            ("Claude Code", "What's new in claude-code 2"),
            ("tool use", "Better tool\nuse"),
            ("segurança", "SEGURANCA em primeiro lugar"),
            ("regulacao", "Regulação da IA"),
            ("C++", "Modern C++ tips"),
            ("AI", "#AI news"),
        ] {
            assert!(matches(term, text), "{term} / {text}");
        }
    }

    #[test]
    fn ignores_parts_of_other_words() {
        for (term, text) in [
            ("IDE", "A new idea to provide video"),
            ("GPT", "ChatGPT"),
            ("C", "C++ and C#"),
            ("Claude Code", "Claude writes code"),
            ("agent", "agentss"),
            ("model", ""),
            ("", "anything"),
            ("--", "a -- b"),
        ] {
            assert!(!matches(term, text), "{term} / {text}");
        }
    }

    #[test]
    fn returns_each_topic_once() {
        let matcher = TopicMatcher::new(
            [(2, "paper"), (1, "GPT"), (2, "benchmark"), (3, "funding")]
                .map(|(topic, term)| (topic, term.to_owned())),
        );

        assert_eq!(matcher.find(&["GPT paper", "a benchmark"]), [1, 2]);
        assert!(matcher.find(&["nothing"]).is_empty());
        assert!(TopicMatcher::default().find(&["GPT"]).is_empty());
    }

    #[test]
    fn does_not_join_words_of_different_texts() {
        let matcher = TopicMatcher::new([(1, "tool use".to_owned())]);

        assert!(matcher.find(&["A new tool", "Use it"]).is_empty());
    }
}
