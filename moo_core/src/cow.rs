//! Ilustraciones vectoriales del tema vaca, dibujadas con Dear ImGui sobre el
//! mismo bitmap del overlay. La interacción sigue usando las cajas de `panel`.

use crate::{
    config::Config,
    grafico::Caja,
    hud::{layout_hud, ALTO_WATERMARK},
    modules::Categoria,
    panel::{layout_hud_pagina, layout_panel},
};
use imgui::{DrawListMut, ImColor32, Ui};

const CARBON: ImColor32 = ImColor32::from_rgb(39, 41, 37);
const CREMA: ImColor32 = ImColor32::from_rgb(249, 244, 233);
const ROSA: ImColor32 = ImColor32::from_rgb(234, 157, 181);

fn rect(draw: &DrawListMut<'_>, l: f32, t: f32, r: f32, b: f32, radio: f32, color: ImColor32) {
    draw.add_rect([l, t], [r, b], color)
        .rounding(radio)
        .filled(true)
        .build();
}

fn circulo(draw: &DrawListMut<'_>, x: f32, y: f32, radio: f32, color: ImColor32) {
    draw.add_circle([x, y], radio, color).filled(true).build();
}

/// Una cara sencilla que sigue siendo reconocible a 24 px.
fn cara(draw: &DrawListMut<'_>, caja: Caja) {
    let lado = caja.ancho().min(caja.alto()).max(1) as f32;
    let escala = lado / 32.0;
    let x = caja.l as f32 + (caja.ancho() as f32 - lado) / 2.0;
    let y = caja.t as f32 + (caja.alto() as f32 - lado) / 2.0;
    let p = |v: f32| v * escala;

    // Orejas, cuernos, cabeza y la mancha del ojo izquierdo.
    circulo(draw, x + p(4.5), y + p(11.5), p(5.3), CARBON);
    circulo(draw, x + p(27.5), y + p(11.5), p(5.3), CARBON);
    rect(
        draw,
        x + p(8.0),
        y + p(2.0),
        x + p(12.0),
        y + p(9.0),
        p(2.0),
        CREMA,
    );
    rect(
        draw,
        x + p(20.0),
        y + p(2.0),
        x + p(24.0),
        y + p(9.0),
        p(2.0),
        CREMA,
    );
    rect(
        draw,
        x + p(5.0),
        y + p(5.0),
        x + p(27.0),
        y + p(30.0),
        p(8.0),
        CREMA,
    );
    rect(
        draw,
        x + p(6.0),
        y + p(7.0),
        x + p(14.0),
        y + p(17.0),
        p(3.0),
        CARBON,
    );
    circulo(draw, x + p(10.6), y + p(13.2), p(1.4), CREMA);
    circulo(draw, x + p(21.4), y + p(13.2), p(1.6), CARBON);
    rect(
        draw,
        x + p(7.0),
        y + p(18.0),
        x + p(25.0),
        y + p(29.0),
        p(5.0),
        ROSA,
    );
    circulo(draw, x + p(12.0), y + p(23.0), p(1.5), CARBON);
    circulo(draw, x + p(20.0), y + p(23.0), p(1.5), CARBON);
}

fn icono_fila(draw: &DrawListMut<'_>, caja: Caja, indice: usize) {
    let x = caja.l + 13;
    let y = caja.t + (caja.alto() - 26) / 2;
    let icono = Caja::nueva(x, y, x + 26, y + 26);
    rect(
        draw,
        x as f32,
        y as f32,
        (x + 26) as f32,
        (y + 26) as f32,
        7.0,
        CREMA,
    );
    match indice {
        0 => cara(draw, icono),
        1 => {
            for (j, ancho) in [14.0, 11.0, 16.0].into_iter().enumerate() {
                let iy = y as f32 + 6.0 + j as f32 * 6.0;
                rect(
                    draw,
                    x as f32 + 5.0,
                    iy,
                    x as f32 + 5.0 + ancho,
                    iy + 3.0,
                    1.0,
                    if j == 0 { ROSA } else { CARBON },
                );
            }
        }
        _ => {
            for (dx, dy, color) in [
                (9.0, 5.0, ROSA),
                (4.0, 12.0, CARBON),
                (11.0, 12.0, CARBON),
                (18.0, 12.0, CARBON),
            ] {
                rect(
                    draw,
                    x as f32 + dx,
                    y as f32 + dy,
                    x as f32 + dx + 5.0,
                    y as f32 + dy + 5.0,
                    1.0,
                    color,
                );
            }
        }
    }
}

