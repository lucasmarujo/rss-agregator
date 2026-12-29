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

use super::view::{CardView, SourcesView, View};
use crate::feed::Fetcher;
use crate::notify::QuietHours;
use crate::platform;
use crate::scheduler;
use crate::storage::{self, CardAction, SavedSource, StorageError};

/// Quantos pedidos das janelas podem esperar na fila.
const MAX_WAITING: usize = 16;

/// O que a thread de trabalho manda para as janelas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A pílula e a lista mudaram.
    Changed(View),
    /// Uma notícia importante, para mostrar agora.
    Card(CardView),
    /// As fontes, quando a janela pede ou depois de uma mudança feita nela.
    Sources(SourcesView),
}

/// O que a pessoa fez numa janela. Os textos são o link da notícia, e os números, a fonte.
enum Command {
    MarkOpened(String),
    ActOnCard(String, CardAction),
    MovePill(i32, i32),
    ReadSources,
    UseSource(i64, bool),
}

/// Por onde as janelas falam com a thread de trabalho.
pub struct Worker {
    commands: mpsc::Sender<Command>,
}

impl Worker {
    /// Começa a coleta para a conta deste computador. `show` recebe o que mostrar, só quando há algo diferente.
    pub fn start(
        fetcher: Fetcher,
        connection: Connection,
        account_id: i64,
        show: impl FnMut(Event) + Send + 'static,
    ) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let (commands, waiting) = mpsc::channel(MAX_WAITING);
        thread::Builder::new()
            .name("worker".into())
            .spawn(move || {
                let connection = Rc::new(RefCell::new(connection));
                let screen = Rc::new(RefCell::new(Screen::new(account_id, show)));
                // O que já está no banco aparece logo, antes da primeira busca.
                screen
                    .borrow_mut()
                    .refresh(&mut connection.borrow_mut(), scheduler::unix_now());

                let tasks = LocalSet::new();
                tasks.spawn_local(obey(waiting, Rc::clone(&connection), Rc::clone(&screen)));
                tasks.block_on(
                    &runtime,
                    scheduler::run(&fetcher, &connection, |connection, now| {
                        let mut screen = screen.borrow_mut();
                        screen.refresh(connection, now);
                        // Em tela cheia, a notícia espera: aparece quando a pessoa sair.
                        if platform::can_show_card() {
                            screen.show_card(connection, now, QuietHours::NIGHT);
                        }
                    }),
                );
            })?;
        Ok(Self { commands })
    }

    /// Avisa que a pessoa abriu a notícia deste link. Nunca espera.
    pub fn mark_opened(&self, link: String) {
        self.send(Command::MarkOpened(link));
    }

    /// Avisa o que a pessoa fez no cartão da notícia deste link. Nunca espera.
    pub fn act_on_card(&self, link: String, action: CardAction) {
        self.send(Command::ActOnCard(link, action));
    }

    /// Avisa onde a pessoa deixou a pílula. Nunca espera.
    pub fn move_pill(&self, x: i32, y: i32) {
        self.send(Command::MovePill(x, y));
    }

    /// Pede as fontes, que chegam como [`Event::Sources`]. Nunca espera.
    pub fn read_sources(&self) {
        self.send(Command::ReadSources);
    }

    /// Liga ou desliga a fonte. Nunca espera.
    pub fn use_source(&self, id: i64, on: bool) {
        self.send(Command::UseSource(id, on));
    }

    fn send(&self, command: Command) {
        if let Err(error) = self.commands.try_send(command) {
            // Sem o link: os logs não guardam o que a pessoa lê.
            let reason = match error {
                mpsc::error::TrySendError::Full(_) => "fila cheia",
                mpsc::error::TrySendError::Closed(_) => "a coleta parou",
            };
            tracing::error!(reason, "o clique não foi registrado");
        }
    }
}

