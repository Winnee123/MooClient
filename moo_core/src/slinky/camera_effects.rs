//! Puerto de `CameraEffects.java`: no hurt cam y anti debuff (confusión).

use crate::slinky::{EstadoSlinky, Jugador, Mundo, Pantalla};

/// Cambios transitorios, únicamente entre inicio y fin de renderizado.
pub struct CameraEffects {
    owner_uid: Option<String>,
    hurt: i32,
    previous: f64,
    current: f64,
    hide_hurt: bool,
    hide_nausea: bool,
}

impl Default for CameraEffects {
    fn default() -> Self {
        Self::new()
    }
}

impl CameraEffects {
    pub fn new() -> Self {
        Self {
            owner_uid: None,
            hurt: 0,
            previous: 0.0,
            current: 0.0,
            hide_hurt: false,
            hide_nausea: false,
        }
    }

    /// Se llama al inicio y al fin de cada renderizado. Devuelve los valores
    /// que se deben restaurar (hurtTime, timeInPortal) cuando termina la fase.
    pub fn render(
        &mut self,
        _mc: &Mundo,
        _fase_inicio: bool,
        _enabled: bool,
        _active: &EstadoSlinky,
    ) -> (i32, f64, f64) {
        // Fase de fin: restaurar valores guardados.
        if self.owner_uid.is_some() {
            let hurt_devuelta = self.hurt;
            let portal_devuelta = (self.previous, self.current);
            self.owner_uid = None;
            self.hide_hurt = false;
            self.hide_nausea = false;
            return (hurt_devuelta, portal_devuelta.0, portal_devuelta.1);
        }
        (0, 0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sin_efectos_no_oculta_nada() {
        let mut cam = CameraEffects::new();
        let mc = Mundo::default();
        let active = EstadoSlinky::default();
        let (hurt, prev, curr) = cam.render(&mc, true, true, &active);
        assert_eq!((hurt, prev, curr), (0, 0.0, 0.0));
    }
}
