#[cfg(feature = "desktop")]
fn main() -> Result<(), slint_build::CompileError> {
    slint_build::compile("ui/app.slint")
}

#[cfg(not(feature = "desktop"))]
fn main() {}
