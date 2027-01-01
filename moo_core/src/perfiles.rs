//! Importación voluntaria de perfiles locales. El archivo de origen se abre en modo lectura.

use crate::{
    config::{Config, CPS_MAXIMO, CPS_MINIMO},
    modules::{Motor, MODULOS},
};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

const LIMITE: u64 = 512 * 1024;

fn nombre_valido(ruta: &Path) -> bool {
    ruta.file_name()
        .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
        && ruta
            .extension()
            .is_none_or(|ext| ext.eq_ignore_ascii_case("json"))
}

pub fn listar() -> Vec<PathBuf> {
    let Some(base) = std::env::var_os("USERPROFILE").filter(|p| !p.is_empty()) else {
        return Vec::new();
    };
    let Ok(dir) = fs::read_dir(PathBuf::from(base).join(".slinky").join("profiles")) else {
        return Vec::new();
    };
    let mut rutas: Vec<_> = dir
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|tipo| tipo.is_file()))
        .map(|e| e.path())
        .filter(|ruta| nombre_valido(ruta))
        .collect();
    rutas.sort_by_cached_key(|ruta| {
        ruta.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    rutas
}

pub fn importar(ruta: &Path, cfg: &mut Config) -> Result<usize, String> {
    if !nombre_valido(ruta) || !ruta.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err("profile unavailable".into());
    }
    let mut datos = Vec::new();
    File::open(ruta)
        .and_then(|f| f.take(LIMITE + 1).read_to_end(&mut datos))
        .map_err(|_| "could not read profile")?;
    aplicar(&datos, cfg)
}

fn aplicar(datos: &[u8], cfg: &mut Config) -> Result<usize, String> {
    if datos.len() as u64 > LIMITE {
        return Err("profile exceeds 512 kib".into());
    }
    let datos = datos.strip_prefix(b"\xef\xbb\xbf").unwrap_or(datos);
    let raiz: Value = serde_json::from_slice(datos).map_err(|_| "invalid profile json")?;
    let perfil = raiz.as_object().ok_or("invalid profile format")?;
    // Validar en una copia evita importar la mitad del perfil si falla un campo.
    let mut nuevo = cfg.clone();
    if nuevo.modulos.len() < MODULOS.len() {
        nuevo.modulos.resize(MODULOS.len(), false);
    }
    let mut cantidad = 0;
    if let Some(marca) = perfil.get("Watermark") {
        nuevo.watermark = encendido("Watermark", marca)?;
        cantidad += 1;
    }
    for (i, modulo) in MODULOS.iter().enumerate() {
        // GUI es la acción de abrir el panel, no una preferencia persistente.
        if modulo.motor() != Motor::Local || modulo.id == "gui" {
            continue;
        }
        // Los nombres visibles del ClickGUI van en minúsculas, pero los
        // perfiles exportados anteriormente conservan claves con mayúsculas.
        let Some(ajustes) = perfil
            .iter()
            .find(|(nombre, _)| nombre.eq_ignore_ascii_case(modulo.nombre))
            .map(|(_, ajustes)| ajustes)
        else {
            continue;
        };
        let activo = encendido(modulo.nombre, ajustes)?;
        match modulo.id {
            "mod_overlay" => nuevo.arraylist = activo,
            "debug" | "notifications" => {
                let visible = if modulo.id == "debug" {
                    match ajustes.get("clicks") {
                        Some(v) => v.as_bool().ok_or("invalid click visibility")?,
                        None => activo,
                    }
                } else {
                    match ajustes.get("hide_ingame") {
                        Some(v) => !v.as_bool().ok_or("invalid notification visibility")?,
                        None => activo,
                    }
                };
                // Solo los perfiles antiguos sin __on pueden activar el módulo por visibilidad.
                nuevo.modulos[i] = visible && (activo || ajustes.get("__on").is_none());
            }
            "auto_clicker" => {
                // Un perfil puede ajustar la frecuencia, nunca iniciar una pulsación.
                nuevo.modulos[i] &= activo;
                if let Some(v) = ajustes.get("target_cps") {
                    let cps = v.as_f64().ok_or("invalid cps value")?;
                    nuevo.auto_clicker_cps =
                        cps.round().clamp(CPS_MINIMO as f64, CPS_MAXIMO as f64) as u32;
                }
            }
            _ => nuevo.modulos[i] = activo,
        }
        cantidad += 1;
    }
    if cantidad == 0 {
        return Err("profile has no compatible modules".into());
    }
    *cfg = nuevo;
    Ok(cantidad)
}

