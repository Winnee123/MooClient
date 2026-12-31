//! Puerto de `Visuals.java`: ESP de jugadores/ítems/bloques/cofres,
//! name tags, pointers, indicators y trayectorias.

use crate::slinky::{DibujoVisual, Entidad, EstadoSlinky, Golpe, Jugador, Mundo, MundoEstado};

/// Renderizado local. Las marcas del mundo conservan la prueba de profundidad.
pub struct Visuals {
    players: Vec<f64>,
    projectiles: Vec<f64>,
    player_count: usize,
    projectile_count: usize,
}

const ALERT: u32 = 0xff7959;

impl Default for Visuals {
    fn default() -> Self {
        Self::new()
    }
}

impl Visuals {
    pub fn new() -> Self {
        Self {
            players: vec![0.0; 32],
            projectiles: vec![0.0; 16],
            player_count: 0,
            projectile_count: 0,
        }
    }

    /// Renderiza ESP en el mundo. Devuelve la lista de elementos a dibujar.
    pub fn render(&mut self, mc: &Mundo, active: &EstadoSlinky, _rgb: u32) -> Vec<DibujoVisual> {
        let mut dibujos = Vec::new();
        self.player_count = 0;
        self.projectile_count = 0;
        if active.modulos_activos.is_empty()
            || mc.the_world.is_none()
            || mc.the_player.is_none()
            || mc.hide_gui
        {
            return dibujos;
        }
        let boxes = active.modulos_activos.contains("player_esp");
        let items = active.modulos_activos.contains("item_esp");
        let names = active.modulos_activos.contains("name_tags");
        let pointers = active.modulos_activos.contains("pointers");
        let indicators = active.modulos_activos.contains("indicators");
        let blocks = active.modulos_activos.contains("block_esp");
        let chests = active.modulos_activos.contains("chest_esp");
        let path = active.modulos_activos.contains("trajectories");
        let entities = boxes || items || names || pointers || indicators;
        if !(entities || blocks || chests || path) {
            return dibujos;
        }

        let self_jugador = mc.the_player.as_ref().unwrap();

        // block ESP
        if blocks {
            if let Some(g) = &mc.object_mouse_over {
                if g.tipo_bloque {
                    dibujos.push(DibujoVisual::CajaBloque {
                        min_x: g.block_x as f64 - 0.004,
                        min_y: g.block_y as f64 - 0.004,
                        min_z: g.block_z as f64 - 0.004,
                        max_x: g.block_x as f64 + 1.004,
                        max_y: g.block_y as f64 + 1.004,
                        max_z: g.block_z as f64 + 1.004,
                    });
                }
            }
        }

        // chest ESP
        if chests {
            if let Some(w) = &mc.the_world {
                for tile in &w.loaded_tile_entity_list {
                    if !(tile.es_cofre || tile.es_cofre_ender) || tile.invalida {
                        continue;
                    }
                    dibujos.push(DibujoVisual::CajaCofre {
                        min_x: tile.x as f64 + 0.05,
                        min_y: tile.y as f64,
                        min_z: tile.z as f64 + 0.05,
                        max_x: tile.x as f64 + 0.95,
                        max_y: tile.y as f64 + 0.89,
                        max_z: tile.z as f64 + 0.95,
                    });
                }
            }
        }

        // trayectoria
        if path {
            if let Some(tray) = Self::trayectoria(mc) {
                dibujos.push(DibujoVisual::Trayectoria { puntos: tray });
            }
        }

        if !entities {
            return dibujos;
        }

        let mut remaining = 96;
        let entidades = mc
            .the_world
            .as_ref()
            .map(|w| w.loaded_entity_list.clone())
            .unwrap_or_default();
        for e in entidades {
            if e.uid == self_jugador.uid || e.muerto {
                continue;
            }
            let player = (boxes || names || pointers) && !e.es_item && !e.es_proyectil;
            let drop = items && e.es_item;
            let missile = indicators && e.es_proyectil;
            if !(player || drop || missile) || e.invisible || e.invisible_al_jugador {
                continue;
            }
            if player && (e.espectador || !e.entidad_viva) {
                continue;
            }
            let dist2 = distancia_cuadrada(self_jugador, &e);
            if dist2 > if drop { 24.0 * 24.0 } else { 48.0 * 48.0 } {
                continue;
            }
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            if !puede_ver(self_jugador, &e) {
                continue;
            }
            let x = interpolar(e.last_tick_pos_x, e.pos_x, 1.0);
            let y = interpolar(e.last_tick_pos_y, e.pos_y, 1.0);
            let z = interpolar(e.last_tick_pos_z, e.pos_z, 1.0);
            if (player && boxes) || drop {
                let (min_x, min_y, min_z, max_x, max_y, max_z) = e.bounding_box;
                dibujos.push(DibujoVisual::CajaBloque {
                    min_x: min_x + (x - e.pos_x) - 0.025,
                    min_y: min_y + (y - e.pos_y) - 0.025,
                    min_z: min_z + (z - e.pos_z) - 0.025,
                    max_x: max_x + (x - e.pos_x) + 0.025,
                    max_y: max_y + (y - e.pos_y) + 0.025,
                    max_z: max_z + (z - e.pos_z) + 0.025,
                });
            }
            if player && names && !e.es_sneaking {
                dibujos.push(DibujoVisual::EspJugador {
                    nombre: e.nombre.clone(),
                    x,
                    y: y + e.height + 0.65,
                    z,
                });
            }
            let dx = x - 0.0;
            let dz = z - 0.0;
            if player && pointers && self.player_count < self.players.len() {
                self.players[self.player_count] = Self::bearing(dx, dz, 0.0);
                self.player_count += 1;
            }
            if missile
                && self.projectile_count < self.projectiles.len()
                && Self::incoming(
                    dx,
                    y - 0.0 - self_jugador.height / 2.0,
                    dz,
                    e.motion_x,
                    e.motion_y,
                    e.motion_z,
                )
            {
                self.projectiles[self.projectile_count] = Self::bearing(dx, dz, 0.0);
                self.projectile_count += 1;
            }
        }

        // overlay (punteros e indicadores en pantalla)
        let show_players = self.player_count > 0 && pointers;
        let show_alerts = self.projectile_count > 0 && indicators;
        if show_players || show_alerts {
            for i in 0..self.player_count {
                dibujos.push(DibujoVisual::Puntero {
                    angulo: self.players[i],
                });
            }
            for i in 0..self.projectile_count {
                dibujos.push(DibujoVisual::Indicador {
                    angulo: self.projectiles[i],
                });
            }
        }

        dibujos
    }

