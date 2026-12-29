//! Janela de fontes: mostra as da pessoa e liga ou desliga as do catálogo.

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, Model, ModelRc, PlatformError, VecModel};

use super::view::{SourceRow, SourcesView};
use super::windows::{Source, SourcesWindow};
use super::worker::Worker;
use crate::platform;

/// A janela só é criada na primeira vez que a pessoa a abre, para não gastar memória antes.
pub struct Sources {
    window: OnceCell<SourcesWindow>,
    worker: Rc<Worker>,
    /// A pessoa pediu a janela, e ela espera as fontes chegarem do banco.
    opening: Cell<bool>,
}

impl Sources {
    pub fn new(worker: &Rc<Worker>) -> Self {
        Self {
            window: OnceCell::new(),
            worker: Rc::clone(worker),
            opening: Cell::new(false),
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
        window.set_warning(view.warning.unwrap_or_default().into());
        if opening {
            window.show()?;
            bring_to_front(window)?;
        }
        Ok(())
    }

    fn create(&self) -> Result<SourcesWindow, PlatformError> {
        let window = SourcesWindow::new()?;
        window.set_own(ModelRc::new(VecModel::<Source>::default()));
        window.set_catalog(ModelRc::new(VecModel::<Source>::default()));
        let worker = Rc::clone(&self.worker);
        window.on_used(move |id, on| worker.use_source(id.into(), on));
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
