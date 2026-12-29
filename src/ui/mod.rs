//! Janelas do programa. Os desenhos ficam na pasta `ui/`, na raiz do projeto.

mod card;
mod placement;
mod sources;
mod view;
mod worker;

use std::error::Error;
use std::io;
use std::rc::Rc;
use std::time::Duration;

use rusqlite::Connection;
use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
use slint::{
    BackendSelector, ComponentHandle, LogicalPosition, LogicalSize, Model, ModelRc,
    PhysicalPosition, PhysicalSize, PlatformError, Timer, TimerMode, VecModel, Window,
};
use tokio::sync::mpsc;

use crate::feed::Fetcher;
use crate::platform::{self, Area, Instance};
use crate::scheduler;
use crate::storage::{self, StorageError};
use card::CardWindow;
use sources::Sources;
use view::{Row, View};
use worker::{Event, Worker};

/// Código que o Slint gera a partir dos desenhos.
mod windows {
    slint::include_modules!();
}

use windows::{Pill, Story, StoryList, Tray};

/// Onde a pílula abre na primeira vez, a partir do canto de cima, à esquerda.
const START: LogicalPosition = LogicalPosition { x: 56.0, y: 56.0 };
/// Do canto da pílula até perto do chapéu, em pixels. Se ele está na tela, dá para arrastá-la.
const GRIP: i32 = 30;
/// Quanto a pílula precisa ficar parada para o lugar ser guardado.
const SETTLE: Duration = Duration::from_millis(400);
/// Tamanho da lista, igual ao de `story-list.slint`, com a sombra.
const LIST_SIZE: LogicalSize = LogicalSize {
    width: 400.0,
    height: 518.0,
};
/// Espaço entre a sombra da pílula e a lista.
const LIST_GAP: f32 = 6.0;

/// Abre a pílula e busca as notícias por trás, até a pessoa sair pelo ícone
/// perto do relógio. Abrir o programa de novo mostra esta pílula, por meio de `instance`.
pub fn run(
    fetcher: Fetcher,
    mut connection: Connection,
    instance: Instance,
) -> Result<(), Box<dyn Error>> {
    let backend = BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into());
    #[cfg(windows)]
    let backend = backend.with_winit_window_attributes_hook(|attributes| {
        use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
        // Abre sem tirar o foco de quem digita e sem botão na barra de tarefas.
        attributes.with_active(false).with_skip_taskbar(true)
    });
    backend.select()?;

    let pill = Pill::new()?;
    match last_place(&connection)? {
        Some(place) => pill.window().set_position(place),
        None => pill.window().set_position(START),
    }
    let list = StoryList::new()?;
    list.set_stories(ModelRc::new(VecModel::<Story>::default()));
    connect_list(&pill, &list);

    let tray = Tray::new()?;
    connect_tray(&tray, &pill, &list);
    show_when_called(instance, &tray, &pill)?;

    let card = CardWindow::new()?;
    let account = storage::desktop_account(&mut connection, scheduler::unix_now())?;
    let (events, mut waiting) = mpsc::unbounded_channel();
    let worker = Rc::new(Worker::start(fetcher, connection, account, move |event| {
        // Só falha se as janelas já fecharam, e aí não há mais o que mostrar.
        let _ = events.send(event);
    })?);
    card.connect(&worker);
    follow_pill(&pill, &list, &worker);

    let sources = Rc::new(Sources::new(&worker));
    let opener = Rc::clone(&sources);
    tray.on_open_sources(move || opener.open());

    let list_weak = list.as_weak();
    list.on_opened(move |link| {
        worker.mark_opened(link.into());
        // A lista fica por cima de tudo, então cobriria o site.
        if let Some(list) = list_weak.upgrade() {
            hide(&list);
        }
    });

    let (pill_weak, list_weak) = (pill.as_weak(), list.as_weak());
    slint::spawn_local(async move {
        while let Some(event) = waiting.recv().await {
            let (Some(pill), Some(list)) = (pill_weak.upgrade(), list_weak.upgrade()) else {
                return;
            };
            match event {
                Event::Changed(view) => show(&pill, &list, view),
                Event::Card(view) => {
                    if let Err(error) = card.show(view, pill.window()) {
                        tracing::error!(%error, "o cartão não abriu");
                    }
                }
                Event::Tested(link, found) => sources.show_test(&link, found),
                Event::Sources(view) => report(sources.show(view)),
                Event::Editing(source) => sources.edit(source),
                Event::Saved(saved) => report(sources.finish(saved)),
            }
        }
    })?;

    tray.show()?;
    pill.show()?;
    // Continua mesmo com a pílula escondida.
    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn report(result: Result<(), PlatformError>) {
    if let Err(error) = result {
        tracing::error!(%error, "a janela de fontes não abriu");
    }
}

/// Onde a pessoa deixou a pílula, se esse lugar ainda está em algum monitor.
fn last_place(connection: &Connection) -> Result<Option<PhysicalPosition>, StorageError> {
    let place = storage::pill_position(connection)?.map(|(x, y)| PhysicalPosition::new(x, y));
    Ok(place.filter(|&place| is_reachable(place)))
}

fn is_reachable(place: PhysicalPosition) -> bool {
    platform::is_on_screen(place.x.saturating_add(GRIP), place.y.saturating_add(GRIP))
}

