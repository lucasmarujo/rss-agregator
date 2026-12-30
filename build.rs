#[cfg(feature = "desktop")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    slint_build::compile("ui/app.slint")?;
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|system| system == "windows") {
        println!("cargo:rerun-if-changed=ui/icon.ico");
        // O ícone e o nome que o Windows mostra na barra de tarefas e nos atalhos.
        winresource::WindowsResource::new()
            .set_icon("ui/icon.ico")
            .set("FileDescription", "Wave Tech")
            .set("ProductName", "Wave Tech")
            .compile()?;
    }
    Ok(())
}

#[cfg(not(feature = "desktop"))]
fn main() {}
