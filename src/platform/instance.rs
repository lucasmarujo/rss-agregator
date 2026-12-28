//! Uma pílula só: abrir o programa de novo chama a que já está aberta.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;
use std::thread;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};

/// O direito de ser o único programa aberto com uma pasta de dados.
pub struct Instance {
    /// Sinal com nome, que o Windows mostra a todos os programas da pessoa.
    called: OwnedHandle,
}

impl Instance {
    /// Devolve `None` se já há um programa aberto com esta pasta, depois de chamá-lo.
    ///
    /// Vale por pasta, porque o problema seria duas coletas no mesmo banco.
    pub fn claim(data_dir: &Path) -> io::Result<Option<Self>> {
        // O nome não aceita barra invertida, e o Windows não diferencia maiúsculas em pastas.
        let folder = data_dir
            .canonicalize()?
            .to_string_lossy()
            .replace('\\', "/")
            .to_lowercase();
        let name: Vec<u16> = format!("Local\\rss-agregator:{folder}\0")
            .encode_utf16()
            .collect();

        // SAFETY: o nome termina em zero e vive até o fim da chamada. O sinal criado é só
        // nosso, então `OwnedHandle` pode fechá-lo.
        let (called, exists) = unsafe {
            let handle = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            (OwnedHandle::from_raw_handle(handle), exists)
        };
        if !exists {
            return Ok(Some(Self { called }));
        }
        // SAFETY: o sinal está aberto.
        if unsafe { SetEvent(called.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(None)
    }

    /// Chama `show` cada vez que a pessoa tenta abrir o programa de novo.
    /// Uma tentativa feita antes desta chamada também conta.
    pub fn on_call(self, show: impl Fn() + Send + 'static) -> io::Result<()> {
        thread::Builder::new()
            .name("instance".into())
            .spawn(move || {
                // SAFETY: o sinal fica aberto enquanto esta thread existir.
                while unsafe { WaitForSingleObject(self.called.as_raw_handle(), INFINITE) }
                    == WAIT_OBJECT_0
                {
                    show();
                }
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_second_program_calls_the_first() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        let first = Instance::claim(&folder.join("src")).unwrap().unwrap();
        // Outra pasta é outro programa.
        assert!(Instance::claim(&folder.join("ui")).unwrap().is_some());

        // Antes de o primeiro começar a ouvir, e com a pasta escrita de outro jeito.
        assert!(
            Instance::claim(&folder.join("UI/../SRC"))
                .unwrap()
                .is_none()
        );
        let (called, calls) = channel();
        first.on_call(move || called.send(()).unwrap()).unwrap();
        assert_eq!(calls.recv_timeout(Duration::from_secs(5)), Ok(()));

        assert!(Instance::claim(&folder.join("src")).unwrap().is_none());
        assert_eq!(calls.recv_timeout(Duration::from_secs(5)), Ok(()));
    }
}
