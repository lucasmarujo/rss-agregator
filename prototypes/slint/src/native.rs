//! Chamadas diretas ao Windows, para o que o Slint não oferece.

use crate::placement::Area;
use slint::winit_030::winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE,
    },
};

/// A parte livre da tela onde a janela está, sem a barra de tarefas.
pub fn free_area(window: &Window) -> Option<Area> {
    let hwnd = handle(window)?;
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a janela está viva, e `info` tem o tamanho informado em `cbSize`.
    let found =
        unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
    let free = info.rcWork;
    (found != 0).then_some(Area {
        x: free.left,
        y: free.top,
        width: free.right - free.left,
        height: free.bottom - free.top,
    })
}

/// Nem um clique na janela tira o foco de quem digita.
/// O winit apaga esta marca ao mostrar ou esconder, então vale chamar a cada vez.
pub fn never_take_focus(window: &Window) {
    let Some(hwnd) = handle(window) else {
        return;
    };
    // SAFETY: a janela está viva e é deste programa; só uma marca do estilo muda.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_NOACTIVATE as isize);
    }
}

fn handle(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}
