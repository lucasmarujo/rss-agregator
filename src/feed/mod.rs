//! Coleta das fontes, com um adaptador por plataforma (RSS, YouTube, X e GitHub).

mod adapter;
mod address;
pub mod discover;
pub mod error;
#[cfg(test)]
pub(crate) mod fake_site;
pub mod fetch;
pub mod hackernews;
pub mod item;
pub mod rss;
pub mod youtube;

pub use adapter::Adapter;
pub use error::FeedError;
pub use fetch::{Fetched, Fetcher, Validators};
pub use item::FeedItem;
pub use youtube::{YouTubeFeed, YouTubeLink};
