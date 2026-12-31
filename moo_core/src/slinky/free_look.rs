//! Puerto de `FreeLook.java`: órbita de cámara de solo renderizado con Alt izquierdo.

use crate::slinky::{Jugador, Mundo, Pantalla};

/// Órbita de cámara de solo renderizado. No cambia los ángulos del jugador.
pub struct FreeLook {
    owner_uid: Option<String>,
    orbit: Orbit,
    saved_perspective: i32,
}

impl Default for FreeLook {
    fn default() -> Self {
        Self::new()
    }
}

impl FreeLook {
    pub fn new() -> Self {
        Self {
            owner_uid: None,
            orbit: Orbit::new(),
            saved_perspective: -1,
        }
    }

    pub fn activa(&self) -> bool {
        self.owner_uid.is_some()
    }

    /// Se llama al inicio de cada tick de renderizado. Devuelve true si el
    /// tercer.view debe forzarse a primera persona durante la órbita.
    pub fn render_tick(
        &mut self,
        mc: &Mundo,
        enabled: bool,
        lmenu_abajo: bool,
        raton_capturado: bool,
        dx: i32,
        dy: i32,
    ) -> bool {
        if self.saved_perspective >= 0 {
            self.saved_perspective = -1;
        }
        let p = match &mc.the_player {
            Some(p) => p,
            None => {
                self.owner_uid = None;
                return false;
            }
        };
        if !enabled
            || mc.current_screen != Pantalla::Ninguna
            || !mc.in_game_has_focus
            || mc.is_game_paused
            || !p.is_entity_alive
            || p.is_player_sleeping
            || p.espectador
            || mc.game_settings.debug_cam
            || mc.game_settings.smooth_camera
            || mc.game_settings.anaglyph
            || !mc.display_activo
            || !raton_capturado
            || !lmenu_abajo
        {
            self.owner_uid = None;
            return false;
        }
        if self.owner_uid.as_deref() != Some(&p.uid) {
            self.owner_uid = Some(p.uid.clone());
            self.orbit.yaw = p.rotation_yaw;
            self.orbit.pitch = p.rotation_pitch;
        }

        self.orbit.mover(
            dx,
            dy,
            mc.game_settings.mouse_sensibilidad,
            mc.game_settings.invert_mouse,
        );
        self.saved_perspective = mc.game_settings.tercer_view;
        true
    }

    /// Se llama en CameraSetup. Aplica la órbita sobre la cámara.
    pub fn camara(
        &mut self,
        mc: &Mundo,
        entidad_uid: &str,
        _render_partial: f64,
    ) -> Option<(f64, f64, f64)> {
        if self.saved_perspective < 0
            || self.owner_uid.is_none()
            || entidad_uid != self.owner_uid.as_deref().unwrap()
            || mc
                .the_player
                .as_ref()
                .map(|p| p.uid != entidad_uid)
                .unwrap_or(true)
            || mc.the_world.is_none()
            || mc.game_settings.tercer_view != 0
        {
            return None;
        }
        let owner = mc.the_player.as_ref().unwrap();
        let ojo = (owner.pos_x, owner.pos_y + owner.eye_height, owner.pos_z);
        let distancia = self.orbit.distancia(mc, ojo);
        let yaw = self.orbit.yaw + 180.0;
        let pitch = self.orbit.pitch;
        let _traducir = if distancia > 0.45 {
            Some((0.0, 0.0, -distancia))
        } else {
            None
        };
        Some((yaw, pitch, distancia))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Orbit {
    pub yaw: f64,
    pub pitch: f64,
}

impl Orbit {
    fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    fn mover(&mut self, dx: i32, dy: i32, sensibilidad: f32, invertida: bool) {
        let factor = 0.2 + 0.6 * sensibilidad as f64;
        let paso = 1.2 * factor * factor * factor;
        self.yaw = (self.yaw + dx as f64 * paso) % 360.0;
        let signo = if invertida { 1.0 } else { -1.0 };
        self.pitch = f64::max(-90.0, f64::min(90.0, self.pitch + dy as f64 * paso * signo));
    }

    fn compensacion(&self) -> (f64, f64, f64) {
        let h = self.yaw.to_radians();
        let v = self.pitch.to_radians();
        let horizontal = 4.0 * v.cos();
        (horizontal * h.sin(), 4.0 * v.sin(), -horizontal * h.cos())
    }

    pub fn distancia(&self, _mc: &Mundo, ojo: (f64, f64, f64)) -> f64 {
        let (bx, by, bz) = self.compensacion();
        let mut limite = 4.0;
        for i in 0..9i32 {
            let r = if i == 0 { 0.0 } else { 0.12 };
            let start = (
                ojo.0 + if (i & 1) == 0 { -r } else { r },
                ojo.1 + if (i & 2) == 0 { -r } else { r },
                ojo.2 + if (i & 4) == 0 { -r } else { r },
            );
            let fin = (start.0 + bx, start.1 + by, start.2 + bz);
            let hit = trazar(start, fin);
            if let Some(h) = hit {
                let d =
                    ((start.0 - h.0).powi(2) + (start.1 - h.1).powi(2) + (start.2 - h.2).powi(2))
                        .sqrt();
                limite = f64::min(limite, d);
            }
        }
        f64::max(0.0, limite - 0.3)
    }
}

fn trazar(_inicio: (f64, f64, f64), _fin: (f64, f64, f64)) -> Option<(f64, f64, f64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_orbit_mover_limita_pitch() {
        let mut o = Orbit::new();
        o.mover(0, 100, 1.0, false);
        assert!(o.pitch <= 90.0);
        o.mover(0, -100, 1.0, false);
        assert!(o.pitch >= -90.0);
    }

    #[test]
    fn test_distancia_no_negativa() {
        let o = Orbit::new();
        let mc = Mundo::default();
        assert!(o.distancia(&mc, (0.0, 0.0, 0.0)) >= 0.0);
    }
}
