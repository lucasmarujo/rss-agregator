//! Partes específicas do Windows.

#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use instance::Instance;
#[cfg(windows)]
pub use windows::{can_show_card, free_area, is_on_screen, make_regular, never_take_focus};

#[cfg(not(windows))]
pub use other::{Instance, can_show_card, free_area, is_on_screen, make_regular, never_take_focus};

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
    use std::io;
    use std::path::Path;

    use slint::winit_030::winit::window::Window;

    /// Fora do Windows, cada abertura é um programa separado.
    pub struct Instance;

    impl Instance {
        pub fn claim(_: &Path) -> io::Result<Option<Self>> {
            Ok(Some(Self))
        }

        pub fn on_call(self, _: impl Fn() + Send + 'static) -> io::Result<()> {
            Ok(())
        }
    }

    pub fn can_show_card() -> bool {
        true
    }

    pub fn is_on_screen(_: i32, _: i32) -> bool {
        true
    }

    pub fn free_area(_: &Window) -> Option<super::Area> {
        None
    }

    pub fn never_take_focus(_: &Window) {}

    pub fn make_regular(_: &Window) {}
}
