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

use super::view::{CardView, EditedSource, FoundSource, SourcesView, View};
use crate::feed::Fetcher;
use crate::notify::QuietHours;
use crate::pipeline;
use crate::platform;
use crate::scheduler;
use crate::storage::{
    self, CardAction, FollowedSource, NewSource, SavedSource, SourceChoices, StorageError,
};

/// Quantos pedidos das janelas podem esperar na fila.
const MAX_WAITING: usize = 16;
/// O mesmo limite do site, em letras.
const MAX_LINK: usize = 300;
const ALREADY_FOLLOWED: &str = "Você já segue esta fonte.";
const FULL: &str = "Você já segue 100 fontes, que é o limite.";
const GONE: &str = "Esta fonte não existe mais.";
const FAILED: &str = "Algo deu errado. Tente de novo.";

/// O que a thread de trabalho manda para as janelas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A pílula e a lista mudaram.
    Changed(View),
    /// Uma notícia importante, para mostrar agora.
    Card(CardView),
    /// As fontes, quando a janela pede ou depois de uma mudança feita nela.
    Sources(SourcesView),
    /// O que o teste deste link achou, ou por que não deu certo.
    Tested(String, Result<FoundSource, String>),
    /// A fonte que a pessoa pediu para editar.
    Editing(EditedSource),
    /// A mudança foi salva, e estas são as fontes agora. O erro diz por que não foi.
    Saved(Result<SourcesView, &'static str>),
}

/// O que a pessoa fez numa janela. Os textos são o link da notícia, e os números, a fonte.
enum Command {
    MarkOpened(String),
    ActOnCard(String, CardAction),
    MovePill(i32, i32),
    ReadSources,
    UseSource(i64, bool),
    TestSource(String),
    EditSource(i64),
    ChangeSources(Change),
}

/// Uma mudança nas fontes da pessoa. Os números são a fonte.
pub enum Change {
    Add(NewSource, SourceChoices),
    Edit(i64, SourceChoices),
    Pause(i64, bool),
    Remove(i64),
    /// Desfaz a remoção.
    Restore(i64),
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
                tasks.spawn_local(obey(
                    waiting,
                    fetcher.clone(),
                    Rc::clone(&connection),
                    Rc::clone(&screen),
                ));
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

    /// Busca o que o link traz, sem salvar. A resposta chega como [`Event::Tested`]. Nunca espera.
    pub fn test_source(&self, link: String) {
        self.send(Command::TestSource(link));
    }

    /// Pede o que editar na fonte, que chega como [`Event::Editing`]. Nunca espera.
    pub fn edit_source(&self, id: i64) {
        self.send(Command::EditSource(id));
    }

    /// Muda as fontes. A resposta chega como [`Event::Saved`]. Nunca espera.
    pub fn change_sources(&self, change: Change) {
        self.send(Command::ChangeSources(change));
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
async fn obey<F: FnMut(Event) + 'static>(
    mut waiting: mpsc::Receiver<Command>,
    fetcher: Fetcher,
    connection: Rc<RefCell<Connection>>,
    screen: Rc<RefCell<Screen<F>>>,
) {
    while let Some(command) = waiting.recv().await {
        if let Command::TestSource(link) = command {
            // À parte, porque o site pode demorar, e os outros cliques não esperam por ele.
            let (fetcher, connection) = (fetcher.clone(), Rc::clone(&connection));
            let screen = Rc::clone(&screen);
            tokio::task::spawn_local(async move {
                let account_id = screen.borrow().account_id;
                let found = test(&fetcher, &connection, account_id, &link).await;
                (screen.borrow_mut().show)(Event::Tested(link, found));
            });
            continue;
        }
        let now = scheduler::unix_now();
        let mut connection = connection.borrow_mut();
        let mut screen = screen.borrow_mut();
        match run(&mut connection, screen.account_id, command, now) {
            Ok(answer) => {
                screen.update(&connection, now);
                if let Some(answer) = answer {
                    (screen.show)(answer);
                }
            }
            Err(error) => tracing::error!(?error, "falha ao registrar o clique"),
        }
    }
}

/// Busca o que o link traz. O erro é o texto que a pessoa lê.
async fn test(
    fetcher: &Fetcher,
    connection: &RefCell<Connection>,
    account_id: i64,
    link: &str,
) -> Result<FoundSource, String> {
    if link.chars().count() > MAX_LINK {
        return Err("Este link é comprido demais.".into());
    }
    let preview = pipeline::preview(fetcher, link, scheduler::unix_now())
        .await
        .map_err(|error| format!("Não deu certo: {error}."))?;
    let followed =
        storage::followed_sources(&connection.borrow(), account_id).map_err(|error| {
            tracing::error!(?error, "falha ao ler as fontes");
            FAILED.to_owned()
        })?;
    if followed
        .iter()
        .any(|source| source.url == preview.source.url)
    {
        return Err(ALREADY_FOLLOWED.into());
    }
    Ok(preview.into())
}

/// Devolve a resposta para a janela de fontes, se foi ela que pediu.
fn run(
    connection: &mut Connection,
    account_id: i64,
    command: Command,
    now: i64,
) -> Result<Option<Event>, StorageError> {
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
            let view = SourcesView::read(connection, account_id, None)?;
            return Ok(Some(Event::Sources(view)));
        }
        Command::UseSource(id, on) => {
            let message = match storage::use_source(connection, account_id, id, on)? {
                SavedSource::Done(_) | SavedSource::AlreadyFollowed => None,
                SavedSource::Full => Some(FULL.into()),
                SavedSource::Unknown => Some(GONE.into()),
            };
            // Com outras fontes, a nota das notícias muda.
            storage::update_scores(connection, account_id, now)?;
            let view = SourcesView::read(connection, account_id, message)?;
            return Ok(Some(Event::Sources(view)));
        }
        Command::EditSource(id) => {
            return Ok(Some(match followed(connection, account_id, id)? {
                Some(source) => Event::Editing(EditedSource::read(connection, account_id, source)?),
                None => Event::Sources(SourcesView::read(
                    connection,
                    account_id,
                    Some(GONE.into()),
                )?),
            }));
        }
        Command::ChangeSources(change) => {
            let saved = save(connection, account_id, change, now).unwrap_or_else(|error| {
                tracing::error!(?error, "falha ao mudar as fontes");
                Err(FAILED)
            });
            return Ok(Some(Event::Saved(saved)));
        }
        // Precisa da rede, então `obey` cuida dele.
        Command::TestSource(_) => {}
    }
    Ok(None)
}

