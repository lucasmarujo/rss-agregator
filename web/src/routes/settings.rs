//! Página Configurações.

use askama::Template;

use super::{Page, render};

#[derive(Template)]
#[template(path = "settings.html")]
struct SettingsPage {
    current: &'static str,
}

pub async fn show() -> Page {
    render(SettingsPage {
        current: "settings",
    })
}
