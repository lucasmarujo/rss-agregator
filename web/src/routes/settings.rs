//! Página Configurações.

use askama::Template;
use axum::Extension;
use rss_agregator::storage::Account;

use super::{Page, render};

#[derive(Template)]
#[template(path = "settings.html")]
struct SettingsPage {
    current: &'static str,
    /// Vazio quando o site roda sem login.
    account: Option<Account>,
}

pub async fn show(account: Option<Extension<Account>>) -> Page {
    render(SettingsPage {
        current: "settings",
        account: account.map(|Extension(account)| account),
    })
}
