//! Processamento dos itens: limpeza, repetidas, temas e nota.

mod article;
mod digest;
mod link;
mod page;
mod preview;
mod score;
mod search;
mod similar;
mod subject;
mod text;
mod topic;

pub use article::Article;
pub use digest::{Digest, Section, page_digest};
pub use page::page_summary;
pub use preview::{Preview, preview};
pub use score::{MIN_COUNTED_SCORE, SUMMARY_PENALTY, Score, Signals};
pub use search::SearchTerms;
pub use similar::{TitleIndex, WINDOW as SIMILAR_WINDOW};
pub use subject::is_about_ai;
pub use topic::{TopicMatcher, same_words};