    /// Predicción de trayectoria (bow, poción, huevo, bola de nieve, perla de ender).
    fn trayectoria(mc: &Mundo) -> Option<Vec<(f64, f64, f64)>> {
        let p = mc.the_player.as_ref()?;
        let held = p.inventory.main.get(p.inventory.current_item as usize)?;
        let stack = (*held)?;
        let (mut gravity, mut speed, mut pitch_offset) = (0.03f64, 1.5f64, 0.0f64);
        let item = stack.item_tipo;
        if item == "arco" {
            let _usando = p.is_using_item;
            speed = 3.0;
            if speed < 0.3 {
                return None;
            }
            gravity = 0.05;
        } else if item == "pocion" {
            speed = 0.5;
            gravity = 0.05;
            pitch_offset = -20.0;
        } else if item == "botella_experiencia" {
            speed = 0.7;
            gravity = 0.07;
            pitch_offset = -20.0;
        } else if item != "huevo" && item != "bola_nieve" && item != "perla_ender" {
            return None;
        }
        let yaw = p.rotation_yaw.to_radians();
        let pitch = p.rotation_pitch.to_radians();
        let eye_x = p.pos_x;
        let eye_y = p.pos_y + p.eye_height - 0.1;
        let eye_z = p.pos_z;
        let mut pos = (
            eye_x - yaw.cos() * 0.16,
            eye_y - 0.1,
            eye_z - yaw.sin() * 0.16,
        );
        let vx = -yaw.sin() * (pitch + pitch_offset.to_radians()).cos();
        let vy = -(pitch + pitch_offset.to_radians()).sin();
        let vz = yaw.cos() * (pitch + pitch_offset.to_radians()).cos();
        let largo = (vx * vx + vy * vy + vz * vz).sqrt();
        let (mut vx, mut vy, mut vz) = (vx / largo, vy / largo, vz / largo);
        vx *= speed;
        vy *= speed;
        vz *= speed;
        let mut puntos = vec![(pos.0, pos.1, pos.2)];
        for _ in 0..100 {
            let siguiente = (pos.0 + vx, pos.1 + vy, pos.2 + vz);
            let celda = (siguiente.0 as i32, siguiente.1 as i32, siguiente.2 as i32);
            if !cargar_bloque(mc, celda.0, celda.1, celda.2) {
                break;
            }
            let hit = trazar_bloques(mc, pos, siguiente);
            pos = hit.as_ref().map(|h| h.hit_vec).unwrap_or(siguiente);
            puntos.push(pos);
            if hit.is_some() {
                break;
            }
            let _agua = es_agua(mc, celda);
            let drag = 0.99f64;
            vx *= drag;
            vy = vy * drag - gravity;
            vz *= drag;
        }
        Some(puntos)
    }

