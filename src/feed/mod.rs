//! Coleta das fontes, com um adaptador por plataforma (RSS, YouTube, X e GitHub).

pub mod error;
pub mod item;
pub mod rss;

pub use error::FeedError;
pub use item::FeedItem;