/// Faz cada pedido das janelas e atualiza o que elas mostram.
async fn obey<F: FnMut(Event)>(
    mut waiting: mpsc::Receiver<Command>,
    connection: Rc<RefCell<Connection>>,
    screen: Rc<RefCell<Screen<F>>>,
) {
    while let Some(command) = waiting.recv().await {
        let now = scheduler::unix_now();
        let mut connection = connection.borrow_mut();
        let mut screen = screen.borrow_mut();
        match run(&mut connection, screen.account_id, command, now) {
            Ok(sources) => {
                screen.update(&connection, now);
                if let Some(sources) = sources {
                    (screen.show)(Event::Sources(sources));
                }
            }
            Err(error) => tracing::error!(?error, "falha ao registrar o clique"),
        }
    }
}

/// Devolve as fontes, se foi a janela delas que pediu.
fn run(
    connection: &mut Connection,
    account_id: i64,
    command: Command,
    now: i64,
) -> Result<Option<SourcesView>, StorageError> {
    match command {
        Command::MarkOpened(link) => storage::mark_opened(connection, &link)?,
        Command::MovePill(x, y) => storage::save_pill_position(connection, (x, y))?,
        Command::ActOnCard(link, action) => {
            if !storage::act_on_card(connection, account_id, &link, &action, now)? {
                tracing::error!("a notícia não coube nos salvos ou não existe mais");
            }
            // O peso do tema pode ter mudado.
            storage::update_scores(connection, account_id, now)?;
        }
        Command::ReadSources => {
            return SourcesView::read(connection, account_id, None).map(Some);
        }
        Command::UseSource(id, on) => {
            let warning = match storage::use_source(connection, account_id, id, on)? {
                SavedSource::Done(_) | SavedSource::AlreadyFollowed => None,
                SavedSource::Full => Some("Você já segue 100 fontes, que é o limite."),
                SavedSource::Unknown => Some("Esta fonte não existe mais."),
            };
            // Com outras fontes, a nota das notícias muda.
            storage::update_scores(connection, account_id, now)?;
            return SourcesView::read(connection, account_id, warning).map(Some);
        }
    }
    Ok(None)
}

/// Lembra o que as janelas mostram, para avisar só quando algo muda.
struct Screen<F> {
    account_id: i64,
    show: F,
    shown: Option<View>,
}

impl<F: FnMut(Event)> Screen<F> {
    fn new(account_id: i64, show: F) -> Self {
        Self {
            account_id,
            show,
            shown: None,
        }
    }

    /// Refaz as notas antes de mostrar: a novidade diminui, e o site pode ter mudado as escolhas.
    fn refresh(&mut self, connection: &mut Connection, now: i64) {
        if let Err(error) = storage::update_scores(connection, self.account_id, now) {
            tracing::error!(?error, "falha ao refazer as notas");
        }
        self.update(connection, now);
    }

    fn update(&mut self, connection: &Connection, now: i64) {
        match View::read(connection, self.account_id, now) {
            Ok(view) if self.shown.as_ref() != Some(&view) => {
                self.shown = Some(view.clone());
                (self.show)(Event::Changed(view));
            }
            Ok(_) => {}
            Err(error) => tracing::error!(?error, "falha ao ler as notícias para as janelas"),
        }
    }

