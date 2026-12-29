//! Comandos digitados no terminal.

use std::error::Error;
use std::io::{BufRead, Write};

use rusqlite::Connection;

use crate::feed::Fetcher;
use crate::pipeline::preview;
use crate::storage::{self, MAX_SOURCES, SavedSource, SourceChoices};

const DAY: i64 = 24 * 60 * 60;

/// Mostra o que a fonte traz e só salva se a pessoa confirmar.
pub async fn add_source(
    fetcher: &Fetcher,
    connection: &mut Connection,
    account_id: i64,
    link: &str,
    now: i64,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let preview = preview(fetcher, link, now).await?;

    writeln!(output, "{}", preview.source.name)?;
    writeln!(output, "{}\n", preview.source.url)?;
    writeln!(output, "Últimos itens:")?;
    for article in &preview.articles {
        let age = age(article.published_at, now);
        writeln!(output, "- {} ({age})", article.title)?;
    }
    write!(output, "\nAdicionar esta fonte? [s/N] ")?;
    output.flush()?;

    let mut answer = String::new();
    input.read_line(&mut answer)?;
    if !matches!(answer.trim().to_lowercase().as_str(), "s" | "sim") {
        writeln!(output, "Nada foi salvo.")?;
        return Ok(());
    }
    let choices = SourceChoices {
        name: preview.source.name.clone(),
        notify_level: "importante".into(),
        hide_shorts: false,
        topic_ids: Vec::new(),
    };
    match storage::follow_new_source(connection, account_id, &preview.source, &choices)? {
        SavedSource::Done(_) => writeln!(output, "Fonte adicionada.")?,
        SavedSource::AlreadyFollowed => writeln!(output, "Esta fonte já está na lista.")?,
        SavedSource::Full => writeln!(output, "A lista já tem {MAX_SOURCES} fontes.")?,
        SavedSource::Unknown => writeln!(output, "Esta fonte não existe mais.")?,
    }
    Ok(())
}

fn age(published_at: Option<i64>, now: i64) -> String {
    match published_at.map(|date| (now - date) / DAY) {
        None => "sem data".into(),
        Some(..=0) => "nas últimas 24 horas".into(),
        Some(1) => "há 1 dia".into(),
        Some(days) => format!("há {days} dias"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::feed::fake_site::{block_on, reply, serve};

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn saves_only_after_the_person_confirms() {
        let mut connection = storage::open(Path::new(":memory:")).unwrap();
        let account = storage::local_account(&mut connection, NOW).unwrap();
        let url = serve(|_, _| {
            let feed = r#"<rss version="2.0"><channel><title>Blog</title>
                <item><title>First post</title><link>/a</link></item></channel></rss>"#;
            reply("200 OK", "", feed.as_bytes())
        });
        let mut answer = |text: &str| {
            let mut output = Vec::new();
            block_on(add_source(
                &Fetcher::for_tests(),
                &mut connection,
                account,
                url.as_str(),
                NOW,
                &mut text.as_bytes(),
                &mut output,
            ))
            .unwrap();
            let sources: i64 = connection
                .query_row("SELECT count(*) FROM account_source", [], |row| row.get(0))
                .unwrap();
            (String::from_utf8(output).unwrap(), sources)
        };

        for no in ["", "\n", "n\n", "talvez\n"] {
            let (output, sources) = answer(no);
            assert!(output.contains("- First post (sem data)"), "{output}");
            assert!(output.ends_with("Nada foi salvo.\n"), "{output}");
            assert_eq!(sources, 0);
        }

        let (output, sources) = answer("S\r\n");
        assert!(output.ends_with("Fonte adicionada.\n"), "{output}");
        assert_eq!(sources, 1);

        let (output, sources) = answer("sim\n");
        assert!(output.ends_with("já está na lista.\n"), "{output}");
        assert_eq!(sources, 1);
    }

    #[test]
    fn tells_how_old_an_item_is() {
        assert_eq!(age(Some(NOW - 5), NOW), "nas últimas 24 horas");
        assert_eq!(age(Some(NOW - DAY), NOW), "há 1 dia");
        assert_eq!(age(Some(NOW - 3 * DAY), NOW), "há 3 dias");
    }
}