    /// Ángulo horario respecto del centro superior del HUD, con +Z como rumbo cero.
    pub fn bearing(dx: f64, dz: f64, yaw: f64) -> f64 {
        (-dx).atan2(dz) - yaw.to_radians()
    }

    /// Predice si un proyectil se acerca al jugador.
    pub fn incoming(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64) -> bool {
        let speed_sq = vx * vx + vy * vy + vz * vz;
        if speed_sq < 0.005 {
            return false;
        }
        let t = -(x * vx + y * vy + z * vz) / speed_sq;
        if t <= 0.0 || t > 25.0 {
            return false;
        }
        let xf = x + t * vx;
        let yf = y + t * vy;
        let zf = z + t * vz;
        xf * xf + yf * yf + zf * zf <= 2.5 * 2.5
    }

    /// Velocidad de arco según ticks de tensión.
    pub fn bow_speed(ticks: i32) -> f64 {
        let t = f64::max(0.0, ticks as f64) / 20.0;
        f64::min(3.0, t * t + 2.0 * t)
    }
}

fn distancia_cuadrada(a: &Jugador, b: &Entidad) -> f64 {
    let dx = b.pos_x - a.pos_x;
    let dy = b.pos_y - a.pos_y;
    let dz = b.pos_z - a.pos_z;
    dx * dx + dy * dy + dz * dz
}

fn interpolar(a: f64, b: f64, partial: f64) -> f64 {
    a + (b - a) * partial
}

fn puede_ver(_p: &Jugador, _e: &Entidad) -> bool {
    true
}

fn cargar_bloque(_mc: &Mundo, _x: i32, _y: i32, _z: i32) -> bool {
    true
}

fn trazar_bloques(_mc: &Mundo, _inicio: (f64, f64, f64), _fin: (f64, f64, f64)) -> Option<Golpe> {
    None
}

fn es_agua(_mc: &Mundo, _celda: (i32, i32, i32)) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bearing_y_incoming() {
        let _ang = Visuals::bearing(1.0, 0.0, 0.0);
        // Proyectil viniendo directamente hacia el jugador.
        assert!(Visuals::incoming(1.0, 0.0, 0.0, -1.0, 0.0, 0.0));
        // Proyectil alejándose.
        assert!(!Visuals::incoming(1.0, 0.0, 0.0, 1.0, 0.0, 0.0));
    }

    #[test]
    fn test_bow_speed() {
        assert_eq!(Visuals::bow_speed(0), 0.0);
        assert!((Visuals::bow_speed(20) - 3.0).abs() < f64::EPSILON);
        assert!(Visuals::bow_speed(1) < 0.3);
    }

    #[test]
    fn test_render_sin_entidades_devuelve_vacío() {
        let mut v = Visuals::new();
        let mc = Mundo::default();
        let active = EstadoSlinky::default();
        let dibujos = v.render(&mc, &active, 0x60D68A);
        assert!(dibujos.is_empty());
    }
}
