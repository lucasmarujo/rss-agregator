//! Coleta das fontes, com um adaptador por plataforma (RSS, YouTube, X e GitHub).

mod address;
pub mod error;
#[cfg(test)]
pub(crate) mod fake_site;
pub mod fetch;
pub mod item;
pub mod rss;

pub use error::FeedError;
pub use fetch::{Fetched, Fetcher, Validators};
pub use item::FeedItem;
