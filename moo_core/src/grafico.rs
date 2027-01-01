//! Utilidades GDI y paletas del HUD y el ClickGUI.

use crate::config::Color;
use windows_sys::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::{
        CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, Ellipse, FillRect,
        RoundRect, SelectObject, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
        DEFAULT_CHARSET, DEFAULT_PITCH, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT,
        OUT_DEFAULT_PRECIS, PS_SOLID,
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caja {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Caja {
    pub const fn nueva(l: i32, t: i32, r: i32, b: i32) -> Self {
        Self { l, t, r, b }
    }

    pub fn contiene(self, x: i32, y: i32) -> bool {
        x >= self.l && x < self.r && y >= self.t && y < self.b
    }

    pub fn solapa(self, otra: Caja) -> bool {
        self.l < otra.r && self.r > otra.l && self.t < otra.b && self.b > otra.t
    }

    pub fn ancho(self) -> i32 {
        self.r - self.l
    }

    pub fn alto(self) -> i32 {
        self.b - self.t
    }

    pub fn rect(self) -> RECT {
        RECT {
            left: self.l,
            top: self.t,
            right: self.r,
            bottom: self.b,
        }
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn a_utf16(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(Some(0)).collect()
}

#[derive(Clone, Copy, Debug)]
pub struct Tema {
    pub acento: COLORREF,
    pub acento_claro: COLORREF,
    pub borde: COLORREF,
    pub borde_suave: COLORREF,
    pub fondo: COLORREF,
    pub fondo2: COLORREF,
    pub texto: COLORREF,
    pub texto_dim: COLORREF,
}

/// El HUD sobre el mundo conserva fondos oscuros para resultar legible tanto
/// sobre cielo claro como sobre cuevas. El acento sigue siendo configurable.
pub fn tema(acento: Color) -> Tema {
    Tema {
        acento: acento.colorref(),
        acento_claro: acento.mezclar(Color::new(243, 249, 255), 90).colorref(),
        borde: rgb(77, 89, 111),
        borde_suave: rgb(51, 61, 81),
        fondo: rgb(14, 18, 28),
        fondo2: rgb(30, 37, 51),
        texto: rgb(245, 248, 255),
        texto_dim: rgb(184, 196, 217),
    }
}

pub fn tema_panel() -> Tema {
    let mut t = tema(Color::new(255, 148, 179));
    t.borde_suave = rgb(44, 51, 68);
    t.fondo = rgb(16, 19, 29);
    t.fondo2 = rgb(29, 34, 48);
    t
}

/// Mantiene el recorte del contenedor aun cuando el panel usa coordenadas a escala.
pub unsafe fn degradado(hdc: HDC, c: Caja, arriba: u32, abajo: u32) {
    use windows_sys::Win32::Graphics::Gdi::{
        GdiGradientFill, GRADIENT_FILL_RECT_V, GRADIENT_RECT, TRIVERTEX,
    };
    let punto = |x, y, tono: u32| TRIVERTEX {
        x,
        y,
        Red: ((tono & 255) << 8) as u16,
        Green: (tono & 0xff00) as u16,
        Blue: ((tono >> 8) & 0xff00) as u16,
        Alpha: 0,
    };
    let puntos = [punto(c.l, c.t, arriba), punto(c.r, c.b, abajo)];
    let rect = GRADIENT_RECT {
        UpperLeft: 0,
        LowerRight: 1,
    };
    GdiGradientFill(
        hdc,
        puntos.as_ptr(),
        2,
        std::ptr::from_ref(&rect).cast(),
        1,
        GRADIENT_FILL_RECT_V,
    );
}

pub unsafe fn superficie(hdc: HDC, c: Caja, radio: i32, arriba: u32, abajo: u32, borde: u32) {
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPath, EndPath, RestoreDC, SaveDC, SelectClipPath, RGN_AND,
    };
    if c.ancho() <= 0 || c.alto() <= 0 {
        return;
    }
    pintar_relleno(hdc, c, radio, abajo, borde, 1);
    if c.ancho() <= 3 || c.alto() <= 3 || arriba == abajo {
        return;
    }
    let estado = SaveDC(hdc);
    if estado == 0 {
        return;
    }
    let d = 2 * (radio - 1).max(0);
    if BeginPath(hdc) != 0
        && RoundRect(hdc, c.l + 1, c.t + 1, c.r - 1, c.b - 1, d, d) != 0
        && EndPath(hdc) != 0
        && SelectClipPath(hdc, RGN_AND) != 0
    {
        degradado(hdc, c, arriba, abajo);
    }
    RestoreDC(hdc, estado);
}

pub fn titulo(nombre: &str) -> String {
    nombre
        .split_whitespace()
        .map(|p| match p {
            "esp" | "gui" | "hud" | "cps" | "afk" | "fps" | "tnt" => p.to_ascii_uppercase(),
            _ => {
                let mut palabra = p.to_owned();
                if let Some(inicio) = palabra.get_mut(..1) {
                    inicio.make_ascii_uppercase();
                }
                palabra
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Mezcla dos COLORREF con el mismo criterio que `Color::mezclar`.
pub fn mezclar_ref(a: COLORREF, b: COLORREF, peso_b: u8) -> COLORREF {
    let ca = Color::new(
        (a & 0xFF) as u8,
        ((a >> 8) & 0xFF) as u8,
        ((a >> 16) & 0xFF) as u8,
    );
    let cb = Color::new(
        (b & 0xFF) as u8,
        ((b >> 8) & 0xFF) as u8,
        ((b >> 16) & 0xFF) as u8,
    );
    ca.mezclar(cb, peso_b).colorref()
}

pub unsafe fn pintar_relleno(
    hdc: HDC,
    caja: Caja,
    radio: i32,
    relleno: COLORREF,
    borde: COLORREF,
    grosor: i32,
) {
    let pincel: HBRUSH = unsafe { CreateSolidBrush(relleno) };
    let pluma = unsafe { CreatePen(PS_SOLID, grosor.max(1), borde) };
    let pincel_previo = unsafe { SelectObject(hdc, pincel) };
    let pluma_previa = unsafe { SelectObject(hdc, pluma) };
    unsafe {
        RoundRect(hdc, caja.l, caja.t, caja.r, caja.b, radio * 2, radio * 2);
        SelectObject(hdc, pincel_previo);
        SelectObject(hdc, pluma_previa);
        DeleteObject(pincel);
        DeleteObject(pluma);
    }
}

/// Dibuja solo el marco rectangular de una caja.
pub unsafe fn contorno(hdc: HDC, caja: Caja, color: COLORREF, grosor: i32) {
    let g = grosor.max(1);
    let pincel = unsafe { CreateSolidBrush(color) };
    let tiras = [
        Caja::nueva(caja.l, caja.t, caja.r, caja.t + g),
        Caja::nueva(caja.l, caja.b - g, caja.r, caja.b),
        Caja::nueva(caja.l, caja.t, caja.l + g, caja.b),
        Caja::nueva(caja.r - g, caja.t, caja.r, caja.b),
    ];
    for tira in tiras {
        let rc = tira.rect();
        unsafe { FillRect(hdc, &rc, pincel) };
    }
    unsafe { DeleteObject(pincel) };
}

pub unsafe fn crear_fuente(tamano: i32, peso: u32, nombre: &str) -> HFONT {
    let nombre = a_utf16(nombre);
    unsafe {
        CreateFontW(
            -tamano,
            0,
            0,
            0,
            peso as i32,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            u32::from(OUT_DEFAULT_PRECIS),
            u32::from(CLIP_DEFAULT_PRECIS),
            u32::from(CLEARTYPE_QUALITY),
            u32::from(DEFAULT_PITCH),
            nombre.as_ptr(),
        )
    }
}

pub unsafe fn escribir(
    hdc: HDC,
    texto: &str,
    caja: Caja,
    fuente: HFONT,
    color: COLORREF,
    formato: u32,
) {
    let texto = a_utf16(texto);
    let mut rc = caja.rect();
    let previa = unsafe { SelectObject(hdc, fuente) };
    unsafe {
        SetTextColor(hdc, color);
        DrawTextW(
            hdc,
            texto.as_ptr(),
            (texto.len() - 1) as i32,
            &mut rc,
            formato | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(hdc, previa);
    }
}

/// Pista y pulgar escalan juntos para la lista y la vista de ajustes.
pub unsafe fn pintar_interruptor(hdc: HDC, caja: Caja, activo: bool, tema: &Tema) {
    let (fondo, color) = if activo {
        (tema.acento, rgb(255, 249, 244))
    } else {
        (rgb(58, 68, 89), rgb(192, 203, 224))
    };
    let radio = caja.alto() / 2;
    let cx = if activo {
        caja.r - radio
    } else {
        caja.l + radio
    };
    unsafe {
        superficie(
            hdc,
            caja,
            radio,
            mezclar_ref(fondo, tema.texto, 24),
            fondo,
            mezclar_ref(fondo, tema.texto, 36),
        );
        pintar_circulo(
            hdc,
            cx,
            caja.t + radio + 1,
            radio - 2,
            mezclar_ref(fondo, tema.fondo, 85),
            fondo,
        );
        pintar_circulo(hdc, cx, caja.t + radio, radio - 2, color, color);
    }
}

/// Caja del interruptor alineado a la derecha dentro de una fila.
pub fn caja_interruptor(fila: Caja) -> Caja {
    let cy = (fila.t + fila.b) / 2;
    Caja::nueva(fila.r - 46, cy - 8, fila.r - 14, cy + 8)
}

/// Botón circular (pulgar de slider / perilla).
pub unsafe fn pintar_circulo(
    hdc: HDC,
    cx: i32,
    cy: i32,
    radio: i32,
    relleno: COLORREF,
    borde: COLORREF,
) {
    let pincel = unsafe { CreateSolidBrush(relleno) };
    let pluma = unsafe { CreatePen(PS_SOLID, 1, borde) };
    let pincel_previo = unsafe { SelectObject(hdc, pincel) };
    let pluma_previa = unsafe { SelectObject(hdc, pluma) };
    unsafe {
        Ellipse(hdc, cx - radio, cy - radio, cx + radio, cy + radio);
        SelectObject(hdc, pincel_previo);
        SelectObject(hdc, pluma_previa);
        DeleteObject(pincel);
        DeleteObject(pluma);
    }
}
