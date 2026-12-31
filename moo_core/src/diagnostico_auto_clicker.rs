//! Conteos acotados para saber por qué el Auto Clicker no llega al juego.
//! Sólo escribe una línea cada dos segundos, hasta veinte por sesión.

use std::{
    fs::OpenOptions,
    io::Write,
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy)]
pub enum EstadoEntrada {
    Menu = 0,
    SinFoco = 1,
    Boton = 2,
    Esperando = 3,
    Enviado = 4,
    ErrorEnvio = 5,
}

#[derive(Default)]
pub struct DiagnosticoAutoClicker {
    inicio: Option<Instant>,
    conteos: [u32; 6],
    cursor_visible: u32,
    reportes: u8,
}

impl DiagnosticoAutoClicker {
    pub fn observar(
        &mut self,
        estado: EstadoEntrada,
        cursor_visible: bool,
        ahora: Instant,
        dir: &Path,
        pid: u32,
    ) {
        if self.reportes >= 20 {
            return;
        }
        self.conteos[estado as usize] += 1;
        self.cursor_visible += u32::from(cursor_visible);
        let inicio = *self.inicio.get_or_insert(ahora);
        if ahora.duration_since(inicio) < Duration::from_secs(2) {
            return;
        }
        self.inicio = Some(ahora);
        self.reportes += 1;
        let [menu, foco, boton, espera, enviados, fallos] = self.conteos;
        self.conteos = [0; 6];
        let cursor = std::mem::take(&mut self.cursor_visible);
        let marca = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let ruta = dir.join("autoclicker.log");
        if let Ok(mut archivo) = OpenOptions::new().create(true).append(true).open(ruta) {
            let _ = writeln!(
                archivo,
                "ms={marca} pid={pid} menu={menu} sin_foco={foco} cursor_visible={cursor} boton_inactivo={boton} esperando={espera} enviados={enviados} fallos_envio={fallos}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registra_un_resumen_acotado() {
        let dir = std::env::temp_dir().join(format!(
            "moo-diagnostico-autoclicker-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let archivo = dir.join("autoclicker.log");
        let mut diagnostico = DiagnosticoAutoClicker::default();
        let inicio = Instant::now();
        diagnostico.observar(EstadoEntrada::Esperando, true, inicio, &dir, 123);
        assert!(!archivo.exists());
        diagnostico.observar(
            EstadoEntrada::Enviado,
            true,
            inicio + Duration::from_secs(2),
            &dir,
            123,
        );
        let texto = std::fs::read_to_string(&archivo).unwrap();
        assert!(texto.contains("pid=123"));
        assert!(texto.contains("cursor_visible=2"));
        std::fs::remove_file(archivo).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