/// Posiciones normalizadas sobre el arco. El valor mínimo también tiene
/// marcador, a diferencia de un módulo sin valor ni estado activo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aro {
    Vacio,
    Valor(f32),
    Rango { min: f32, max: f32 },
}

impl Aro {
    pub fn apertura(self, progreso: f32) -> Self {
        match self {
            Self::Vacio => Self::Vacio,
            Self::Valor(v) => Self::Valor(v * progreso),
            Self::Rango { min, max } => Self::Rango {
                min: min * progreso,
                max: max * progreso,
            },
        }
    }
}

/// Ilustración del módulo seleccionado. Usa solo geometría vectorial y escala
/// con la caja que recibe del panel de detalle.
pub fn medallon(ui: &Ui, caja: Caja, aro: Aro, activo: bool) {
    let lado = caja.ancho().min(caja.alto());
    if lado < 48 {
        return;
    }
    let escala = lado as f32 / 240.0;
    let origen_x = (caja.l + caja.r) as f32 * 0.5 - 120.0 * escala;
    let origen_y = (caja.t + caja.b) as f32 * 0.5 - 120.0 * escala;
    let punto = |x: f32, y: f32| [origen_x + x * escala, origen_y + y * escala];
    let radio = |v: f32| v * escala;
    let draw = ui.get_foreground_draw_list();
    let rosa = if activo {
        ImColor32::from_rgb(255, 156, 183)
    } else {
        ImColor32::from_rgb(196, 154, 174)
    };
    draw.with_clip_rect_intersect(
        [caja.l as f32, caja.t as f32],
        [caja.r as f32, caja.b as f32],
        || {
            let circulo_en = |x: f32, y: f32, r: f32, color: ImColor32| {
                draw.add_circle(punto(x, y), radio(r), color)
                    .num_segments(64)
                    .filled(true)
                    .build();
            };
            let redondeado = |l: f32, t: f32, r: f32, b: f32, esquina: f32, color: ImColor32| {
                draw.add_rect(punto(l, t), punto(r, b), color)
                    .rounding(radio(esquina))
                    .filled(true)
                    .build();
            };

            // Disco oscuro, halo cálido y un arco de progreso abierto abajo.
            circulo_en(120.0, 126.0, 110.0, ImColor32::from_rgba(0, 0, 0, 72));
            circulo_en(120.0, 120.0, 106.0, ImColor32::from_rgb(39, 34, 43));
            circulo_en(120.0, 120.0, 99.0, ImColor32::from_rgb(22, 21, 26));
            circulo_en(120.0, 120.0, 89.0, ImColor32::from_rgba(255, 212, 225, 6));
            draw.add_circle(
                punto(120.0, 120.0),
                radio(100.0),
                ImColor32::from_rgba(255, 216, 227, 25),
            )
            .num_segments(72)
            .thickness(radio(1.2))
            .build();
            let inicio = 140.0_f32.to_radians();
            let recorrido = 260.0_f32.to_radians();
            let posicion = |fraccion: f32| {
                let a = inicio + recorrido * fraccion;
                (120.0 + 107.0 * a.cos(), 120.0 + 107.0 * a.sin())
            };
            let tramo = |desde: f32, hasta: f32, color: ImColor32| {
                if hasta <= desde {
                    return;
                }
                let pasos = ((hasta - desde) * 72.0).ceil().max(2.0) as usize;
                let puntos: Vec<_> = (0..=pasos)
                    .map(|i| {
                        let (x, y) = posicion(desde + (hasta - desde) * i as f32 / pasos as f32);
                        punto(x, y)
                    })
                    .collect();
                draw.add_polyline(puntos, color)
                    .thickness(radio(6.0))
                    .build();
            };
            let marca = |valor: f32, color: ImColor32| {
                let (x, y) = posicion(valor);
                circulo_en(x, y, 8.0, ImColor32::from_rgba(255, 156, 183, 48));
                circulo_en(x, y, 6.0, ImColor32::from_rgb(37, 28, 37));
                circulo_en(x, y, 4.6, color);
            };
            tramo(0.0, 1.0, ImColor32::from_rgb(70, 59, 69));
            match aro {
                Aro::Vacio => {}
                Aro::Valor(v) => {
                    tramo(0.0, v, rosa);
                    marca(v, CREMA);
                }
                Aro::Rango { min, max } => {
                    // Solo el intervalo seleccionado queda iluminado. Al
                    // igualarse los límites se funden en un único punto.
                    tramo(min, max, rosa);
                    if min < max {
                        marca(min, CREMA);
                    }
                    marca(max, rosa);
                }
            }

            // Pequeñas manchas del disco y destellos dan profundidad sin texto.
            circulo_en(39.0, 82.0, 18.0, ImColor32::from_rgba(255, 244, 229, 12));
            redondeado(
                185.0,
                158.0,
                208.0,
                175.0,
                8.0,
                ImColor32::from_rgba(255, 156, 183, 13),
            );
            for (x, y, tamano, color) in [
                (37.0, 54.0, 6.0, ImColor32::from_rgba(255, 210, 225, 175)),
                (203.0, 69.0, 4.0, ImColor32::from_rgba(255, 244, 229, 155)),
                (199.0, 186.0, 3.0, ImColor32::from_rgba(255, 156, 183, 150)),
            ] {
                draw.add_line(punto(x - tamano, y), punto(x + tamano, y), color)
                    .thickness(radio(1.5))
                    .build();
                draw.add_line(punto(x, y - tamano), punto(x, y + tamano), color)
                    .thickness(radio(1.5))
                    .build();
                circulo_en(x, y, 1.4, color);
            }

            // Orejas y cuernos quedan detrás de la diadema acolchada.
            circulo_en(65.0, 103.0, 23.0, ImColor32::from_rgb(42, 38, 43));
            circulo_en(65.0, 103.0, 16.0, ImColor32::from_rgb(247, 239, 223));
            circulo_en(63.0, 105.0, 9.0, ImColor32::from_rgb(225, 151, 174));
            circulo_en(175.0, 103.0, 23.0, ImColor32::from_rgb(42, 38, 43));
            circulo_en(175.0, 103.0, 16.0, ImColor32::from_rgb(247, 239, 223));
            circulo_en(177.0, 105.0, 9.0, ImColor32::from_rgb(225, 151, 174));
            draw.add_triangle(
                punto(79.0, 82.0),
                punto(88.0, 55.0),
                punto(105.0, 82.0),
                ImColor32::from_rgb(217, 204, 186),
            )
            .filled(true)
            .build();
            draw.add_triangle(
                punto(135.0, 82.0),
                punto(152.0, 55.0),
                punto(161.0, 82.0),
                ImColor32::from_rgb(217, 204, 186),
            )
            .filled(true)
            .build();
            draw.add_triangle(
                punto(83.0, 80.0),
                punto(88.0, 58.0),
                punto(100.0, 80.0),
                CREMA,
            )
            .filled(true)
            .build();
            draw.add_triangle(
                punto(140.0, 80.0),
                punto(152.0, 58.0),
                punto(157.0, 80.0),
                CREMA,
            )
            .filled(true)
            .build();

            let diadema = [
                punto(59.0, 114.0),
                punto(62.0, 86.0),
                punto(76.0, 59.0),
                punto(96.0, 44.0),
                punto(120.0, 38.0),
                punto(144.0, 44.0),
                punto(164.0, 59.0),
                punto(178.0, 86.0),
                punto(181.0, 114.0),
            ];
            draw.add_polyline(diadema.to_vec(), ImColor32::from_rgb(37, 30, 40))
                .thickness(radio(18.0))
                .build();
            draw.add_polyline(diadema.to_vec(), ImColor32::from_rgb(250, 136, 170))
                .thickness(radio(10.0))
                .build();
            draw.add_polyline(
                diadema[2..7].to_vec(),
                ImColor32::from_rgba(255, 215, 226, 150),
            )
            .thickness(radio(2.5))
            .build();

            // Cabeza en dos capas: la base cálida dibuja volumen en el mentón.
            redondeado(
                69.0,
                77.0,
                174.0,
                190.0,
                43.0,
                ImColor32::from_rgb(190, 178, 162),
            );
            redondeado(
                68.0,
                73.0,
                172.0,
                184.0,
                43.0,
                ImColor32::from_rgb(249, 242, 227),
            );
            redondeado(
                73.0,
                80.0,
                166.0,
                174.0,
                38.0,
                ImColor32::from_rgba(255, 255, 248, 31),
            );
            // Mancha del ojo izquierdo y un segundo parche pequeño en la frente.
            circulo_en(95.0, 110.0, 22.0, ImColor32::from_rgb(43, 39, 43));
            redondeado(
                78.0,
                95.0,
                109.0,
                136.0,
                13.0,
                ImColor32::from_rgb(43, 39, 43),
            );
            circulo_en(148.0, 88.0, 11.0, ImColor32::from_rgb(49, 43, 45));
            circulo_en(96.0, 120.0, 4.4, ImColor32::from_rgb(20, 19, 22));
            circulo_en(147.0, 120.0, 4.4, ImColor32::from_rgb(37, 34, 36));
            circulo_en(97.2, 118.4, 1.5, ImColor32::from_rgb(255, 255, 248));
            circulo_en(148.2, 118.4, 1.5, ImColor32::from_rgb(255, 255, 248));

            // Hocico acolchado, dos fosas y una sonrisa mínima.
            redondeado(
                84.0,
                137.0,
                158.0,
                181.0,
                22.0,
                ImColor32::from_rgb(185, 105, 134),
            );
            redondeado(
                83.0,
                134.0,
                157.0,
                176.0,
                21.0,
                ImColor32::from_rgb(255, 156, 183),
            );
            redondeado(
                90.0,
                137.0,
                149.0,
                153.0,
                9.0,
                ImColor32::from_rgba(255, 238, 235, 62),
            );
            circulo_en(105.0, 155.0, 4.0, ImColor32::from_rgb(65, 40, 52));
            circulo_en(136.0, 155.0, 4.0, ImColor32::from_rgb(65, 40, 52));
            draw.add_bezier_curve(
                punto(109.0, 164.0),
                punto(116.0, 171.0),
                punto(126.0, 171.0),
                punto(133.0, 164.0),
                ImColor32::from_rgb(126, 63, 85),
            )
            .thickness(radio(2.0))
            .build();

            // Copas de auriculares sobre las orejas, con almohadillas y brillo.
            for (l, r) in [(44.0, 72.0), (168.0, 196.0)] {
                redondeado(l, 101.0, r, 151.0, 13.0, ImColor32::from_rgb(34, 29, 37));
                redondeado(
                    l + 3.0,
                    104.0,
                    r - 3.0,
                    147.0,
                    10.0,
                    ImColor32::from_rgb(218, 101, 141),
                );
                redondeado(
                    l + 7.0,
                    110.0,
                    r - 7.0,
                    140.0,
                    7.0,
                    ImColor32::from_rgb(255, 171, 195),
                );
                redondeado(
                    l + 8.0,
                    110.0,
                    l + 11.0,
                    137.0,
                    1.5,
                    ImColor32::from_rgba(255, 238, 238, 142),
                );
            }
            circulo_en(58.0, 125.0, 2.5, CREMA);
            circulo_en(182.0, 125.0, 2.5, CREMA);
        },
    );
}

