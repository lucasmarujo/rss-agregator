//! Partes específicas do Windows.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::{can_show_card, free_area, never_take_focus};

#[cfg(not(windows))]
pub use other::{can_show_card, free_area, never_take_focus};

/// Um pedaço da tela, em pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Fora do Windows, a janela abre onde o sistema quiser.
#[cfg(not(windows))]
mod other {
    use slint::winit_030::winit::window::Window;

    pub fn can_show_card() -> bool {
        true
    }

    pub fn free_area(_: &Window) -> Option<super::Area> {
        None
    }

    pub fn never_take_focus(_: &Window) {}
}
