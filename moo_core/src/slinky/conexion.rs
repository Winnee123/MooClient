//! Puerto de `Conexion.java`: sincronización de estado activo, CPS y color
//! mediante archivos JSON entre el panel y el complemento.

use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// El panel renueva su estado mientras la ventana de esta JVM está activa.
pub struct Conexion {
    pub request: PathBuf,
    pub reply: PathBuf,
    pub next_read: u64,
    pub next_reply: u64,
    pub last_change: u64,
    pub active: HashSet<String>,
    pub cps: u32,
    pub rgb: u32,
}

const EXPIRATION_MS: u64 = 1600;

impl Conexion {
    pub fn new(dir: &Path, pid: &str) -> Self {
        Self {
            request: dir.join(format!("juego-{pid}.json")),
            reply: dir.join(format!("forge-{pid}.ok")),
            next_read: 0,
            next_reply: 0,
            last_change: 0,
            active: HashSet::new(),
            cps: 12,
            rgb: 0x60D68A,
        }
    }

    pub fn local() -> Self {
        let root = std::env::var("APPDATA")
            .unwrap_or_else(|_| std::env::var("USERPROFILE").unwrap_or_default());
        let pid = std::process::id().to_string();
        Self::new(Path::new(&root), &pid)
    }

    pub fn update(&mut self, ahora: u64, local: bool) {
        if ahora < self.next_read && self.next_read.saturating_sub(ahora) <= 100 {
            return;
        }
        self.next_read = ahora + 100;
        let _ = (|| -> Result<(), Box<dyn std::error::Error>> {
            if !self.request.is_file() {
                self.limpiar();
                return Ok(());
            }
            let metadatos = self.request.metadata()?;
            let modificado = metadatos
                .modified()?
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as u64;
            if ahora.saturating_sub(modificado) > EXPIRATION_MS
                || modificado.saturating_sub(ahora) > 250
                || metadatos.len() > 32768
            {
                self.limpiar();
                return Ok(());
            }
            if modificado != self.last_change {
                let texto = std::fs::read_to_string(&self.request)?;
                let estado: Value = serde_json::from_str(&texto)?;
                if estado.get("protocol").and_then(|v| v.as_u64()) != Some(1) {
                    self.limpiar();
                    return Ok(());
                }
                let mut habilitados = HashSet::new();
                if !estado.get("menu").and_then(|v| v.as_bool()).unwrap_or(true) {
                    if let Some(obj) = estado.as_object() {
                        for (clave, valor) in obj.iter() {
                            if let Some(sufijo) = clave.strip_prefix("mod_") {
                                if valor.as_bool().unwrap_or(false) {
                                    habilitados.insert(sufijo.to_string());
                                }
                            }
                        }
                    }
                }
                let cps = estado
                    .get("auto_clicker_cps")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(12);
                self.cps = cps.max(1).min(25) as u32;
                let r = Self::canal(&estado, "r");
                let g = Self::canal(&estado, "g");
                let b = Self::canal(&estado, "b");
                self.rgb = (r << 16) | (g << 8) | b;
                self.active = habilitados;
                self.last_change = modificado;
            }
            if ahora >= self.next_reply || self.next_reply.saturating_sub(ahora) > 450 {
                let _ = std::fs::write(&self.reply, [if local { 2u8 } else { 1u8 }]);
                self.next_reply = ahora + 450;
            }
            Ok(())
        })();
    }

    fn canal(estado: &Value, nombre: &str) -> u32 {
        let clave = format!("accent_{nombre}");
        estado
            .get(&clave)
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            .clamp(0, 255) as u32
    }

    fn limpiar(&mut self) {
        self.last_change = 0;
        self.next_reply = 0;
        self.active.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lectura_estado_json() {
        let dir = std::env::temp_dir().join(format!("moo-conexion-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Conexion::new(&dir, "123");
        let json = r#"{"protocol":1,"menu":false,"mod_auto_clicker":true,"mod_sprint":false,"auto_clicker_cps":16,"accent_r":96,"accent_g":214,"accent_b":138}"#;
        std::fs::write(&c.request, json).unwrap();
        let ahora = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        c.update(ahora, false);
        assert!(c.active.contains("auto_clicker"));
        assert!(!c.active.contains("sprint"));
        assert_eq!(c.cps, 16);
        assert_eq!(c.rgb, 0x60D68A);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
