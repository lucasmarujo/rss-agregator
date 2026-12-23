//! Página Hoje. Por enquanto mostra só o nome do site.

use crate::config::SITE_NAME;

pub async fn show() -> &'static str {
    SITE_NAME
}
