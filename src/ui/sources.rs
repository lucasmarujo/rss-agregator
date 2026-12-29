//! Janela de fontes: mostra, adiciona e edita as da pessoa, e liga ou desliga as do catálogo.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, Model, ModelRc, PlatformError, SharedString, VecModel};

use super::view::{EditedSource, FoundSource, SourceRow, SourcesView};
use super::windows::{Edited, Found, Page, Source, SourcesWindow, Topic};
use super::worker::{Change, Worker};
use crate::form;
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
        window.set_undo(view.undo.map(number).unwrap_or_default());
        // Quem está adicionando ou editando não perde os temas que já marcou.
        if window.get_page() == Page::List {
            let topics = view.topics.into_iter();
            window.set_topics(topics_model(topics.map(|(id, name)| (id, name, false))));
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
                window.set_form_message("Funciona. Confira e salve.".into());
                let titles = found.titles.into_iter().map(SharedString::from);
                window.set_found(Found {
                    name: (&found.source.name).into(),
                    heading: found.heading.into(),
                    titles: ModelRc::new(VecModel::from_iter(titles)),
                });
                self.tested.replace(Some(found.source));
            }
            Err(message) => window.set_form_message(message.into()),
        }
    }

    /// Abre a página de editar, se a pessoa ainda está na lista.
    pub fn edit(&self, source: EditedSource) {
        let Some(window) = self.window.get() else {
            return;
        };
        if window.get_page() != Page::List {
            return;
        }
        window.set_topics(topics_model(source.topics.into_iter()));
        window.set_form_message(SharedString::new());
        window.set_edited(Edited {
            id: number(source.id),
            name: source.name.into(),
            about: source.about.into(),
            notify: source.notify_level.into(),
            is_channel: source.is_channel,
            shorts: source.shorts,
            paused: source.paused,
        });
        window.set_page(Page::Edit);
    }

    /// Volta para a lista, já com a mudança, ou diz por que ela não foi salva.
    pub fn finish(&self, saved: Result<SourcesView, &'static str>) -> Result<(), PlatformError> {
        let Some(window) = self.window.get() else {
            return Ok(());
        };
        match saved {
            Ok(view) => {
                window.set_page(Page::List);
                self.show(view)
            }
            Err(message) => {
                if window.get_page() == Page::List {
                    window.set_message(message.into());
                } else {
                    window.set_form_message(message.into());
                }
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
                let choices = SourceChoices {
                    name: source.name.clone(),
                    notify_level: notify.into(),
                    hide_shorts: false,
                    topic_ids: chosen_topics(&window),
                };
                worker.change_sources(Change::Add(source, choices));
            }
        });
        self.connect_edit(&window);
        Ok(window)
    }

    fn connect_edit(&self, window: &SourcesWindow) {
        let worker = Rc::clone(&self.worker);
        window.on_edit(move |id| worker.edit_source(id.into()));
        let worker = Rc::clone(&self.worker);
        window.on_restored(move |id| worker.change_sources(Change::Restore(id.into())));

        let (weak, worker) = (window.as_weak(), Rc::clone(&self.worker));
        window.on_changed_source(move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let edited = window.get_edited();
            match form::check_name(&edited.name) {
                Ok(name) => {
                    let choices = SourceChoices {
                        name,
                        notify_level: edited.notify.into(),
                        hide_shorts: !edited.shorts,
                        topic_ids: chosen_topics(&window),
                    };
                    worker.change_sources(Change::Edit(edited.id.into(), choices));
                }
                Err(message) => window.set_form_message(message.into()),
            }
        });

        let (weak, worker) = (window.as_weak(), Rc::clone(&self.worker));
        window.on_paused(move || {
            if let Some(window) = weak.upgrade() {
                let edited = window.get_edited();
                worker.change_sources(Change::Pause(edited.id.into(), !edited.paused));
            }
        });

        let (weak, worker) = (window.as_weak(), Rc::clone(&self.worker));
        window.on_removed(move || {
            if let Some(window) = weak.upgrade() {
                worker.change_sources(Change::Remove(window.get_edited().id.into()));
            }
        });
    }
}

fn topics_model(topics: impl Iterator<Item = (i64, String, bool)>) -> ModelRc<Topic> {
    let topics = topics.map(|(id, name, chosen)| Topic {
        id: number(id),
        name: name.into(),
        chosen,
    });
    ModelRc::new(VecModel::from_iter(topics))
}

fn chosen_topics(window: &SourcesWindow) -> Vec<i64> {
    let topics = window.get_topics();
    let chosen = topics.iter().filter(|topic| topic.chosen);
    chosen.map(|topic| topic.id.into()).collect()
}

/// Os números das fontes e dos temas começam em 1 e nunca chegam perto do limite.
fn number(id: i64) -> i32 {
    id.try_into().unwrap_or_default()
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
            id: number(row.id),
            name: row.name.into(),
            kind: row.kind.into(),
            notice: row.notice.into(),
            note: row.note.into(),
            on: row.on,
        }
    }
}
