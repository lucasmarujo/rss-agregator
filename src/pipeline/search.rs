//! Compara notícias com o que a pessoa escreveu na busca.

use super::topic::without_accent;

/// As palavras de uma busca. Elas podem estar em qualquer ordem e no meio de outra palavra.
///
/// Segue a mesma regra do campo da página Hoje, em `web/ts/text.ts`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchTerms(Vec<String>);

impl SearchTerms {
    pub fn new(text: &str) -> Self {
        Self(fold(text).split_whitespace().map(str::to_owned).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Diz se todas as palavras aparecem no texto. Sem palavras, qualquer texto serve.
    pub fn matches(&self, text: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        let text = fold(text);
        self.0.iter().all(|word| text.contains(word))
    }
}

/// Tira maiúsculas e acentos, inclusive os que vêm como um sinal separado da letra.
fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for letter in text.chars() {
        // A maioria das letras não tem acento, e a busca lê muitas notícias de uma vez.
        if letter.is_ascii() {
            folded.push(letter.to_ascii_lowercase());
        } else if !('\u{300}'..='\u{36f}').contains(&letter) {
            folded.extend(letter.to_lowercase().map(without_accent));
        }
    }
    folded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_word_in_any_order() {
        for (search, text) in [
            ("negocios", "Negócios da IA"),
            ("NEGÓCIOS", "negocios"),
            ("seguranca", "Seguranc\u{327}a"),
            ("  claude   novo ", "O novo modelo Claude"),
            ("agent", "Building agents"),
            ("100%", "É 100% grátis"),
            ("", "Qualquer coisa"),
        ] {
            assert!(SearchTerms::new(search).matches(text), "{search} / {text}");
        }
        assert!(!SearchTerms::new("claude gemini").matches("Só o Claude"));
        assert!(!SearchTerms::new("100%").matches("São 1000 agentes"));
        assert!(SearchTerms::new(" \n ").is_empty());
    }
}
