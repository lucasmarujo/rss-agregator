//! Coleta das notícias e do que falta nelas, numa thread separada das páginas.

use std::cell::RefCell;
use std::error::Error;
use std::thread;

use rss_agregator::feed::Fetcher;
use rss_agregator::scheduler;
use rusqlite::Connection;
use tokio::sync::oneshot;

/// Começa a coleta, que roda para sempre. O canal devolvido só fecha se ela parar por um defeito.
pub fn start(connection: Connection) -> Result<oneshot::Receiver<()>, Box<dyn Error>> {
    let fetcher = Fetcher::new()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (alive, stopped) = oneshot::channel();
    thread::Builder::new()
        .name("collector".into())
        .spawn(move || {
            let _alive: oneshot::Sender<()> = alive;
            let connection = RefCell::new(connection);
            runtime.block_on(async {
                tokio::join!(
                    scheduler::run(&fetcher, &connection, |_, _| {}),
                    scheduler::run_pages(&fetcher, &connection),
                )
            });
        })?;
    Ok(stopped)
}
