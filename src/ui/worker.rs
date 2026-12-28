//! Thread de trabalho: busca as notícias e é a única que usa o banco.
//!
//! A janela fica em outra thread, então ela nunca espera pela rede nem pelo banco.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::thread;

use rusqlite::Connection;
use tokio::sync::mpsc;
use tokio::task::LocalSet;

use super::view::View;
use crate::feed::Fetcher;
use crate::{scheduler, storage};

/// Quantos pedidos das janelas podem esperar na fila.
const MAX_WAITING: usize = 16;

/// Por onde as janelas falam com a thread de trabalho.
pub struct Worker {
    opened: mpsc::Sender<String>,
}

impl Worker {
    /// Começa a coleta. `show` recebe o que mostrar, só quando algo muda.
    pub fn start(
        fetcher: Fetcher,
        connection: Connection,
        show: impl FnMut(View) + Send + 'static,
    ) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (opened, links) = mpsc::channel(MAX_WAITING);
        thread::Builder::new()
            .name("worker".into())
            .spawn(move || {
                let connection = Rc::new(RefCell::new(connection));
                let screen = Rc::new(RefCell::new(Screen::new(show)));
                // O que já está no banco aparece logo, antes da primeira busca.
                screen
                    .borrow_mut()
                    .update(&connection.borrow(), scheduler::unix_now());

                let tasks = LocalSet::new();
                tasks.spawn_local(mark_opened(
                    links,
                    Rc::clone(&connection),
                    Rc::clone(&screen),
                ));
                tasks.block_on(
                    &runtime,
                    scheduler::run(&fetcher, &connection, |connection, now| {
                        screen.borrow_mut().update(connection, now);
                    }),
                );
            })?;
        Ok(Self { opened })
    }

    /// Avisa que a pessoa abriu a notícia deste link. Nunca espera.
    pub fn mark_opened(&self, link: String) {
        if let Err(error) = self.opened.try_send(link) {
            // Sem o link: os logs não guardam o que a pessoa lê.
            let reason = match error {
                mpsc::error::TrySendError::Full(_) => "fila cheia",
                mpsc::error::TrySendError::Closed(_) => "a coleta parou",
            };
            tracing::error!(reason, "a notícia aberta não foi marcada");
        }
    }
}

/// Marca cada notícia aberta e atualiza as janelas.
async fn mark_opened<F: FnMut(View)>(
    mut links: mpsc::Receiver<String>,
    connection: Rc<RefCell<Connection>>,
    screen: Rc<RefCell<Screen<F>>>,
) {
    while let Some(link) = links.recv().await {
        let connection = connection.borrow();
        match storage::mark_opened(&connection, &link) {
            Ok(()) => screen
                .borrow_mut()
                .update(&connection, scheduler::unix_now()),
            Err(error) => tracing::error!(?error, "falha ao marcar a notícia aberta"),
        }
    }
}

/// Lembra o que as janelas mostram, para avisar só quando algo muda.
struct Screen<F> {
    show: F,
    shown: Option<View>,
}

impl<F: FnMut(View)> Screen<F> {
    fn new(show: F) -> Self {
        Self { show, shown: None }
    }

    fn update(&mut self, connection: &Connection, now: i64) {
        match View::read(connection, now) {
            Ok(view) if self.shown.as_ref() != Some(&view) => {
                self.shown = Some(view.clone());
                (self.show)(view);
            }
            Ok(_) => {}
            Err(error) => tracing::error!(?error, "falha ao ler as notícias para as janelas"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

    const LINK: &str = "https://example.com/a";

    fn database(date: i64) -> Connection {
        let connection = storage::open(Path::new(":memory:")).unwrap();
        connection
            .execute_batch(&format!(
                "INSERT INTO source (id, name, url, kind, origin, enabled)
                     VALUES (1, 'One', 'https://one.example', 'rss', 'usuario', 0);
                 INSERT INTO topic (id, name, weight) VALUES (50, 'High', 40);
                 INSERT INTO story (id, title, score, first_seen_at) VALUES (1, 'A', 65, {date});
                 INSERT INTO story_topic VALUES (1, 50);
                 INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
                     VALUES (1, 1, 'a', '{LINK}', 'A')"
            ))
            .unwrap();
        connection
    }

    #[test]
    fn tells_only_when_something_changes() {
        let connection = database(100);
        let mut shown = Vec::new();
        let mut screen = Screen::new(|view: View| shown.push(view));

        screen.update(&connection, 100);
        screen.update(&connection, 101);
        // Mesmo número, mas a idade na lista mudou.
        screen.update(&connection, 160);
        storage::mark_opened(&connection, LINK).unwrap();
        screen.update(&connection, 161);
        drop(screen);

        let numbers: Vec<_> = shown.iter().map(|view| view.new_stories).collect();
        assert_eq!(numbers, [1, 1, 0]);
    }

    #[test]
    fn an_opened_story_leaves_the_counter_right_away() {
        let (show, shown) = channel();
        let worker = Worker::start(
            Fetcher::for_tests(),
            database(scheduler::unix_now()),
            move |view: View| show.send(view.new_stories).unwrap(),
        )
        .unwrap();
        let next = || shown.recv_timeout(Duration::from_secs(5));
        assert_eq!(next(), Ok(1));

        worker.mark_opened(LINK.into());

        assert_eq!(next(), Ok(0));
    }
}
