//! Janela de fontes: mostra as da pessoa, liga ou desliga as do catálogo e adiciona outras.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, Model, ModelRc, PlatformError, SharedString, VecModel};

use super::view::{FoundSource, SourceRow, SourcesView};
use super::windows::{Found, Source, SourcesWindow, Topic};
use super::worker::Worker;
use crate::platform;
use crate::storage::{NewSource, SourceChoices};

/// A janela só é criada na primeira vez que a pessoa a abre, para não gastar memória antes.
pub struct Sources {
    window: OnceCell<SourcesWindow>,
    worker: Rc<Worker>,
    /// A pessoa pediu a janela, e ela espera as fontes chegarem do banco.
    opening: Cell<bool>,
    /// A que o último teste achou, para salvar.
    tested: Rc<RefCell<Option<NewSource>>>,
}

impl Sources {
    pub fn new(worker: &Rc<Worker>) -> Self {
        Self {
            window: OnceCell::new(),
            worker: Rc::clone(worker),
            opening: Cell::new(false),
            tested: Rc::default(),
        }
    }

    /// Abre a janela com o que está no banco agora, ou traz para a frente a que já está aberta.
    pub fn open(&self) {
        self.opening.set(true);
        self.worker.read_sources();
    }

    pub fn show(&self, view: SourcesView) -> Result<(), PlatformError> {
        let opening = self.opening.take();
        let window = match self.window.get() {
            Some(window) => window,
            None if opening => {
                let window = self.create()?;
                self.window.get_or_init(|| window)
            }
            None => return Ok(()),
        };
        replace(&window.get_own(), view.own);
        replace(&window.get_catalog(), view.catalog);
        window.set_message(view.message.unwrap_or_default().into());
        // Quem está adicionando não perde os temas que já marcou.
        if !window.get_adding() {
            let topics = view.topics.into_iter().map(|(id, name)| Topic {
                id: id.try_into().unwrap_or_default(),
                name: name.into(),
                chosen: false,
            });
            window.set_topics(ModelRc::new(VecModel::from_iter(topics)));
        }
        if opening {
            window.show()?;
            bring_to_front(window)?;
        }
        Ok(())
    }

    /// Mostra o que o teste achou, se a pessoa não mudou o link enquanto ele rodava.
    pub fn show_test(&self, link: &str, found: Result<FoundSource, String>) {
        let Some(window) = self.window.get() else {
            return;
        };
        if !window.get_testing() || window.get_link() != link {
            return;
        }
        window.set_testing(false);
        match found {
            Ok(found) => {
                window.set_new_message("Funciona. Confira e salve.".into());
                let titles = found.titles.into_iter().map(SharedString::from);
                window.set_found(Found {
                    name: (&found.source.name).into(),
                    heading: found.heading.into(),
                    titles: ModelRc::new(VecModel::from_iter(titles)),
                });
                self.tested.replace(Some(found.source));
            }
            Err(message) => window.set_new_message(message.into()),
        }
    }

    /// Volta para a lista, já com a fonte nova, ou diz por que ela não foi salva.
    pub fn finish(&self, added: Result<SourcesView, &'static str>) -> Result<(), PlatformError> {
        let Some(window) = self.window.get() else {
            return Ok(());
        };
        match added {
            Ok(view) => {
                window.set_adding(false);
                self.show(view)
            }
            Err(message) => {
                window.set_new_message(message.into());
                Ok(())
            }
        }
    }

    fn create(&self) -> Result<SourcesWindow, PlatformError> {
        let window = SourcesWindow::new()?;
        window.set_own(ModelRc::new(VecModel::<Source>::default()));
        window.set_catalog(ModelRc::new(VecModel::<Source>::default()));
        let worker = Rc::clone(&self.worker);
        window.on_used(move |id, on| worker.use_source(id.into(), on));
        let worker = Rc::clone(&self.worker);
        window.on_tested(move |link| worker.test_source(link.into()));
        // Desmarca os temas para a próxima vez.
        let worker = Rc::clone(&self.worker);
        window.on_cancelled(move || worker.read_sources());

        let (weak, worker) = (window.as_weak(), Rc::clone(&self.worker));
        let tested = Rc::clone(&self.tested);
        window.on_saved(move |notify| {
            if let (Some(window), Some(source)) = (weak.upgrade(), tested.borrow().clone()) {
                let topics = window.get_topics();
                let chosen = topics.iter().filter(|topic| topic.chosen);
                let choices = SourceChoices {
                    name: source.name.clone(),
                    notify_level: notify.into(),
                    hide_shorts: false,
                    topic_ids: chosen.map(|topic| topic.id.into()).collect(),
                };
                worker.add_source(source, choices);
            }
        });
        Ok(window)
    }
}

/// Troca só as linhas que mudaram, para o teclado continuar na mesma.
fn replace(model: &ModelRc<Source>, rows: Vec<SourceRow>) {
    let Some(model) = model.as_any().downcast_ref::<VecModel<Source>>() else {
        return;
    };
    let sources: Vec<Source> = rows.into_iter().map(Source::from).collect();
    if model.row_count() != sources.len() {
        model.set_vec(sources);
        return;
    }
    for (row, source) in sources.into_iter().enumerate() {
        if model.row_data(row).as_ref() != Some(&source) {
            model.set_row_data(row, source);
        }
    }
}

/// As janelas do programa nascem sem foco e fora da barra de tarefas. Esta é uma janela comum.
fn bring_to_front(window: &SourcesWindow) -> Result<(), PlatformError> {
    let weak = window.as_weak();
    slint::spawn_local(async move {
        let Some(window) = weak.upgrade() else {
            return;
        };
        match window.window().winit_window().await {
            Ok(window) => {
                platform::make_regular(&window);
                window.set_minimized(false);
                window.focus_window();
            }
            Err(error) => tracing::error!(%error, "a janela pode ficar atrás das outras"),
        }
    })
    .map_err(|error| PlatformError::Other(error.to_string()))?;
    Ok(())
}

impl From<SourceRow> for Source {
    fn from(row: SourceRow) -> Self {
        Self {
            // Os números das fontes começam em 1 e nunca chegam perto do limite.
            id: row.id.try_into().unwrap_or_default(),
            name: row.name.into(),
            kind: row.kind.into(),
            notice: row.notice.into(),
            note: row.note.into(),
            on: row.on,
        }
    }
}
