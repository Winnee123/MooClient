use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId};
use std::path::{Path, PathBuf};

const REGULAR: &str = "Segoe UI";
const SEMIBOLD: &str = "Segoe UI Semibold";

#[cfg(windows)]
fn carpeta_fuentes() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;

    let mut directorio = vec![0_u16; 260];
    loop {
        // SAFETY: el búfer admite la cantidad indicada de unidades UTF-16.
        let n =
            unsafe { GetSystemWindowsDirectoryW(directorio.as_mut_ptr(), directorio.len() as u32) }
                as usize;
        if n == 0 || n > 32_768 {
            return None;
        }
        if n < directorio.len() {
            let raiz = PathBuf::from(OsString::from_wide(&directorio[..n]));
            return Some(raiz.join("Fonts"));
        }
        // Si falta espacio, Windows devuelve la longitud necesaria con el terminador.
        directorio.resize(n + 1, 0);
    }
}

#[cfg(not(windows))]
fn carpeta_fuentes() -> Option<PathBuf> {
    None
}

fn familia_destacada() -> FontFamily {
    FontFamily::Name("Moo Semibold".into())
}

fn fuentes(carpeta: Option<&Path>) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let cargar = |archivo: &str| {
        let bytes = std::fs::read(carpeta?.join(archivo)).ok()?;
        (!bytes.is_empty()).then(|| FontData::from_owned(bytes))
    };
    let mut normales = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(fuente) = cargar("segoeui.ttf") {
        defs.font_data.insert(REGULAR.into(), fuente);
        normales.insert(0, REGULAR.into());
    }
    // Las dos familias conservan las fuentes de egui para glifos ausentes.
    let mut destacadas = normales.clone();
    if let Some(fuente) = cargar("seguisb.ttf") {
        defs.font_data.insert(SEMIBOLD.into(), fuente);
        destacadas.insert(0, SEMIBOLD.into());
    }
    defs.families.insert(FontFamily::Proportional, normales);
    defs.families.insert(familia_destacada(), destacadas);
    defs
}

pub fn instalar(ctx: &Context) {
    ctx.set_fonts(fuentes(carpeta_fuentes().as_deref()));
}

pub fn destacado(size: f32) -> FontId {
    FontId::new(size, familia_destacada())
}

#[cfg(windows)]
pub fn permite_movimiento() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut animaciones = 0_i32;
    // SAFETY: esta consulta escribe un BOOL de Windows en la variable local.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::addr_of_mut!(animaciones).cast(),
            0,
        )
    };
    ok != 0 && animaciones != 0
}

#[cfg(not(windows))]
pub fn permite_movimiento() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_segoe_se_conservan_las_fuentes_de_egui() {
        let defs = fuentes(None);
        let titulo = destacado(24.0);
        assert_eq!(titulo.size, 24.0);
        assert_eq!(
            defs.families[&titulo.family],
            FontDefinitions::default().families[&FontFamily::Proportional]
        );
        assert_eq!(
            defs.families[&titulo.family],
            defs.families[&FontFamily::Proportional]
        );
    }
}
