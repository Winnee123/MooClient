use std::{path::PathBuf, process::Command};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        SetForegroundWindow, ShowWindowAsync, SW_RESTORE,
    },
};

#[derive(Default)]
pub struct Apertura {
    intentada: bool,
}

impl Apertura {
    pub fn actualizar(&mut self, autenticado: bool) {
        if autenticado && !self.intentada {
            self.intentada = true;
            if !cfg!(test) {
                let _ = abrir_juego_o_launcher();
            }
        }
    }

    pub fn abrir_perfil_lunar(&mut self, profile_id: &str) -> Result<(), String> {
        let link = enlace_perfil_lunar(profile_id)?;
        webbrowser::open(&link)
            .map_err(|error| format!("No se pudo abrir el perfil de Lunar: {error}"))?;
        self.intentada = true;
        Ok(())
    }
}

fn enlace_perfil_lunar(profile_id: &str) -> Result<String, String> {
    if profile_id.is_empty() || profile_id.len() > 128 || profile_id.chars().any(char::is_control) {
        return Err("El identificador del perfil de Lunar no es válido.".to_owned());
    }
    let mut link = url::Url::parse("lunarclient://launch")
        .map_err(|error| format!("No se pudo preparar el enlace de Lunar: {error}"))?;
    link.query_pairs_mut().append_pair("profile", profile_id);
    Ok(link.to_string())
}

pub(crate) fn es_ventana_del_juego(titulo: &str) -> bool {
    let minusculas = titulo.to_ascii_lowercase();
    (minusculas.starts_with("lunar client ")
        || minusculas.starts_with("minecraft ")
        || minusculas.starts_with("minecraft* "))
        && !minusculas.contains("launcher")
        && minusculas.chars().any(|c| c.is_ascii_digit())
}

unsafe extern "system" fn encontrar_ventana(ventana: HWND, datos: isize) -> i32 {
    if unsafe { IsWindowVisible(ventana) } == 0 {
        return 1;
    }
    let mut titulo = [0u16; 512];
    let longitud = unsafe { GetWindowTextW(ventana, titulo.as_mut_ptr(), titulo.len() as i32) };
    if longitud > 0 && es_ventana_del_juego(&String::from_utf16_lossy(&titulo[..longitud as usize]))
    {
        // EnumWindows es síncrono. datos apunta a la variable local que sigue
        // viva durante toda la enumeración. Solo se conservan handles de ventana.
        unsafe { *(datos as *mut Option<HWND>) = Some(ventana) };
        return 0;
    }
    1
}

fn ventana_del_juego() -> Option<HWND> {
    let mut encontrada: Option<HWND> = None;
    unsafe {
        EnumWindows(
            Some(encontrar_ventana),
            (&mut encontrada as *mut Option<HWND>) as isize,
        );
    }
    encontrada
}

unsafe extern "system" fn encontrar_pids(ventana: HWND, datos: isize) -> i32 {
    if unsafe { IsWindowVisible(ventana) } == 0 {
        return 1;
    }
    let mut titulo = [0u16; 512];
    let longitud = unsafe { GetWindowTextW(ventana, titulo.as_mut_ptr(), titulo.len() as i32) };
    if longitud > 0 && es_ventana_del_juego(&String::from_utf16_lossy(&titulo[..longitud as usize]))
    {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(ventana, &mut pid) };
        if pid != 0 {
            // EnumWindows es síncrono y `datos` apunta al Vec local vivo durante la enumeración.
            unsafe { (*(datos as *mut Vec<u32>)).push(pid) };
        }
    }
    1
}

/// Devuelve los PID de todas las ventanas visibles del juego (Lunar/Minecraft).
pub fn pids_del_juego() -> Vec<u32> {
    let mut encontrados = Vec::new();
    unsafe {
        EnumWindows(
            Some(encontrar_pids),
            (&mut encontrados as *mut Vec<u32>) as isize,
        );
    }
    encontrados
}

fn abrir_juego_o_launcher() -> Result<String, String> {
    if let Some(ventana) = ventana_del_juego() {
        unsafe { ShowWindowAsync(ventana, SW_RESTORE) };
        return if unsafe { SetForegroundWindow(ventana) } != 0 {
            Ok("Minecraft ya estaba abierto; se solicitó activar su ventana.".into())
        } else {
            Ok("Minecraft está abierto. Pulsa el botón para mostrar su ventana.".into())
        };
    }
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("No se encontró la carpeta de aplicaciones del usuario.")?;
    let launcher = [
        local.join(r"Programs\Lunar Client\Lunar Client.exe"),
        local.join(r"Programs\lunarclient\Lunar Client.exe"),
    ]
    .into_iter()
    .find(|ruta| ruta.is_file())
    .ok_or("No se encontró Lunar Client instalado.")?;
    Command::new(&launcher)
        .spawn()
        .map_err(|error| format!("No se pudo abrir Lunar Client: {error}"))?;
    Ok("Lunar Client abierto. Continúa con Jugar y tu cuenta habitual.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_el_juego_y_excluye_el_launcher_y_moo() {
        assert!(es_ventana_del_juego("Lunar Client 1.8.9 (v26.110)"));
        assert!(es_ventana_del_juego("Minecraft 1.21.4"));
        assert!(es_ventana_del_juego("Minecraft* 1.21"));
        assert!(!es_ventana_del_juego("Lunar Client"));
        assert!(!es_ventana_del_juego("Minecraft Launcher 1.0"));
        assert!(!es_ventana_del_juego("Moo Client"));
    }

    #[test]
    fn no_abre_el_juego_antes_del_acceso() {
        let mut apertura = Apertura::default();
        apertura.actualizar(false);
        assert!(!apertura.intentada);
        apertura.actualizar(true);
        assert!(apertura.intentada);
        apertura.actualizar(false);
        apertura.actualizar(true);
        assert!(apertura.intentada);
    }

    #[test]
    fn prepara_enlace_del_perfil_sin_tratarlo_como_comando() {
        assert_eq!(
            enlace_perfil_lunar("perfil 1&2").unwrap(),
            "lunarclient://launch?profile=perfil+1%262"
        );
        assert!(enlace_perfil_lunar("\n").is_err());
    }
}