fn encendido(nombre: &str, ajustes: &Value) -> Result<bool, String> {
    let invalido = || format!("invalid {} settings", nombre.to_ascii_lowercase());
    match ajustes.as_object().ok_or_else(invalido)?.get("__on") {
        Some(v) => v.as_bool().ok_or_else(invalido),
        None => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Posicion, modules::indice_por_id};

    #[test]
    fn nombres_sin_extension_o_json() {
        for nombre in ["Guardado", "Mi perfil.JSON", "dos.json"] {
            assert!(nombre_valido(Path::new(nombre)));
        }
        for nombre in [".temporal", "respaldo.bak", "otro.json.zip"] {
            assert!(!nombre_valido(Path::new(nombre)));
        }
    }

    #[test]
    fn solo_importa_ajustes_compatibles_y_conserva_el_hud() {
        let mut cfg = Config {
            keystrokes: false,
            pos_keystrokes: Posicion { x: 32, y: 34 },
            pos_arraylist: Posicion { x: 78, y: 200 },
            pos_watermark: Posicion { x: 120, y: 91 },
            ..Config::default()
        };
        let debug = indice_por_id("debug").unwrap();
        let sprint = indice_por_id("sprint").unwrap();
        cfg.modulos[debug] = true;
        cfg.modulos[sprint] = true;
        let mut esperado = cfg.clone();
        esperado.watermark = false;
        esperado.arraylist = false;
        esperado.auto_clicker_cps = 16;
        esperado.modulos[indice_por_id("notifications").unwrap()] = true;
        let datos = br#"{
            "Mod Overlay": {},
            "Watermark": {"__on":false},
            "Keystrokes": {"__on":true},
            "Auto Clicker": {"__on":true,"target_cps":15.7},
            "Notifications": {"hide_ingame":false},
            "Item ESP": {"__on":true},
            "Sprint": {},
            "Fake Lag": {"__on":true},
            "Desconocido": {"__on":true}
        }"#;
        assert_eq!(aplicar(datos, &mut cfg), Ok(4));
        assert_eq!(cfg, esperado);
        assert!(!cfg.auto_clicker_activo());
        assert!(!cfg.activo("item_esp"));
        assert!(!cfg.activo("sprint"));
    }

    #[test]
    fn limita_cps_y_respeta_ocultar_avisos() {
        let mut cfg = Config::default();
        aplicar(
            br#"{"Auto Clicker":{"target_cps":300},"Notifications":{"__on":true}}"#,
            &mut cfg,
        )
        .unwrap();
        assert_eq!(cfg.auto_clicker_cps, CPS_MAXIMO);
        assert!(cfg.activo("notifications"));
        aplicar(
            br#"{"Auto Clicker":{"target_cps":-5},"Notifications":{"hide_ingame":true}}"#,
            &mut cfg,
        )
        .unwrap();
        assert_eq!(cfg.auto_clicker_cps, CPS_MINIMO);
        assert!(!cfg.activo("notifications"));
    }

    #[test]
    fn la_visibilidad_respeta_el_interruptor_y_los_perfiles_antiguos() {
        let mut cfg = Config::default();
        for (texto, esperado) in [
            (
                r#"{"Debug":{"clicks":true},"Notifications":{"hide_ingame":false}}"#,
                true,
            ),
            (
                r#"{"Debug":{"__on":false,"clicks":true},"Notifications":{"__on":false,"hide_ingame":false}}"#,
                false,
            ),
            (
                r#"{"Debug":{"__on":true},"Notifications":{"__on":true}}"#,
                true,
            ),
            (
                r#"{"Debug":{"__on":true,"clicks":false},"Notifications":{"__on":true,"hide_ingame":true}}"#,
                false,
            ),
            (r#"{"Debug":{},"Notifications":{}}"#, false),
        ] {
            assert_eq!(aplicar(texto.as_bytes(), &mut cfg), Ok(2));
            assert_eq!(cfg.activo("debug"), esperado, "{texto}");
            assert_eq!(cfg.activo("notifications"), esperado, "{texto}");
        }
    }

    #[test]
    fn un_perfil_invalido_nunca_se_aplica_parcialmente() {
        let inicial = Config::default();
        let mut cfg = inicial.clone();
        for texto in [
            "{",
            "[]",
            "{}",
            r#"{"Desconocido":{}}"#,
            r#"{"Watermark":{},"Auto Clicker":{"target_cps":"7"}}"#,
            r#"{"Watermark":{},"Notifications":{"hide_ingame":null}}"#,
            r#"{"Watermark":{},"Notifications":{"__on":false,"hide_ingame":null}}"#,
            r#"{"Watermark":{},"Debug":{"__on":42}}"#,
            r#"{"Watermark":{},"Debug":{"clicks":null}}"#,
            r#"{"Watermark":{},"Debug":{"__on":false,"clicks":null}}"#,
            r#"{"Auto Clicker":{"__on":true},"Debug":[]}"#,
        ] {
            assert!(aplicar(texto.as_bytes(), &mut cfg).is_err(), "{texto}");
            assert_eq!(cfg, inicial);
        }
        let mut grande = br#"{"Watermark":{}}"#.to_vec();
        grande.resize(LIMITE as usize + 1, b' ');
        assert!(aplicar(&grande, &mut cfg).is_err());
        assert_eq!(cfg, inicial);
    }
}
