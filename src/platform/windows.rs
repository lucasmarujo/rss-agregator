//! Chamadas diretas ao Windows, para o que o Slint não oferece.

use super::Area;
use slint::winit_030::winit::{
    platform::windows::{Color, WindowExtWindows},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromPoint, MonitorFromWindow,
    },
    UI::Shell::{
        QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    },
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_NOACTIVATE,
    },
};

/// As cores `sand` e `text` de `theme.slint`, para a barra do Windows seguir a janela.
const TITLE_BAR: Color = Color::from_rgb(0xFB, 0xF0, 0xD9);
const TITLE_TEXT: Color = Color::from_rgb(0x1B, 0x24, 0x40);

/// Se a pessoa pode ver um cartão agora: não há jogo, vídeo ou apresentação em tela cheia,
/// e a tela não está bloqueada.
pub fn can_show_card() -> bool {
    let mut state = 0;
    // SAFETY: a função só escreve o estado na variável.
    let result = unsafe { SHQueryUserNotificationState(&mut state) };
    // Se o Windows não souber responder, o cartão aparece.
    result < 0 || accepts_cards(state)
}

fn accepts_cards(state: QUERY_USER_NOTIFICATION_STATE) -> bool {
    !matches!(
        state,
        QUNS_NOT_PRESENT | QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
    )
}

/// Se este ponto está em algum monitor ligado.
pub fn is_on_screen(x: i32, y: i32) -> bool {
    // SAFETY: a função só consulta os monitores.
    !unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) }.is_null()
}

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

/// Dá à janela o botão na barra de tarefas e a cor do programa na barra de cima.
pub fn make_regular(window: &Window) {
    window.set_skip_taskbar(false);
    window.set_title_background_color(Some(TITLE_BAR));
    window.set_title_text_color(TITLE_TEXT);
}

fn handle(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Shell::QUNS_ACCEPTS_NOTIFICATIONS;

    #[test]
    fn knows_the_points_outside_every_screen() {
        // O canto do monitor principal é sempre (0, 0).
        assert!(is_on_screen(0, 0));
        // Onde o Windows põe as janelas minimizadas.
        assert!(!is_on_screen(-32_000, -32_000));
    }

    #[test]
    fn full_screen_holds_the_card() {
        assert!(accepts_cards(QUNS_ACCEPTS_NOTIFICATIONS));
        for state in [
            QUNS_NOT_PRESENT,
            QUNS_BUSY,
            QUNS_RUNNING_D3D_FULL_SCREEN,
            QUNS_PRESENTATION_MODE,
        ] {
            assert!(!accepts_cards(state), "{state}");
        }
    }
}