    /// Mostra no máximo um cartão por vez. O próximo espera a volta seguinte da coleta.
    fn show_card(&mut self, connection: &Connection, now: i64, quiet: QuietHours) {
        let card = storage::next_card(connection, self.account_id, now, quiet).and_then(|card| {
            if let Some(card) = &card {
                // Antes de mostrar: se não der para registrar, ele voltaria a cada minuto.
                storage::mark_shown(connection, &card.story.link, now)?;
            }
            Ok(card)
        });
        match card {
            Ok(Some(card)) => (self.show)(Event::Card(CardView::new(card, now))),
            Ok(None) => {}
            Err(error) => tracing::error!(?error, "falha ao escolher o cartão"),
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

    /// A conta deste computador é a primeira.
    const ACCOUNT: i64 = 1;

    fn database(date: i64) -> Connection {
        let mut connection = storage::open(Path::new(":memory:")).unwrap();
        connection
            .execute_batch(&format!(
                "INSERT INTO source (id, name, url, kind, origin, enabled)
                     VALUES (1, 'One', 'https://one.example', 'rss', 'usuario', 1);
                 INSERT INTO topic (id, name, weight) VALUES (50, 'High', 40);
                 INSERT INTO story (id, title, score, first_seen_at) VALUES (1, 'A', 65, {date});
                 INSERT INTO story_topic (story_id, topic_id) VALUES (1, 50);
                 INSERT INTO article (source_id, story_id, external_id, canonical_url, title)
                     VALUES (1, 1, 'a', '{LINK}', 'A')"
            ))
            .unwrap();
        assert_eq!(
            storage::desktop_account(&mut connection, date).unwrap(),
            ACCOUNT
        );
        // Desligada, ninguém tenta buscar nela.
        connection
            .execute("UPDATE source SET enabled = 0", [])
            .unwrap();
        connection
    }

    /// O número da pílula, se o aviso for sobre ela.
    fn new_stories(event: &Event) -> Option<u32> {
        match event {
            Event::Changed(view) => Some(view.new_stories),
            Event::Card(_) | Event::Sources(_) => None,
        }
    }

    #[test]
    fn shows_each_card_once() {
        let connection = database(100);
        connection
            .execute_batch(
                "UPDATE source SET first_fetch_at = 50;
                 UPDATE account_source SET notify_level = 'tudo'",
            )
            .unwrap();
        let mut cards = Vec::new();
        let mut screen = Screen::new(ACCOUNT, |event| cards.push(event));

        let never = QuietHours { from: 0, to: 0 };
        screen.show_card(&connection, 160, never);
        screen.show_card(&connection, 220, never);
        drop(screen);

        let [Event::Card(card)] = cards.as_slice() else {
            panic!("{cards:?}");
        };
        assert_eq!(card.topic.as_deref(), Some("High"));
        assert_eq!(card.row.details, "One, há 1 min");
    }

    #[test]
    fn less_of_a_topic_changes_the_score_right_away() {
        let mut connection = database(100);
        let less = CardAction::Less("High".into());

        run(
            &mut connection,
            ACCOUNT,
            Command::ActOnCard(LINK.into(), less),
            100,
        )
        .unwrap();

        let score: i64 = connection
            .query_row("SELECT score FROM story", [], |row| row.get(0))
            .unwrap();
        // Tema 35, confiança 10 e novidade 15.
        assert_eq!(score, 60);
    }

    #[test]
    fn turning_a_source_off_empties_the_list_and_answers_the_window() {
        let mut connection = database(100);
        let mut shown = Vec::new();
        for on in [false, true] {
            let view = run(&mut connection, ACCOUNT, Command::UseSource(1, on), 100)
                .unwrap()
                .unwrap();
            assert_eq!((view.own[0].on, view.warning), (on, None));
            shown.push((
                view.own[0].notice,
                View::read(&connection, ACCOUNT, 100).unwrap().stories.len(),
            ));
        }
        assert_eq!(shown, [("Pausada", 0), ("Avisa só o importante", 1)]);

        let view = run(&mut connection, ACCOUNT, Command::UseSource(99, true), 100);
        assert!(view.unwrap().unwrap().warning.is_some());
    }

    #[test]
    fn tells_only_when_something_changes() {
        let connection = database(100);
        let mut shown = Vec::new();
        let mut screen = Screen::new(ACCOUNT, |event| shown.push(new_stories(&event)));

        screen.update(&connection, 100);
        screen.update(&connection, 101);
        // Mesmo número, mas a idade na lista mudou.
        screen.update(&connection, 160);
        storage::mark_opened(&connection, LINK).unwrap();
        screen.update(&connection, 161);
        drop(screen);

        assert_eq!(shown, [Some(1), Some(1), Some(0)]);
    }

    #[test]
    fn an_opened_story_leaves_the_counter_right_away() {
        let (show, shown) = channel();
        let worker = Worker::start(
            Fetcher::for_tests(),
            database(scheduler::unix_now()),
            ACCOUNT,
            move |event| show.send(new_stories(&event)).unwrap(),
        )
        .unwrap();
        let next = || shown.recv_timeout(Duration::from_secs(5));
        assert_eq!(next(), Ok(Some(1)));

        worker.mark_opened(LINK.into());

        assert_eq!(next(), Ok(Some(0)));
    }
}
