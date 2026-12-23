//! Página Suas fontes.

use askama::Template;

use super::{Page, render};

#[derive(Template)]
#[template(path = "sources.html")]
struct SourcesPage {
    current: &'static str,
}

pub async fn show() -> Page {
    render(SourcesPage { current: "sources" })
}
