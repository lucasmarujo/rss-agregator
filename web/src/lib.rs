//! Site do RSS Agregator: rotas, páginas e dados que elas mostram.

pub mod auth;
pub mod collector;
pub mod config;
pub mod data;
pub mod domain;
pub mod error;
pub mod lang;
pub mod routes;

pub use lang::t;