/// O clique na pílula abre e fecha a lista.
fn connect_list(pill: &Pill, list: &StoryList) {
    let (pill_weak, list_weak) = (pill.as_weak(), list.as_weak());
    pill.on_clicked(move || {
        let (Some(pill), Some(list)) = (pill_weak.upgrade(), list_weak.upgrade()) else {
            return;
        };
        if list.window().is_visible() {
            hide(&list);
            return;
        }
        place_list(pill.window(), list.window());
        if let Err(error) = list.show() {
            tracing::error!(%error, "a lista não abriu");
        }
    });
}

/// Enquanto a pílula é arrastada, a lista vai junto. Quando ela para, o lugar é guardado.
fn follow_pill(pill: &Pill, list: &StoryList, worker: &Rc<Worker>) {
    let (pill_weak, list_weak) = (pill.as_weak(), list.as_weak());
    let worker = Rc::clone(worker);
    let timer = Timer::default();
    pill.window().on_winit_window_event(move |window, event| {
        if let WindowEvent::Moved(_) = event {
            if let Some(list) = list_weak.upgrade()
                && list.window().is_visible()
            {
                place_list(window, list.window());
            }
            let (pill, worker) = (pill_weak.clone(), Rc::clone(&worker));
            // Recomeça a contagem a cada movimento.
            timer.start(TimerMode::SingleShot, SETTLE, move || {
                if let Some(pill) = pill.upgrade() {
                    let place = pill.window().position();
                    if is_reachable(place) {
                        worker.move_pill(place.x, place.y);
                    }
                }
            });
        }
        EventResult::Propagate
    });
}

/// O ícone esconde e mostra a pílula. O "x" dela só esconde: a coleta e os cartões continuam.
fn connect_tray(tray: &Tray, pill: &Pill, list: &StoryList) {
    let weak = (tray.as_weak(), pill.as_weak(), list.as_weak());
    let toggle = move || {
        let (tray, pill, list) = &weak;
        if let (Some(tray), Some(pill), Some(list)) =
            (tray.upgrade(), pill.upgrade(), list.upgrade())
        {
            toggle_pill(&tray, &pill, &list);
        }
    };
    // O "x" só existe com a pílula na tela, então aqui ele sempre esconde.
    pill.on_dismissed(toggle.clone());
    tray.on_toggle_pill(toggle);
    tray.on_quit(quit);
}

/// Abrir o programa de novo traz esta pílula de volta, se ela estiver escondida.
fn show_when_called(instance: Instance, tray: &Tray, pill: &Pill) -> io::Result<()> {
    let weak = (tray.as_weak(), pill.as_weak());
    instance.on_call(move || {
        let (tray, pill) = weak.clone();
        let result = slint::invoke_from_event_loop(move || {
            if let (Some(tray), Some(pill)) = (tray.upgrade(), pill.upgrade()) {
                show_pill(&tray, &pill, true);
            }
        });
        if let Err(error) = result {
            tracing::error!(%error, "a pílula não voltou");
        }
    })
}

fn toggle_pill(tray: &Tray, pill: &Pill, list: &StoryList) {
    let visible = !pill.window().is_visible();
    if !visible {
        // Sem a pílula, a lista ficaria solta na tela.
        hide(list);
    }
    show_pill(tray, pill, visible);
}

fn show_pill(tray: &Tray, pill: &Pill, visible: bool) {
    let result = if visible { pill.show() } else { pill.hide() };
    match result {
        Ok(()) => tray.set_pill_visible(visible),
        Err(error) => tracing::error!(%error, "a pílula não mudou"),
    }
}

/// Encerra o programa todo.
fn quit() {
    if let Err(error) = slint::quit_event_loop() {
        tracing::error!(%error, "o programa não fechou");
    }
}

fn hide(list: &StoryList) {
    if let Err(error) = list.hide() {
        tracing::error!(%error, "a lista não fechou");
    }
}

fn show(pill: &Pill, list: &StoryList, view: View) {
    pill.set_new_stories(view.new_stories.try_into().unwrap_or(i32::MAX));
    let stories: Vec<Story> = view.stories.into_iter().map(Story::from).collect();
    let model = list.get_stories();
    // Trocar só o conteúdo mantém a lista na altura em que a pessoa parou.
    match model.as_any().downcast_ref::<VecModel<Story>>() {
        Some(model) => model.set_vec(stories),
        None => list.set_stories(ModelRc::new(VecModel::from(stories))),
    }
}

impl From<Row> for Story {
    fn from(row: Row) -> Self {
        Self {
            title: row.title.into(),
            details: row.details.into(),
            link: row.link.into(),
            is_new: row.is_new,
        }
    }
}

fn place_list(pill: &Window, list: &Window) {
    let screen = pill.with_winit_window(|window| {
        window.current_monitor().map(|monitor| {
            let (position, size) = (monitor.position(), monitor.size());
            Area::new(
                PhysicalPosition::new(position.x, position.y),
                PhysicalSize::new(size.width, size.height),
            )
        })
    });
    let Some(screen) = screen.flatten() else {
        return;
    };
    let scale = pill.scale_factor();
    list.set_position(placement::beside(
        Area::new(pill.position(), pill.size()),
        LIST_SIZE.to_physical(scale),
        (LIST_GAP * scale).round() as i32,
        screen,
    ));
}