/// Se compone al final del fotograma, por encima de los controles GDI.
pub fn pintar(
    ui: &Ui,
    cfg: &Config,
    w: i32,
    h: i32,
    menu_abierto: bool,
    solo_hud: bool,
    pestana: Categoria,
    scroll: usize,
) {
    let draw = ui.get_foreground_draw_list();
    let layout = layout_hud(w, h, cfg);
    let panel = (menu_abierto && !solo_hud).then(|| layout_panel(w, h));
    if cfg.watermark && !panel.is_some_and(|p| p.panel.solapa(layout.watermark)) {
        let marca = layout.watermark;
        cara(
            &draw,
            Caja::nueva(
                marca.l + 8,
                marca.t + 7,
                marca.l + 38,
                marca.t + 7 + ALTO_WATERMARK - 14,
            ),
        );
    }
    if let Some(lp) = panel {
        cara(&draw, lp.logo);
        if pestana == Categoria::Hud {
            let hp = layout_hud_pagina(&lp, scroll);
            draw.with_clip_rect_intersect(
                [hp.area_lista.l as f32, hp.area_lista.t as f32],
                [hp.area_lista.r as f32, hp.area_lista.b as f32],
                || {
                    for (i, fila) in hp.filas.into_iter().enumerate() {
                        icono_fila(&draw, fila, i);
                    }
                    if cfg.watermark && hp.previa.ancho() > 0 {
                        let (x, y) = (hp.previa.l + 20, hp.previa.t + 19);
                        cara(&draw, Caja::nueva(x, y, x + 30, y + 30));
                    }
                },
            );
        }
    }
}
