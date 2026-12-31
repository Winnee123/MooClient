//! Renderer de Dear ImGui para el bitmap GDI del overlay existente.
//!
//! ImGui genera vértices para el HUD. El backend compone esos triángulos en el
//! DIB de 32 bits que ya presenta `ventana`, sin crear otra ventana o dispositivo
//! gráfico. El hit-testing sigue siendo responsabilidad de `estado` y `panel`.

use imgui::{Context, DrawCmd, DrawData, DrawVert, TextureId, Ui};
use std::time::{Duration, Instant};

const FONT_TEXTURE: TextureId = TextureId::new(1);

pub struct ImguiRenderer {
    context: Context,
    atlas: Vec<u8>,
    atlas_width: usize,
    atlas_height: usize,
    last_frame: Instant,
}

impl ImguiRenderer {
    pub fn new() -> Result<Self, String> {
        let mut context = Context::create();
        context.set_ini_filename(None);
        let texture = context.fonts().build_rgba32_texture();
        let (atlas_width, atlas_height) = (texture.width as usize, texture.height as usize);
        let atlas = texture.data.to_vec();
        if atlas_width == 0
            || atlas_height == 0
            || atlas.len() != atlas_width.saturating_mul(atlas_height).saturating_mul(4)
        {
            return Err("No se pudo crear la fuente de ImGui".into());
        }
        context.fonts().tex_id = FONT_TEXTURE;
        Ok(Self {
            context,
            atlas,
            atlas_width,
            atlas_height,
            last_frame: Instant::now(),
        })
    }

    /// Pinta un frame sobre los píxeles BGRA, con coordenadas en el cliente del
    /// juego. GDI debe haber terminado de escribir antes de llamar aquí.
    pub fn render(&mut self, pixels: &mut [u8], width: i32, height: i32, paint: impl FnOnce(&Ui)) {
        if width <= 0 || height <= 0 || pixels.len() != width as usize * height as usize * 4 {
            return;
        }
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame)
            .max(Duration::from_micros(1));
        self.last_frame = now;
        let io = self.context.io_mut();
        io.display_size = [width as f32, height as f32];
        io.update_delta_time(dt);
        let ui = self.context.frame();
        paint(ui);
        let draw_data = self.context.render();
        rasterizar(
            draw_data,
            pixels,
            width as usize,
            height as usize,
            &self.atlas,
            self.atlas_width,
            self.atlas_height,
        );
    }
}

#[derive(Clone, Copy)]
struct Punto {
    x: f32,
    y: f32,
    uv: [f32; 2],
    color: [u8; 4],
}

fn punto(v: DrawVert, data: &DrawData) -> Punto {
    Punto {
        x: (v.pos[0] - data.display_pos[0]) * data.framebuffer_scale[0],
        y: (v.pos[1] - data.display_pos[1]) * data.framebuffer_scale[1],
        uv: v.uv,
        color: v.col,
    }
}

fn arista(a: Punto, b: Punto, x: f32, y: f32) -> f32 {
    (x - a.x) * (b.y - a.y) - (y - a.y) * (b.x - a.x)
}

