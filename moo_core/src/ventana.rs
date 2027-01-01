//! Ventana propia del launcher. El procedimiento de Win32 nunca toma prestada
//! la aplicación, ni siquiera durante llamadas síncronas como SetWindowPos.

use crate::{grafico, imgui_renderer::ImguiRenderer, App};
use std::{
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WAIT_FAILED, WPARAM},
        Graphics::Gdi::{
            ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush,
            GetDC, ReleaseDC, SelectObject, SetBkMode, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
            BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE,
                VK_RSHIFT,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
                GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
                IsWindowVisible, LoadCursorW, MsgWaitForMultipleObjectsEx, PeekMessageW,
                RegisterClassExW, SetForegroundWindow, SetWindowLongW, SetWindowPos, ShowWindow,
                TranslateMessage, UnregisterClassW, UpdateLayeredWindow, GWL_EXSTYLE, HWND_TOPMOST,
                IDC_ARROW, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SWP_FRAMECHANGED,
                SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, ULW_ALPHA, ULW_COLORKEY, WM_CHAR,
                WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_MOUSEWHEEL, WM_PAINT, WM_QUIT, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WNDCLASSEXW,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
};

const CLASE: *const u16 = w!("MooClient.DesktopHUD");
const CLAVE: u32 = grafico::rgb(255, 0, 255);
const CAPA: u32 = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
const HUD: u32 = CAPA | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
type Geometria = (i32, i32, i32, i32);

fn error(accion: &str) -> String {
    format!("{accion}: {}", std::io::Error::last_os_error())
}

