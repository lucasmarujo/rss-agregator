//! Cartão de notícia importante: aparece no canto da tela e some sozinho.

use std::rc::Rc;
use std::time::Duration;

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, LogicalSize, PlatformError, Timer, TimerMode, Window};

use super::placement;
use super::view::CardView;
use super::windows::Card;
use super::worker::Worker;
use crate::platform;
use crate::storage::CardAction;

/// Tamanho do cartão, igual ao de `card.slint`, com a sombra.
const SIZE: LogicalSize = LogicalSize {
    width: 400.0,
    height: 192.0,
};
const SHADOW: f32 = 10.0;
/// Distância da direita da tela e da barra de tarefas.
const MARGIN: f32 = 24.0;

/// O cartão some sozinho depois deste tempo.
const VISIBLE_FOR: Duration = Duration::from_secs(5);

/// O cartão e o relógio que o esconde.
pub struct CardWindow {
    card: Card,
    timer: Timer,
}

impl CardWindow {
    pub fn new() -> Result<Self, PlatformError> {
        let card = Card::new()?;
        let weak = card.as_weak();
        card.on_dismissed(move || {
            if let Some(card) = weak.upgrade() {
                hide(&card);
            }
        });
        Ok(Self {
            card,
            timer: Timer::default(),
        })
    }

    /// Leva os botões do cartão para a thread de trabalho.
    pub fn connect(&self, worker: &Rc<Worker>) {
        let sender = Rc::clone(worker);
        self.card
            .on_opened(move |link| sender.act_on_card(link.into(), CardAction::Open));
        let sender = Rc::clone(worker);
        self.card
            .on_saved(move |link| sender.act_on_card(link.into(), CardAction::Save));
        let sender = Rc::clone(worker);
        self.card.on_less(move |link, topic| {
            sender.act_on_card(link.into(), CardAction::Less(topic.into()));
        });
    }

    /// Mostra a notícia no canto da tela em que a pílula está.
    pub fn show(&self, view: CardView, pill: &Window) -> Result<(), PlatformError> {
        self.card.set_topic(view.topic.unwrap_or_default().into());
        self.card.set_headline(view.row.title.into());
        self.card.set_details(view.row.details.into());
        self.card.set_link(view.row.link.into());

        if let Some(free) = pill.with_winit_window(platform::free_area).flatten() {
            let scale = pill.scale_factor();
            self.card.window().set_position(placement::corner(
                SIZE.to_physical(scale),
                (SHADOW * scale).round() as i32,
                (MARGIN * scale).round() as i32,
                free,
            ));
        }
        self.card.show()?;
        keep_focus_away(&self.card)?;

        let weak = self.card.as_weak();
        // Recomeça a contagem se outro cartão ainda estava na tela.
        self.timer
            .start(TimerMode::SingleShot, VISIBLE_FOR, move || {
                if let Some(card) = weak.upgrade() {
                    hide(&card);
                }
            });
        Ok(())
    }
}

/// Nem um clique no cartão tira o foco de quem digita.
fn keep_focus_away(card: &Card) -> Result<(), PlatformError> {
    // Na primeira vez, a janela só existe um pouco depois de `show`.
    let weak = card.as_weak();
    slint::spawn_local(async move {
        let Some(card) = weak.upgrade() else {
            return;
        };
        match card.window().winit_window().await {
            Ok(window) => platform::never_take_focus(&window),
            Err(error) => tracing::error!(%error, "o cartão pode tirar o foco"),
        }
    })
    .map_err(|error| PlatformError::Other(error.to_string()))?;
    Ok(())
}

fn hide(card: &Card) {
    if let Err(error) = card.hide() {
        tracing::error!(%error, "o cartão não fechou");
    }
}
