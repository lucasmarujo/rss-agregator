//! Thread de trabalho: busca as notícias e é a única que usa o banco.
//!
//! A janela fica em outra thread, então ela nunca espera pela rede nem pelo banco.

use std::io;
use std::thread;

use rusqlite::Connection;

use crate::feed::Fetcher;
use crate::{scheduler, storage};

/// Começa a coleta. `show` recebe quantas notícias novas há, só quando o número muda.
pub fn start(
    fetcher: Fetcher,
    mut connection: Connection,
    show: impl FnMut(u32) + Send + 'static,
) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    thread::Builder::new()
        .name("worker".into())
        .spawn(move || {
            let mut update = counter(show);
            // O que já está no banco aparece logo, antes da primeira busca.
            update(&connection, scheduler::unix_now());
            runtime.block_on(scheduler::run(&fetcher, &mut connection, update));
        })?;
    Ok(())
}

/// Conta as notícias novas e avisa se o número mudou.
fn counter(mut show: impl FnMut(u32)) -> impl FnMut(&Connection, i64) {
    let mut shown = None;
    move |connection, now| match storage::count_new_stories(connection, now) {
        Ok(count) if shown != Some(count) => {
            shown = Some(count);
            show(count);
        }
        Ok(_) => {}
        Err(error) => tracing::error!(?error, "falha ao contar as notícias novas"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn tells_only_when_the_number_changes() {
        let connection = storage::open(Path::new(":memory:")).unwrap();
        connection
            .execute_batch(
                "INSERT INTO source (id, name, url, kind, origin)
                     VALUES (1, 'One', 'https://one.example', 'rss', 'usuario');
                 INSERT INTO story (id, title, score, first_seen_at) VALUES (1, 'A', 50, 100);
                 INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
                     VALUES (1, 1, 'a', 'https://example.com/a', 'A')",
            )
            .unwrap();
        let mut shown = Vec::new();
        let mut update = counter(|count| shown.push(count));

        update(&connection, 100);
        update(&connection, 160);
        connection
            .execute("UPDATE story SET state = 'aberta'", [])
            .unwrap();
        update(&connection, 220);
        update(&connection, 280);
        drop(update);

        assert_eq!(shown, [1, 0]);
    }
}