unsafe extern "system" fn procedimiento(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_ERASEBKGND {
        return 1;
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

struct Buffer {
    dc: HDC,
    bitmap: HBITMAP,
    previo: HGDIOBJ,
    bits: *mut u8,
    medidas: (i32, i32),
}

impl Buffer {
    unsafe fn crear(dc: HDC, ancho: i32, alto: i32) -> Result<Self, String> {
        let mut mem = Self {
            dc: CreateCompatibleDC(dc),
            bitmap: null_mut(),
            previo: null_mut(),
            bits: null_mut(),
            medidas: (ancho, alto),
        };
        if mem.dc.is_null() {
            return Err(error("CreateCompatibleDC"));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ancho,
                biHeight: -alto, // fila cero arriba, igual que las coordenadas de ImGui
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        mem.bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if mem.bitmap.is_null() {
            return Err(error("CreateDIBSection"));
        }
        mem.bits = bits.cast();
        if mem.bits.is_null() {
            return Err("createdibsection: out of memory".into());
        }
        mem.previo = SelectObject(mem.dc, mem.bitmap);
        if mem.previo.is_null() {
            return Err(error("SelectObject"));
        }
        SetBkMode(mem.dc, TRANSPARENT as i32);
        Ok(mem)
    }

    unsafe fn pixels(&mut self) -> &mut [u8] {
        let (w, h) = self.medidas;
        unsafe { std::slice::from_raw_parts_mut(self.bits, w as usize * h as usize * 4) }
    }

    // Publish pixels and transparency in a single operation. Switching from
    // the menu must not leave its opacity or an empty redirected DC on screen.
    unsafe fn presentar(&self, hwnd: HWND, menu: bool, editor: bool) -> Result<(), String> {
        let (cx, cy) = self.medidas;
        let origen = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: if editor { 170 } else { 212 },
            AlphaFormat: 0,
        };
        let ok = UpdateLayeredWindow(
            hwnd,
            null_mut(),
            null(),
            &SIZE { cx, cy },
            self.dc,
            &origen,
            CLAVE,
            if menu { &blend } else { null() },
            if menu { ULW_ALPHA } else { ULW_COLORKEY },
        );
        if ok == 0 {
            return Err(error("UpdateLayeredWindow"));
        }
        Ok(())
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            if !self.previo.is_null() {
                SelectObject(self.dc, self.previo);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

struct Ventana {
    instancia: HINSTANCE,
    hwnd: HWND,
    juego: HWND,
    buffer: Option<Buffer>,
    imgui: ImguiRenderer,
    app: App,
    interactiva: bool,
    con_foco: bool,
    shift: bool,
    captura: bool,
    repintar: bool,
}

impl Drop for Ventana {
    fn drop(&mut self) {
        unsafe {
            self.liberar();
            self.app.ocultar();
            if !self.hwnd.is_null() && IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
            UnregisterClassW(CLASE, self.instancia);
        }
    }
}

/// Revisa únicamente la ventana activa o la que dio paso a nuestro menú.
unsafe fn destino(juego: HWND, es_juego: fn(&str) -> bool) -> Option<(u32, Geometria)> {
    if juego.is_null() || IsWindowVisible(juego) == 0 || IsIconic(juego) != 0 {
        return None;
    }
    let mut pid = 0;
    if GetWindowThreadProcessId(juego, &mut pid) == 0 || pid == std::process::id() {
        return None;
    }
    let mut titulo = [0u16; 512];
    let n = GetWindowTextW(juego, titulo.as_mut_ptr(), titulo.len() as i32);
    if n <= 0 || !es_juego(&String::from_utf16_lossy(&titulo[..n as usize])) {
        return None;
    }
    let mut rect = RECT::default();
    let mut p = POINT::default();
    if GetClientRect(juego, &mut rect) == 0 || ClientToScreen(juego, &mut p) == 0 {
        return None;
    }
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    (w > 0 && h > 0).then_some((pid, (p.x, p.y, w, h)))
}

impl Ventana {
    unsafe fn crear() -> Result<Self, String> {
        let app = App::default();
        let imgui = ImguiRenderer::new()?;
        let instancia = GetModuleHandleW(null());
        let clase = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: CLASE,
            ..Default::default()
        };
        if RegisterClassExW(&clase) == 0 {
            return Err(error("RegisterClassExW"));
        }
        let hwnd = CreateWindowExW(
            HUD,
            CLASE,
            w!("mooclient hud"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instancia,
            null(),
        );
        if hwnd.is_null() {
            UnregisterClassW(CLASE, instancia);
            return Err(error("CreateWindowExW"));
        }
        let v = Self {
            instancia,
            hwnd,
            juego: null_mut(),
            buffer: None,
            imgui,
            app,
            interactiva: false,
            con_foco: false,
            shift: false,
            captura: false,
            repintar: false,
        };
        Ok(v)
    }

    unsafe fn liberar(&mut self) {
        if self.captura {
            self.captura = false;
            if GetCapture() == self.hwnd {
                ReleaseCapture();
            }
            self.app.soltar();
        }
    }

    unsafe fn ocultar(&mut self) {
        if self.app.st.visible {
            ShowWindow(self.hwnd, SW_HIDE);
            self.liberar();
            self.app.ocultar();
            self.juego = null_mut();
            self.interactiva = false;
            self.con_foco = false;
            self.buffer = None;
        }
    }

    unsafe fn pintar(&mut self, w: i32, h: i32) -> Result<(), String> {
        let dc = GetDC(self.hwnd);
        if dc.is_null() {
            return Err(error("GetDC"));
        }
        let resultado = (|| {
            if self.buffer.as_ref().map(|b| b.medidas) != Some((w, h)) {
                self.buffer = Some(Buffer::crear(dc, w, h)?);
            }
            let mem = self.buffer.as_mut().unwrap();
            self.app.pintar(mem.dc, w, h);
            // GDI termina de escribir el DIB antes de que ImGui componga sus
            // triángulos sobre los mismos píxeles.
            GdiFlush();
            self.imgui
                .render(mem.pixels(), w, h, |ui| self.app.pintar_imgui(ui, w, h));
            mem.presentar(
                self.hwnd,
                self.app.st.menu_abierto,
                self.app.st.editando_hud || self.app.st.arrastre.is_some(),
            )
        })();
        ReleaseDC(self.hwnd, dc);
        resultado
    }

    unsafe fn actualizar(
        &mut self,
        es_juego: fn(&str) -> bool,
        fin: &AtomicBool,
    ) -> Result<(), String> {
        let activa = GetForegroundWindow();
        if activa == self.hwnd {
            self.con_foco = true;
        } else if activa != self.juego || self.con_foco {
            self.ocultar();
            self.juego = activa;
        }
        let Some((pid, geometria)) = destino(self.juego, es_juego) else {
            self.ocultar();
            return Ok(());
        };
        let nueva = !self.app.st.visible;
        let cambio = nueva || geometria != self.app.st.geometria;
        self.app.st.visible = true;
        self.app.st.geometria = geometria;
        if self.captura && GetCapture() != self.hwnd {
            self.liberar();
        }
        let shift = GetAsyncKeyState(VK_RSHIFT as i32) < 0;
        // Una tecla que ya venía pulsada al cambiar de aplicación no abre el menú.
        if !nueva && shift && !self.shift && self.app.st.edicion.is_none() {
            self.liberar();
            self.app.alternar(false);
        }
        self.shift = shift;
        let menu = self.app.st.menu_abierto;
        let transicion = nueva || self.interactiva != menu;
        let (x, y, w, h) = geometria;
        if transicion {
            let estilo = if menu { CAPA } else { HUD };
            if SetWindowLongW(self.hwnd, GWL_EXSTYLE, estilo as i32) == 0 {
                return Err(error("SetWindowLongW"));
            }
        }
        if cambio || transicion {
            let flags = SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            if SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, w, h, flags) == 0 {
                return Err(error("SetWindowPos"));
            }
        }
        self.repintar |= self.app.st.animar_aro(Instant::now());
        if self.app.tick(pid, fin) || self.repintar || cambio || transicion {
            self.pintar(w, h)?;
            self.repintar = false;
        }
        if transicion {
            if menu {
                if GetForegroundWindow() == self.juego && SetForegroundWindow(self.hwnd) != 0 {
                    SetFocus(self.hwnd);
                }
                // Si Windows conserva el foco en el juego, un clic normal
                // todavía puede activar el menú. Nunca se fuerza la entrada.
                self.con_foco = GetForegroundWindow() == self.hwnd;
            } else {
                self.liberar();
                if GetForegroundWindow() == self.hwnd {
                    SetForegroundWindow(self.juego);
                }
                self.con_foco = false;
            }
            self.interactiva = menu;
        }
        Ok(())
    }

    unsafe fn mensaje(&mut self, msg: &MSG) {
        if msg.hwnd == self.hwnd && msg.message == WM_PAINT {
            // DefWindowProc valida la región. Agrupamos las actualizaciones
            // para transferir al escritorio un único bitmap por fotograma.
            self.repintar = true;
        }
        if msg.hwnd != self.hwnd || !self.app.st.menu_abierto || GetForegroundWindow() != self.hwnd
        {
            DispatchMessageW(msg);
            return;
        }
        self.con_foco = true;
        if let Some(edicion) = self.app.st.edicion.as_mut() {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_TAB};
            match msg.message {
                WM_KEYDOWN => {
                    let tecla = msg.wParam as u16;
                    match tecla {
                        VK_ESCAPE => self.app.st.edicion = None,
                        VK_RETURN | VK_TAB => {
                            if edicion.completo() {
                                self.app.confirmar_edicion();
                            }
                        }
                        _ => {
                            if !edicion.mover(tecla) {
                                TranslateMessage(msg);
                            }
                        }
                    }
                    self.repintar = true;
                    return;
                }
                WM_CHAR => {
                    if let Some(c) = char::from_u32(msg.wParam as u32) {
                        edicion.escribir(c);
                    }
                    self.repintar = true;
                    return;
                }
                _ => {}
            }
        }
        if (msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN)
            && self.app.st.capturando_tecla_auto_clicker
        {
            // La captura usa los mensajes de la ventana existente del menú.
            // Esc cancela; las autorepeticiones no asignan otra tecla.
            if msg.lParam & (1 << 30) == 0 {
                if msg.wParam == VK_ESCAPE as usize {
                    self.app.st.cancelar_captura_auto_clicker();
                } else if self.app.st.registrar_tecla_auto_clicker(msg.wParam as u32) {
                    self.app.guardar();
                }
                self.repintar = true;
            }
            return;
        }
        let x = msg.lParam as i16 as i32;
        let y = (msg.lParam >> 16) as i16 as i32;
        match msg.message {
            WM_MOUSEMOVE => self.app.mover(x, y),
            WM_LBUTTONDOWN => {
                self.app.clic(x, y);
                if self.app.st.menu_abierto {
                    SetCapture(self.hwnd);
                    self.captura = true;
                }
            }
            WM_LBUTTONUP if self.captura => {
                self.app.mover(x, y);
                self.liberar();
            }
            WM_RBUTTONDOWN => {
                self.app.clic_derecho(x, y);
            }
            WM_MOUSEWHEEL => self.app.rueda((msg.wParam >> 16) as i16 as i32),
            WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize && msg.lParam & (1 << 30) == 0 => {
                self.liberar();
                self.app.alternar(true);
            }
            _ => {
                DispatchMessageW(msg);
                return;
            }
        }
        self.repintar = true;
    }
}

#[cfg(test)]
#[test]
fn capas_del_hud_y_menu_se_presentan_en_la_misma_ventana() {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
    // Exercise the native presentation path on a never-shown window. No input
    // focus or game process is required, even for the menu transitions.
    unsafe {
        let hwnd = CreateWindowExW(
            HUD,
            w!("STATIC"),
            w!("MooClient test"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let dc = GetDC(hwnd);
        let mut buffer = Buffer::crear(dc, 1280, 720).unwrap();
        ReleaseDC(hwnd, dc);
        for (menu, editor) in [(false, false), (true, false), (true, true), (false, false)] {
            assert_ne!(
                SetWindowLongW(hwnd, GWL_EXSTYLE, if menu { CAPA } else { HUD } as i32),
                0
            );
            buffer.pixels().fill(if menu { 40 } else { 255 });
            buffer.presentar(hwnd, menu, editor).unwrap();
            let mut r = RECT::default();
            assert_ne!(GetWindowRect(hwnd, &mut r), 0);
            assert_eq!((r.right - r.left, r.bottom - r.top), (1280, 720));
            assert_eq!(IsWindowVisible(hwnd), 0);
        }
        DestroyWindow(hwnd);
    }
}

pub(crate) fn ejecutar(fin: Arc<AtomicBool>, es_juego: fn(&str) -> bool) -> Result<(), String> {
    unsafe {
        let mut ventana = Ventana::crear()?;
        let mut msg = MSG::default();
        let mut proximo = Instant::now();
        while !fin.load(Ordering::Acquire) {
            // Limitar la tanda evita que una ráfaga de movimientos atrase el HUD.
            for _ in 0..128 {
                if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                    break;
                }
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                ventana.mensaje(&msg);
            }
            if fin.load(Ordering::Acquire) || IsWindow(ventana.hwnd) == 0 {
                break;
            }
            let ahora = Instant::now();
            if ahora >= proximo {
                ventana.actualizar(es_juego, &fin)?;
                let ms = if ventana.app.st.visible { 16 } else { 80 };
                proximo = ahora + Duration::from_millis(ms);
                if let Some(clic) = ventana.app.siguiente_click() {
                    proximo = proximo.min(clic);
                }
            }
            let espera = proximo
                .saturating_duration_since(Instant::now())
                .as_millis() as u32;
            if MsgWaitForMultipleObjectsEx(0, null(), espera + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
                == WAIT_FAILED
            {
                return Err(error("MsgWaitForMultipleObjectsEx"));
            }
        }
        Ok(())
    }
}
