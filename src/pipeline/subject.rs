//! Descobre se um texto fala de IA, para filtrar as fontes que misturam assuntos.

use std::sync::LazyLock;

use super::TopicMatcher;

/// Basta um destes termos. Na dúvida, a notícia passa.
const TERMS: [&str; 21] = [
    "AI",
    "IA",
    "artificial intelligence",
    "inteligência artificial",
    "machine learning",
    "agentic",
    "coding agent",
    "LLM",
    "GPT",
    "ChatGPT",
    "OpenAI",
    "Codex",
    "Copilot",
    "Anthropic",
    "Claude",
    "Gemini",
    "DeepMind",
    "Llama",
    "Qwen",
    "Mistral",
    "DeepSeek",
];

static MATCHER: LazyLock<TopicMatcher> =
    LazyLock::new(|| TopicMatcher::new(TERMS.map(|term| (0, term.to_owned()))));

/// Diz se algum dos textos tem um termo de IA.
pub fn is_about_ai(texts: &[&str]) -> bool {
    !MATCHER.find(texts).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_ai_in_the_title_or_in_the_summary() {
        for texts in [
            ["Why AI is hard", ""],
            ["llm-anthropic 0.32", ""],
            ["Running LLMs at home", ""],
            [
                "Pelican Christmas carols",
                "I had Claude create this scene.",
            ],
            ["Regulação da inteligencia artificial", ""],
            ["O futuro da IA", ""],
            [
                "Endings and Beginnings",
                "The state of agentic engineering.",
            ],
            ["Technical debt", "Since I started using coding agents"],
        ] {
            assert!(is_about_ai(&texts), "{texts:?}");
        }
    }

    #[test]
    fn refuses_other_subjects() {
        for texts in [
            ["asgi-gzip 0.4", "Imitates gzip compression from Starlette."],
            ["Datasette Files", "Adds file storage to Datasette."],
            ["Said the maid", "It rained in Dubai."],
            ["", ""],
        ] {
            assert!(!is_about_ai(&texts), "{texts:?}");
        }
    }
}
