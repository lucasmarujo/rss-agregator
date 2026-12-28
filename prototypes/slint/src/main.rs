// Sem janela de terminal atrás do programa.
#![windows_subsystem = "windows"]

mod card;
mod native;
mod placement;

use placement::Area;
use prototype_slint::sample_stories;
use slint::{
    BackendSelector, ComponentHandle, LogicalPosition, LogicalSize, ModelRc, PhysicalPosition,
    PhysicalSize, PlatformError, VecModel,
    winit_030::{
        EventResult, WinitWindowAccessor, winit::event::WindowEvent,
        winit::platform::windows::WindowAttributesExtWindows,
    },
};

slint::include_modules!();

/// Tamanho da lista, igual ao de `story-list.slint`, com a sombra.
const LIST_SIZE: LogicalSize = LogicalSize {
    width: 400.0,
    height: 518.0,
};
/// Espaço entre a sombra da pílula e a lista.
const LIST_GAP: f32 = 6.0;

fn main() -> Result<(), PlatformError> {
    BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(|attributes| {
            // Abre sem tirar o foco de quem digita e sem botão na barra de tarefas.
            attributes.with_active(false).with_skip_taskbar(true)
        })
        .select()?;

    let stories = sample_stories();
    let pill = Pill::new()?;
    pill.set_new_stories(stories.iter().filter(|story| story.is_new).count() as i32);
    pill.window().set_position(LogicalPosition::new(56.0, 56.0));

    let list = StoryList::new()?;
    let stories: VecModel<Story> = stories
        .into_iter()
        .map(|story| Story {
            title: story.title.into(),
            details: format!("{}, {}", story.source, story.age).into(),
            is_new: story.is_new,
        })
        .collect();
    list.set_stories(ModelRc::new(stories));

    let (pill_weak, list_weak) = (pill.as_weak(), list.as_weak());
    pill.on_clicked(move || {
        let (Some(pill), Some(list)) = (pill_weak.upgrade(), list_weak.upgrade()) else {
            return;
        };
        let result = if list.window().is_visible() {
            list.hide()
        } else {
            place_list(pill.window(), list.window());
            list.show()
        };
        if let Err(error) = result {
            eprintln!("a lista não abriu ou não fechou: {error}");
        }
    });

    // A lista acompanha a pílula enquanto ela é arrastada.
    let list_weak = list.as_weak();
    pill.window().on_winit_window_event(move |pill, event| {
        if let (WindowEvent::Moved(_), Some(list)) = (event, list_weak.upgrade())
            && list.window().is_visible()
        {
            place_list(pill, list.window());
        }
        EventResult::Propagate
    });

    // `--cards 20` mostra 20 cartões seguidos, para testar o foco.
    let card = Card::new()?;
    card::show_in_sequence(&pill, &card, card::count_from_args(std::env::args()));

    pill.run()
}

fn place_list(pill: &slint::Window, list: &slint::Window) {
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
