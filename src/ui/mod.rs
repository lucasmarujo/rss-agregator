//! Janelas do programa. Os desenhos ficam na pasta `ui/`, na raiz do projeto.

mod worker;

use std::error::Error;

use rusqlite::Connection;
use slint::{BackendSelector, ComponentHandle, LogicalPosition};

use crate::feed::Fetcher;

/// Código que o Slint gera a partir dos desenhos.
mod windows {
    slint::include_modules!();
}

use windows::Pill;

/// Onde a pílula abre, a partir do canto de cima, à esquerda.
const START: LogicalPosition = LogicalPosition { x: 56.0, y: 56.0 };

/// Abre a pílula e busca as notícias por trás, até a janela fechar.
pub fn run(fetcher: Fetcher, connection: Connection) -> Result<(), Box<dyn Error>> {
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
    pill.window().set_position(START);

    let weak = pill.as_weak();
    worker::start(fetcher, connection, move |new_stories| {
        // Só falha se a janela já fechou, e aí não há mais o que mostrar.
        let _ = weak.upgrade_in_event_loop(move |pill| {
            pill.set_new_stories(new_stories.try_into().unwrap_or(i32::MAX));
        });
    })?;

    pill.run()?;
    Ok(())
}
