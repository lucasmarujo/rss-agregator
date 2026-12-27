// Sem janela de terminal atrás do programa.
#![windows_subsystem = "windows"]

use slint::{
    BackendSelector, ComponentHandle, LogicalPosition, PlatformError,
    winit_030::winit::platform::windows::WindowAttributesExtWindows,
};

slint::include_modules!();

fn main() -> Result<(), PlatformError> {
    BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(|attributes| {
            // Abre sem tirar o foco de quem digita e sem botão na barra de tarefas.
            attributes.with_active(false).with_skip_taskbar(true)
        })
        .select()?;

    let pill = Pill::new()?;
    pill.set_new_stories(3);
    pill.window().set_position(LogicalPosition::new(56.0, 56.0));
    pill.run()
}