/// Muestra la fuente de ImGui con filtrado bilineal. La textura se dibuja en
/// un DIB sin filtrado de GPU, por lo que el vecino más cercano hacía que los
/// bordes de letras y curvas se vieran escalonados.
fn muestra_bilineal(atlas: &[u8], ancho: usize, alto: usize, uv: [f32; 2]) -> [f32; 4] {
    let x = (uv[0].clamp(0.0, 1.0) * ancho as f32 - 0.5).clamp(0.0, (ancho - 1) as f32);
    let y = (uv[1].clamp(0.0, 1.0) * alto as f32 - 0.5).clamp(0.0, (alto - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(ancho - 1), (y0 + 1).min(alto - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mut color = [0.0; 4];
    for (canal, valor) in color.iter_mut().enumerate() {
        let p00 = atlas[(y0 * ancho + x0) * 4 + canal] as f32;
        let p10 = atlas[(y0 * ancho + x1) * 4 + canal] as f32;
        let p01 = atlas[(y1 * ancho + x0) * 4 + canal] as f32;
        let p11 = atlas[(y1 * ancho + x1) * 4 + canal] as f32;
        *valor = (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy;
    }
    color
}

fn rasterizar(
    data: &DrawData,
    pixels: &mut [u8],
    width: usize,
    height: usize,
    atlas: &[u8],
    atlas_width: usize,
    atlas_height: usize,
) {
    for list in data.draw_lists() {
        let indices = list.idx_buffer();
        let vertices = list.vtx_buffer();
        for command in list.commands() {
            let DrawCmd::Elements { count, cmd_params } = command else {
                // Este HUD no registra callbacks; se ignoran comandos externos.
                continue;
            };
            if cmd_params.texture_id != FONT_TEXTURE {
                continue;
            }
            let clip = cmd_params.clip_rect;
            let scale = data.framebuffer_scale;
            let origin = data.display_pos;
            let left = ((clip[0] - origin[0]) * scale[0]).floor().max(0.0) as i32;
            let top = ((clip[1] - origin[1]) * scale[1]).floor().max(0.0) as i32;
            let right = ((clip[2] - origin[0]) * scale[0]).ceil().min(width as f32) as i32;
            let bottom = ((clip[3] - origin[1]) * scale[1]).ceil().min(height as f32) as i32;
            if left >= right || top >= bottom {
                continue;
            }
            let start = cmd_params.idx_offset;
            let end = start.saturating_add(count).min(indices.len());
            let Some(command_indices) = indices.get(start..end) else {
                continue;
            };
            for tri in command_indices.chunks_exact(3) {
                let Some(v0) = vertices.get(cmd_params.vtx_offset + tri[0] as usize) else {
                    continue;
                };
                let Some(v1) = vertices.get(cmd_params.vtx_offset + tri[1] as usize) else {
                    continue;
                };
                let Some(v2) = vertices.get(cmd_params.vtx_offset + tri[2] as usize) else {
                    continue;
                };
                let [a, b, c] = [punto(*v0, data), punto(*v1, data), punto(*v2, data)];
                dibujar_triangulo(
                    [a, b, c],
                    [left, top, right, bottom],
                    pixels,
                    width,
                    atlas,
                    atlas_width,
                    atlas_height,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpola_el_atlas_en_bordes_de_las_fuentes() {
        let atlas = [
            0, 0, 0, 0, 100, 100, 100, 100, 200, 200, 200, 200, 255, 255, 255, 255,
        ];
        let centro = muestra_bilineal(&atlas, 2, 2, [0.5, 0.5]);
        assert!((centro[3] - 138.75).abs() < 0.01);
    }

    #[test]
    fn compone_triangulo_y_conserva_color_key_fuera_de_el() {
        let vertice = |x, y| Punto {
            x,
            y,
            uv: [0.0, 0.0],
            color: [255, 0, 0, 255],
        };
        let mut pixels = vec![255, 0, 255, 0].repeat(4 * 4);
        dibujar_triangulo(
            [vertice(0.0, 0.0), vertice(4.0, 0.0), vertice(0.0, 4.0)],
            [0, 0, 4, 4],
            &mut pixels,
            4,
            &[255, 255, 255, 255],
            1,
            1,
        );
        assert_eq!(&pixels[(1 * 4 + 1) * 4..][..4], &[0, 0, 255, 255]);
        assert_eq!(&pixels[(3 * 4 + 3) * 4..][..3], &[255, 0, 255]);
    }
}

#[allow(clippy::too_many_arguments)]
fn dibujar_triangulo(
    [a, b, c]: [Punto; 3],
    clip: [i32; 4],
    pixels: &mut [u8],
    width: usize,
    atlas: &[u8],
    atlas_width: usize,
    atlas_height: usize,
) {
    let area = arista(a, b, c.x, c.y);
    if !area.is_finite() || area.abs() < 0.001 {
        return;
    }
    let [left, top, right, bottom] = clip;
    let x0 = (a.x.min(b.x).min(c.x).floor() as i32).max(left);
    let y0 = (a.y.min(b.y).min(c.y).floor() as i32).max(top);
    let x1 = (a.x.max(b.x).max(c.x).ceil() as i32).min(right);
    let y1 = (a.y.max(b.y).max(c.y).ceil() as i32).min(bottom);
    for y in y0..y1 {
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let weights = [
                arista(b, c, px, py) / area,
                arista(c, a, px, py) / area,
                arista(a, b, px, py) / area,
            ];
            if weights.iter().any(|&v| v < -0.0001) {
                continue;
            }
            let uv = [
                a.uv[0] * weights[0] + b.uv[0] * weights[1] + c.uv[0] * weights[2],
                a.uv[1] * weights[0] + b.uv[1] * weights[1] + c.uv[1] * weights[2],
            ];
            let texture = muestra_bilineal(atlas, atlas_width, atlas_height, uv);
            let mut src = [0.0; 4];
            for channel in 0..4 {
                src[channel] = (a.color[channel] as f32 * weights[0]
                    + b.color[channel] as f32 * weights[1]
                    + c.color[channel] as f32 * weights[2])
                    * texture[channel]
                    / 255.0;
            }
            let alpha = src[3] / 255.0;
            if alpha <= 0.0 {
                continue;
            }
            let dst = &mut pixels[(y as usize * width + x as usize) * 4..][..4];
            // El HUD usa color key magenta. No mezclar bordes con magenta:
            // un píxel mixto quedaría visible como un halo fucsia.
            if dst[0] == 255 && dst[1] == 0 && dst[2] == 255 {
                if alpha < 0.5 {
                    continue;
                }
                dst[0] = src[2].round() as u8;
                dst[1] = src[1].round() as u8;
                dst[2] = src[0].round() as u8;
            } else {
                let inv = 1.0 - alpha;
                dst[0] = (src[2] * alpha + dst[0] as f32 * inv).round() as u8;
                dst[1] = (src[1] * alpha + dst[1] as f32 * inv).round() as u8;
                dst[2] = (src[0] * alpha + dst[2] as f32 * inv).round() as u8;
            }
            dst[3] = 255;
        }
    }
}