fn followed(
    connection: &Connection,
    account_id: i64,
    id: i64,
) -> Result<Option<FollowedSource>, StorageError> {
    let sources = storage::followed_sources(connection, account_id)?;
    Ok(sources.into_iter().find(|source| source.id == id))
}

/// Faz a mudança e diz o que aconteceu. O erro de dentro é o texto que a pessoa lê.
fn save(
    connection: &mut Connection,
    account_id: i64,
    change: Change,
    now: i64,
) -> Result<Result<SourcesView, &'static str>, StorageError> {
    let mut undo = None;
    let message = match change {
        Change::Add(source, choices) => {
            match storage::follow_new_source(connection, account_id, &source, &choices)? {
                SavedSource::Done(_) => format!(
                    "{} está na sua lista. As notícias chegam em alguns minutos.",
                    choices.name
                ),
                SavedSource::AlreadyFollowed => return Ok(Err(ALREADY_FOLLOWED)),
                SavedSource::Full => return Ok(Err(FULL)),
                SavedSource::Unknown => return Ok(Err(FAILED)),
            }
        }
        Change::Edit(id, choices) => {
            if !storage::change_source(connection, account_id, id, &choices)? {
                return Ok(Err(GONE));
            }
            format!("Mudanças em {} salvas.", choices.name)
        }
        Change::Pause(id, paused) => {
            let Some(source) = followed(connection, account_id, id)? else {
                return Ok(Err(GONE));
            };
            storage::pause_source(connection, account_id, id, paused)?;
            if paused {
                format!(
                    "{} está pausada. As notícias dela não aparecem.",
                    source.name
                )
            } else {
                format!("{} voltou.", source.name)
            }
        }
        Change::Remove(id) => {
            let Some(source) = followed(connection, account_id, id)? else {
                return Ok(Err(GONE));
            };
            storage::remove_source(connection, account_id, id)?;
            undo = Some(id);
            format!("{} saiu da sua lista.", source.name)
        }
        Change::Restore(id) => match storage::follow_source(connection, account_id, id)? {
            SavedSource::Done(_) | SavedSource::AlreadyFollowed => String::new(),
            SavedSource::Full => return Ok(Err(FULL)),
            SavedSource::Unknown => return Ok(Err(GONE)),
        },
    };
    // Com outras fontes ou outros temas, a nota das notícias muda.
    storage::update_scores(connection, account_id, now)?;
    let view = SourcesView::read(connection, account_id, Some(message))?;
    Ok(Ok(SourcesView { undo, ..view }))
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
    use crate::feed::fake_site::{block_on, reply, serve};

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

    fn sources(connection: &mut Connection, command: Command) -> SourcesView {
        match run(connection, ACCOUNT, command, 100) {
            Ok(Some(Event::Sources(view))) => view,
            other => panic!("{other:?}"),
        }
    }

    /// O número da pílula, se o aviso for sobre ela.
    fn new_stories(event: &Event) -> Option<u32> {
        match event {
            Event::Changed(view) => Some(view.new_stories),
            _ => None,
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
            let view = sources(&mut connection, Command::UseSource(1, on));
            assert_eq!((view.own[0].on, view.message), (on, None));
            shown.push((
                view.own[0].notice,
                View::read(&connection, ACCOUNT, 100).unwrap().stories.len(),
            ));
        }
        assert_eq!(shown, [("Pausada", 0), ("Avisa só o importante", 1)]);

        let view = sources(&mut connection, Command::UseSource(99, true));
        assert!(view.message.is_some());
    }

    #[test]
    fn tests_a_link_and_saves_the_source_once() {
        let url = serve(|_, _| {
            let feed = r#"<rss version="2.0"><channel><title>Blog</title>
                <item><title>First post</title><link>/a</link></item></channel></rss>"#;
            reply("200 OK", "", feed.as_bytes())
        });
        let connection = RefCell::new(database(100));
        let try_link =
            |link: &str| block_on(test(&Fetcher::for_tests(), &connection, ACCOUNT, link));

        let found = try_link(url.as_str()).unwrap();
        assert_eq!(found.heading, "Últimas publicações");
        assert_eq!(found.titles, ["First post"]);

        let choices = SourceChoices {
            name: found.source.name.clone(),
            notify_level: "tudo".into(),
            hide_shorts: false,
            topic_ids: vec![50],
        };
        let save = || {
            let change = Change::Add(found.source.clone(), choices.clone());
            save(&mut connection.borrow_mut(), ACCOUNT, change, 100).unwrap()
        };
        let view = save().unwrap();
        let blog = view.own.last().unwrap();
        assert_eq!((blog.name.as_str(), blog.notice), ("Blog", "Avisa de tudo"));
        assert!(view.message.unwrap().starts_with("Blog está na sua lista."));

        assert_eq!(save(), Err(ALREADY_FOLLOWED));
        assert_eq!(try_link(url.as_str()), Err(ALREADY_FOLLOWED.into()));
        let error = try_link("OpenAI").unwrap_err();
        assert_eq!(error, "Não deu certo: isto não parece um link.");
        assert!(try_link(&"a".repeat(MAX_LINK + 1)).is_err());
    }

    #[test]
    fn edits_pauses_removes_and_restores_a_source() {
        let mut connection = database(100);
        let stories = |connection: &Connection| {
            let view = View::read(connection, ACCOUNT, 100).unwrap();
            view.stories.len()
        };
        let edited = |connection: &mut Connection| match run(
            connection,
            ACCOUNT,
            Command::EditSource(1),
            100,
        ) {
            Ok(Some(Event::Editing(source))) => source,
            other => panic!("{other:?}"),
        };
        let first = edited(&mut connection);
        assert_eq!(first.about, "RSS: https://one.example");
        assert!(first.shorts && !first.is_channel && !first.paused);

        let choices = SourceChoices {
            name: "Renamed".into(),
            notify_level: "nunca".into(),
            hide_shorts: true,
            topic_ids: vec![50],
        };
        let mut change = |change| save(&mut connection, ACCOUNT, change, 100).unwrap();
        let view = change(Change::Edit(1, choices)).unwrap();
        assert_eq!(view.own[0].name, "Renamed");
        assert_eq!(view.own[0].notice, "Nunca avisa");
        assert_eq!(view.message.unwrap(), "Mudanças em Renamed salvas.");
        assert_eq!(
            change(Change::Pause(1, true)).unwrap().own[0].notice,
            "Pausada"
        );

        let source = edited(&mut connection);
        assert!(source.paused && !source.shorts);
        let chosen = source.topics.iter().filter(|topic| topic.2);
        assert_eq!(chosen.map(|topic| topic.0).collect::<Vec<_>>(), [50]);
        assert_eq!(stories(&connection), 0);

        let mut change = |change| save(&mut connection, ACCOUNT, change, 100).unwrap();
        change(Change::Pause(1, false)).unwrap();
        let view = change(Change::Remove(1)).unwrap();
        assert_eq!((view.own.len(), view.undo), (0, Some(1)));
        assert_eq!(change(Change::Remove(1)), Err(GONE));
        let view = change(Change::Restore(1)).unwrap();
        assert_eq!((view.own[0].notice, view.undo), ("Nunca avisa", None));
        assert_eq!(stories(&connection), 1);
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
