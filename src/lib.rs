//! RSS Agregator: coleta, processamento, banco, avisos e janelas.

pub mod age;
pub mod config;
pub mod feed;
pub mod form;
pub mod mcp;
pub mod notify;
pub mod pipeline;
#[cfg(feature = "desktop")]
pub mod platform;
pub mod scheduler;
pub mod storage;
pub mod terminal;
#[cfg(feature = "desktop")]
pub mod ui;
