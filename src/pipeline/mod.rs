//! Processamento dos itens: limpeza, repetidas, temas e nota.

mod article;
mod link;
mod preview;
mod score;
mod similar;
mod text;
mod topic;

pub use article::Article;
pub use preview::{Preview, preview};
pub use score::{Score, Signals};
pub use similar::{TitleIndex, WINDOW as SIMILAR_WINDOW};
pub use topic::TopicMatcher;
