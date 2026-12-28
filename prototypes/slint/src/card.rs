//! Mostra o cartão no canto da tela.

use crate::{Card, Pill, native, placement};
use prototype_slint::{SampleStory, sample_stories};
use slint::{
    ComponentHandle, LogicalSize, PlatformError, Timer, Weak, winit_030::WinitWindowAccessor,
};
use std::time::Duration;

/// Tamanho do cartão, igual ao de `card.slint`, com a sombra.
const SIZE: LogicalSize = LogicalSize {
    width: 400.0,
    height: 192.0,
};
const SHADOW: f32 = 10.0;
const MARGIN: f32 = 24.0;

/// O cartão some sozinho depois deste tempo.
const VISIBLE_FOR: Duration = Duration::from_secs(5);
/// Só no teste: no programa, são no máximo 3 cartões por hora.
const NEXT_AFTER: Duration = Duration::from_secs(6);

/// Lê quantos cartões mostrar em `--cards 20`. Sem isso, nenhum.
pub fn count_from_args(args: impl Iterator<Item = String>) -> usize {
    args.skip_while(|arg| arg != "--cards")
        .nth(1)
        .and_then(|count| count.parse().ok())
        .unwrap_or(0)
}

/// Mostra os cartões um depois do outro. O primeiro espera a pílula abrir.
pub fn show_in_sequence(pill: &Pill, card: &Card, count: usize) {
    let card_weak = card.as_weak();
    card.on_dismissed(move || hide(&card_weak));

    let stories: Vec<_> = sample_stories().into_iter().cycle().take(count).collect();
    if !stories.is_empty() {
        schedule_next(pill.as_weak(), card.as_weak(), stories.into_iter());
    }
}

fn schedule_next(pill: Weak<Pill>, card: Weak<Card>, mut stories: std::vec::IntoIter<SampleStory>) {
    Timer::single_shot(NEXT_AFTER, move || {
        let (Some(open_pill), Some(open_card), Some(story)) =
            (pill.upgrade(), card.upgrade(), stories.next())
        else {
            return;
        };
        if let Err(error) = show(&open_pill, &open_card, &story) {
            eprintln!("o cartão não abriu: {error}");
        }
        let shown = card.clone();
        Timer::single_shot(VISIBLE_FOR, move || hide(&shown));
        schedule_next(pill, card, stories);
    });
}

fn show(pill: &Pill, card: &Card, story: &SampleStory) -> Result<(), PlatformError> {
    card.set_topic("Modelos".into());
    card.set_headline(story.title.into());
    card.set_details(format!("{}, {}", story.source, story.age).into());

    let free = pill.window().with_winit_window(native::free_area).flatten();
    if let Some(free) = free {
        let scale = pill.window().scale_factor();
        card.window().set_position(placement::corner(
            SIZE.to_physical(scale),
            (SHADOW * scale).round() as i32,
            (MARGIN * scale).round() as i32,
            free,
        ));
    }
    card.show()?;

    // Na primeira vez, a janela só existe um pouco depois de `show`.
    let card = card.as_weak();
    slint::spawn_local(async move {
        let Some(card) = card.upgrade() else {
            return;
        };
        match card.window().winit_window().await {
            Ok(window) => native::never_take_focus(&window),
            Err(error) => eprintln!("o cartão pode tirar o foco: {error}"),
        }
    })
    .map_err(|error| PlatformError::Other(error.to_string()))?;
    Ok(())
}

fn hide(card: &Weak<Card>) {
    if let Some(card) = card.upgrade()
        && let Err(error) = card.hide()
    {
        eprintln!("o cartão não fechou: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::count_from_args;

    fn count(args: &[&str]) -> usize {
        count_from_args(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn reads_how_many_cards_to_show() {
        assert_eq!(count(&["prototype-slint", "--cards", "20"]), 20);
    }

    #[test]
    fn shows_no_card_without_a_valid_number() {
        assert_eq!(count(&["prototype-slint"]), 0);
        assert_eq!(count(&["prototype-slint", "--cards"]), 0);
        assert_eq!(count(&["prototype-slint", "--cards", "muitos"]), 0);
    }
}
