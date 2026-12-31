use sha2::{Digest, Sha256};
use std::{
    ffi::{c_void, OsString},
    fs::{self, OpenOptions},
    io::{self, Write},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Component, Path, PathBuf, Prefix},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, COLORREF, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT,
        RECT, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
    },
    Graphics::Gdi::{
        BeginPaint, CreateFontW, CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteObject,
        DrawTextW, Ellipse, EndPaint, FillRect, GetStockObject, LineTo, MoveToEx, RoundRect,
        SelectObject, SetBkMode, SetTextColor, SetWindowRgn, UpdateWindow, CLEARTYPE_QUALITY,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
        DT_VCENTER, FW_SEMIBOLD, HDC, HOLLOW_BRUSH, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID,
        TRANSPARENT,
    },
    System::{
        Diagnostics::{
            Debug::WriteProcessMemory,
            ToolHelp::{
                CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W,
                TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32,
            },
        },
        LibraryLoader::{GetModuleHandleW, GetProcAddress},
        Memory::{
            VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
        },
        Threading::{
            CreateRemoteThread, GetExitCodeThread, OpenProcess, QueryFullProcessImageNameW,
            WaitForSingleObject, PROCESS_CREATE_THREAD, PROCESS_QUERY_INFORMATION,
            PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ,
            PROCESS_VM_WRITE,
        },
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetSystemMetrics, KillTimer, LoadCursorW, MessageBoxA, PostQuitMessage, RegisterClassExW,
        SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW,
        TranslateMessage, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, MSG,
        SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SW_SHOWNOACTIVATE, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_PAINT, WM_TIMER,
        WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    },
};

/// Módulos que MooClient puede cargar en el proceso del juego una vez
/// verificada la membresía.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modulo {
    Slinky,
    MooClient,
}

struct Integrada {
    modulo: Modulo,
    dll: &'static str,
    bytes: &'static [u8],
    sha256: &'static str,
    log: &'static str,
}

const LIBSLINKY: &[u8] = include_bytes!("../../modules/libslinky.dll");

const INTEGRADAS: [Integrada; 1] = [
    Integrada {
        modulo: Modulo::Slinky,
        dll: "libslinky.dll",
        bytes: LIBSLINKY,
        sha256: "960920fcb0aa564dec994b3bc19f0cd7e2be90959c4dc8caff78631287938a43",
        log: "slinky-init.log",
    },
];

impl Modulo {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Slinky => "Slinky",
            Self::MooClient => "MooClient",
        }
    }

    fn integrada(self) -> &'static Integrada {
        INTEGRADAS
            .iter()
            .find(|i| i.modulo == self)
            .expect("cada módulo tiene su binario integrado")
    }
}

const ESPERA_CARGA: Duration = Duration::from_secs(1);
const INTERVALO: Duration = Duration::from_millis(400);
const ESPERA_RESULTADO: Duration = Duration::from_secs(8);
const REINTENTO: Duration = Duration::from_secs(3);
// Lunar puede tardar varios minutos en terminar de inicializar sus clases; se
// reintenta durante bastante más que ese arranque antes de rendirse.
const MAX_INTENTOS: u32 = 120;
const TIMEOUT_HILO_MS: u32 = 15_000;

#[derive(Debug)]
struct FalloInyeccion {
    detalle: String,
    fatal: bool,
}

impl FalloInyeccion {
    fn reintentable(detalle: impl Into<String>) -> Self {
        Self {
            detalle: detalle.into(),
            fatal: false,
        }
    }

    fn fatal(detalle: impl Into<String>) -> Self {
        Self {
            detalle: detalle.into(),
            fatal: true,
        }
    }
}

impl std::fmt::Display for FalloInyeccion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detalle)
    }
}

#[derive(Debug)]
pub enum ResultadoInyeccion {
    Ok { pid: u32 },
    Fallo { mensaje: String, fatal: bool },
}

pub struct Prueba {
    iniciada: bool,
    detener: Arc<AtomicBool>,
    resultado: Option<Receiver<(Modulo, ResultadoInyeccion)>>,
    modulo: Option<Modulo>,
}

impl Default for Prueba {
    fn default() -> Self {
        Self {
            iniciada: false,
            detener: Arc::new(AtomicBool::new(false)),
            resultado: None,
            modulo: None,
        }
    }
}

impl Prueba {
    /// Inicia la carga del módulo elegido tras verificar la membresía. Si ya
    /// hay una carga en curso o terminada para el mismo módulo, no la repite;
    /// si se elige otro, cancela la espera anterior.
    pub fn iniciar(&mut self, modulo: Modulo) {
        if modulo == Modulo::MooClient {
            self.detener();
            return;
        }
        if self.iniciada && self.modulo == Some(modulo) {
            return;
        }
        if self.iniciada {
            self.detener();
        }
        self.iniciada = true;
        self.modulo = Some(modulo);
        if !cfg!(test) {
            self.lanzar(modulo);
        }
    }

    /// Indica si hay una carga iniciada o ya completada para el módulo actual.
    #[cfg(test)]
    pub fn activa(&self) -> bool {
        self.iniciada
    }

    /// Cancela cualquier espera o reintento en curso y permite iniciar de
    /// nuevo la vigilancia tras un acceso posterior.
    pub fn detener(&mut self) {
        self.detener.store(true, Ordering::Release);
        self.resultado = None;
        self.iniciada = false;
        self.modulo = None;
    }

    fn lanzar(&mut self, modulo: Modulo) {
        let raiz = match std::env::current_exe().and_then(|p| {
            p.parent().map(Path::to_path_buf).ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "No hay carpeta del ejecutable")
            })
        }) {
            Ok(raiz) => raiz,
            Err(_) => return,
        };
        let detener = Arc::new(AtomicBool::new(false));
        self.detener = Arc::clone(&detener);
        let (tx, rx) = mpsc::channel();
        self.resultado = Some(rx);
        let hilo_tx = tx.clone();
        let hilo = thread::Builder::new()
            .name("moo-inyeccion".into())
            .spawn(move || {
                let resultado = match vigilar(&raiz, &detener, modulo) {
                    Ok(pid) => ResultadoInyeccion::Ok { pid },
                    Err(error) => ResultadoInyeccion::Fallo {
                        mensaje: error.to_string(),
                        fatal: error.fatal,
                    },
                };
                let _ = hilo_tx.send((modulo, resultado));
            });
        if hilo.is_err() {
            let _ = tx.send((
                modulo,
                ResultadoInyeccion::Fallo {
                    mensaje: "No se pudo iniciar el hilo de inyección".into(),
                    fatal: true,
                },
            ));
        }
    }

    /// Devuelve el módulo y resultado de la inyección terminada, si lo hay, y
    /// deja de recibirlo. Una conexión cerrada sin resultado se reporta como
    /// fallo. Tras un fallo se permite volver a intentarlo.
    pub fn tomar_resultado(&mut self) -> Option<(Modulo, ResultadoInyeccion)> {
        let rx = self.resultado.as_mut()?;
        match rx.try_recv() {
            Ok((modulo, resultado)) => {
                self.resultado = None;
                if matches!(resultado, ResultadoInyeccion::Fallo { .. }) {
                    self.iniciada = false;
                    self.modulo = None;
                }
                Some((modulo, resultado))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                let modulo = self.modulo.unwrap_or(Modulo::Slinky);
                self.resultado = None;
                self.iniciada = false;
                self.modulo = None;
                Some((
                    modulo,
                    ResultadoInyeccion::Fallo {
                        mensaje: "El hilo de inyección terminó sin informar".into(),
                        fatal: true,
                    },
                ))
            }
        }
    }
}

fn verificar_archivo(ruta: &Path, esperado: &str) -> Result<PathBuf, String> {
    let ruta = ruta.canonicalize().map_err(|e| format!("Archivo: {e}"))?;
    let datos = fs::read(&ruta).map_err(|e| format!("Lectura: {e}"))?;
    let obtenido = format!("{:x}", Sha256::digest(&datos));
    if obtenido != esperado {
        return Err("El SHA-256 no coincide con la DLL revisada".into());
    }
    Ok(ruta)
}

fn preparar_dll_en(carpeta: &Path, modulo: Modulo) -> Result<(PathBuf, PathBuf), String> {
    let info = modulo.integrada();
    let obtenido = format!("{:x}", Sha256::digest(info.bytes));
    if obtenido != info.sha256 {
        return Err(format!(
            "La {} integrada no coincide con el SHA-256 esperado ({obtenido})",
            info.dll
        ));
    }
    let version = info
        .sha256
        .get(..16)
        .ok_or_else(|| "SHA-256 de la DLL inválido".to_string())?;
    let directorio = carpeta.join(version);
    fs::create_dir_all(&directorio)
        .map_err(|e| format!("No se pudo crear {}: {e}", directorio.display()))?;
    let destino = directorio.join(info.dll);
    if verificar_archivo(&destino, info.sha256).is_err() {
        let _ = fs::remove_file(&destino);
        let mut temporal = tempfile::NamedTempFile::new_in(&directorio)
            .map_err(|e| format!("No se pudo crear la DLL temporal: {e}"))?;
        temporal
            .write_all(info.bytes)
            .map_err(|e| format!("No se pudo escribir {}: {e}", info.dll))?;
        temporal
            .as_file()
            .sync_all()
            .map_err(|e| format!("No se pudo sincronizar {}: {e}", info.dll))?;
        temporal
            .persist(&destino)
            .map_err(|e| format!("No se pudo guardar {}: {}", destino.display(), e.error))?;
    }
    let ruta = verificar_archivo(&destino, info.sha256)?;
    Ok((ruta, directorio.join(info.log)))
}

fn preparar_dll_embebida(modulo: Modulo) -> Result<(PathBuf, PathBuf), String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|ruta| ruta.is_absolute())
        .ok_or_else(|| "No se encontró la carpeta LOCALAPPDATA".to_string())?;
    preparar_dll_en(&base.join("Moo Client").join("modules"), modulo)
}

fn ruta_para_windows(ruta: &Path) -> PathBuf {
    let mut componentes = ruta.components();
    let Some(Component::Prefix(prefijo)) = componentes.next() else {
        return ruta.to_path_buf();
    };
    let mut normal = match prefijo.kind() {
        Prefix::VerbatimDisk(letra) => PathBuf::from(format!("{}:", letra as char)),
        Prefix::VerbatimUNC(servidor, recurso) => {
            let mut raiz = OsString::from(r"\\");
            raiz.push(servidor);
            raiz.push(r"\");
            raiz.push(recurso);
            PathBuf::from(raiz)
        }
        _ => return ruta.to_path_buf(),
    };
    for componente in componentes {
        normal.push(componente.as_os_str());
    }
    normal
}

fn texto_ancho(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain(Some(0)).collect()
}

fn error_windows_con(codigo: u32, operacion: &str) -> String {
    format!(
        "{operacion}: {} (Windows {codigo})",
        io::Error::from_raw_os_error(codigo as i32)
    )
}

fn error_windows(operacion: &str) -> String {
    error_windows_con(unsafe { GetLastError() }, operacion)
}

fn ruta_proceso(pid: u32) -> Option<PathBuf> {
    let proceso = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if proceso.is_null() {
        return None;
    }
    let mut nombre = vec![0u16; 32768];
    let mut longitud = nombre.len() as u32;
    let correcto =
        unsafe { QueryFullProcessImageNameW(proceso, 0, nombre.as_mut_ptr(), &mut longitud) };
    unsafe { CloseHandle(proceso) };
    if correcto == 0 || longitud == 0 {
        return None;
    }
    Some(PathBuf::from(OsString::from_wide(
        &nombre[..longitud as usize],
    )))
}

fn es_java(ruta: &Path) -> bool {
    ruta.file_name()
        .and_then(|nombre| nombre.to_str())
        .is_some_and(|nombre| {
            nombre.eq_ignore_ascii_case("javaw.exe") || nombre.eq_ignore_ascii_case("java.exe")
        })
}

fn modulo_cargado(pid: u32, nombre: &str) -> bool {
    let instantanea =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
    if instantanea.is_null() || instantanea == INVALID_HANDLE_VALUE {
        return false;
    }
    let mut entrada: MODULEENTRY32W = unsafe { std::mem::zeroed() };
    entrada.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
    let mut encontrado = false;
    if unsafe { Module32FirstW(instantanea, &mut entrada) } != 0 {
        loop {
            let fin = entrada
                .szModule
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entrada.szModule.len());
            if String::from_utf16_lossy(&entrada.szModule[..fin]).eq_ignore_ascii_case(nombre) {
                encontrado = true;
                break;
            }
            if unsafe { Module32NextW(instantanea, &mut entrada) } == 0 {
                break;
            }
        }
    }
    unsafe { CloseHandle(instantanea) };
    encontrado
}

fn es_error_fatal(codigo: i32) -> bool {
    matches!(codigo, 1000 | 1001 | 1003 | 1004 | 1005 | 1006)
}

fn describir_error(codigo: i32) -> String {
    match codigo {
        1000 => "no se encontró jvm.dll en el proceso".into(),
        1001 => "no se encontró JNI_GetCreatedJavaVMs".into(),
        1002 => "no se encontró el hilo \"Client thread\" de Minecraft".into(),
        1003 => "versión de Minecraft/Lunar no soportada".into(),
        1004 => "no se pudo leer USERPROFILE".into(),
        1005 => "sin memoria".into(),
        1006 => "no se pudo resolver la ruta de configuración".into(),
        1020 | 1021 => "el manejador de paquetes de Minecraft/Netty aún no está disponible".into(),
        2000 => "falló la reflexión de hilos de Java".into(),
        2001 => "RegisterNatives falló".into(),
        2002 => "no hay ninguna JVM creada en el proceso".into(),
        2003 => "no se pudo adjuntar el hilo a la JVM".into(),
        2004 => "no se pudo resolver una clase/método de Minecraft o JVMTI".into(),
        2005 => "NewGlobalRef falló".into(),
        2006 => "DefineClass de los hooks de Slinky falló".into(),
        11000..=11007 => "error al reescribir bytecode de Minecraft".into(),
        12000..=12116 => {
            let jvmti = codigo - 12000;
            let detalle = match jvmti {
                21 => "clase inválida",
                22 => "clase no preparada",
                40 => "duplicado",
                41 => "no encontrado",
                60 => "formato de clase inválido",
                62 => "falló la verificación de la clase",
                63..=72 => "cambio no soportado al retransformar la clase",
                79 => "clase no modificable",
                98 => "JVMTI no disponible",
                99 => "falta capacidad JVMTI",
                103 => "argumento ilegal",
                110 => "JVMTI sin memoria",
                112 => "fase JVMTI incorrecta",
                _ => "error de JVMTI",
            };
            format!("{detalle} (JVMTI {jvmti})")
        }
        _ => format!("código interno {codigo}"),
    }
}

fn tamano_archivo(ruta: &Path) -> u64 {
    fs::metadata(ruta).map(|m| m.len()).unwrap_or(0)
}

/// Busca en `slinky-init.log`, a partir de `desde`, la línea `pid=<pid> err=<n>`.
fn leer_resultado_log(ruta_log: &Path, desde: u64, pid: u32) -> Option<i32> {
    let datos = fs::read(ruta_log).ok()?;
    let desde = (desde as usize).min(datos.len());
    let texto = String::from_utf8_lossy(&datos[desde..]);
    for linea in texto.lines() {
        let mut partes = linea.split_whitespace();
        let pid_linea = partes
            .next()
            .and_then(|s| s.strip_prefix("pid="))
            .and_then(|s| s.parse::<u32>().ok());
        let err = partes
            .next()
            .and_then(|s| s.strip_prefix("err="))
            .and_then(|s| s.parse::<i32>().ok());
        if pid_linea == Some(pid) {
            if let Some(err) = err {
                return Some(err);
            }
        }
    }
    None
}

struct Recurso(HANDLE);

impl Drop for Recurso {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0) };
        }
    }
}

struct MemoriaRemota {
    proceso: HANDLE,
    base: *mut c_void,
}

impl Drop for MemoriaRemota {
    fn drop(&mut self) {
        if !self.base.is_null() {
            unsafe { VirtualFreeEx(self.proceso, self.base, 0, MEM_RELEASE) };
        }
    }
}

/// Ejecuta `LoadLibraryW(ruta)` en el proceso `pid` mediante CreateRemoteThread.
/// Solo confirma que LoadLibraryW terminó; el resultado de la inicialización de
/// Slinky se comprueba después en `esperar_resultado`.
fn inyectar(
    pid: u32,
    ruta: &Path,
    dll: &str,
    registro: &mut impl Write,
) -> Result<(), FalloInyeccion> {
    let ruta = ruta_para_windows(ruta);
    if !ruta.is_absolute() {
        return Err(FalloInyeccion::fatal("La DLL debe tener una ruta absoluta"));
    }
    let ancha: Vec<u16> = ruta.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut bytes: Vec<u8> = Vec::with_capacity(ancha.len() * 2);
    for unidad in &ancha {
        bytes.extend_from_slice(&unidad.to_le_bytes());
    }

    let acceso = PROCESS_CREATE_THREAD
        | PROCESS_QUERY_INFORMATION
        | PROCESS_QUERY_LIMITED_INFORMATION
        | PROCESS_VM_OPERATION
        | PROCESS_VM_WRITE
        | PROCESS_VM_READ;
    let hproceso = unsafe { OpenProcess(acceso, 0, pid) };
    if hproceso.is_null() {
        let codigo = unsafe { GetLastError() };
        let detalle = error_windows_con(codigo, "OpenProcess");
        // ERROR_ACCESS_DENIED suele indicar que el juego se ejecuta como
        // administrador y MooClient no; reintentar no cambiaría nada.
        return Err(if codigo == 5 {
            FalloInyeccion::fatal(detalle)
        } else {
            FalloInyeccion::reintentable(detalle)
        });
    }
    let _proceso = Recurso(hproceso);

    let kernel = texto_ancho("kernel32.dll");
    let kernel32 = unsafe { GetModuleHandleW(kernel.as_ptr()) };
    if kernel32.is_null() {
        return Err(FalloInyeccion::reintentable(error_windows(
            "GetModuleHandleW(kernel32.dll)",
        )));
    }
    let Some(funcion) = (unsafe { GetProcAddress(kernel32, c"LoadLibraryW".as_ptr().cast()) })
    else {
        return Err(FalloInyeccion::reintentable(error_windows(
            "GetProcAddress(LoadLibraryW)",
        )));
    };
    // LoadLibraryW tiene la misma convención de llamada que un LPTHREAD_START_ROUTINE
    // x64: un único argumento en RCX y el código de salida en EAX.
    let cargar: unsafe extern "system" fn(*mut c_void) -> u32 =
        unsafe { std::mem::transmute(funcion) };

    let base = unsafe {
        VirtualAllocEx(
            hproceso,
            std::ptr::null(),
            bytes.len(),
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if base.is_null() {
        return Err(FalloInyeccion::reintentable(error_windows(
            "VirtualAllocEx",
        )));
    }
    let remoto = MemoriaRemota {
        proceso: hproceso,
        base,
    };

    let mut escritos = 0usize;
    if unsafe {
        WriteProcessMemory(
            hproceso,
            base.cast_const(),
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut escritos,
        )
    } == 0
    {
        return Err(FalloInyeccion::reintentable(error_windows(
            "WriteProcessMemory",
        )));
    }
    if escritos != bytes.len() {
        return Err(FalloInyeccion::reintentable(format!(
            "WriteProcessMemory escribió {escritos} de {} bytes",
            bytes.len()
        )));
    }

    let hilo = unsafe {
        CreateRemoteThread(
            hproceso,
            std::ptr::null(),
            0,
            Some(cargar),
            remoto.base.cast_const(),
            0,
            std::ptr::null_mut(),
        )
    };
    if hilo.is_null() {
        return Err(FalloInyeccion::reintentable(error_windows(
            "CreateRemoteThread",
        )));
    }
    let hilo = Recurso(hilo);

    let espera = unsafe { WaitForSingleObject(hilo.0, TIMEOUT_HILO_MS) };
    if espera == WAIT_TIMEOUT {
        return Err(FalloInyeccion::reintentable(format!(
            "LoadLibraryW no terminó dentro de {TIMEOUT_HILO_MS} ms"
        )));
    }
    if espera != WAIT_OBJECT_0 {
        return Err(FalloInyeccion::reintentable(error_windows(
            "WaitForSingleObject",
        )));
    }
    let mut codigo = 0u32;
    if unsafe { GetExitCodeThread(hilo.0, &mut codigo) } == 0 {
        return Err(FalloInyeccion::reintentable(error_windows(
            "GetExitCodeThread",
        )));
    }
    writeln!(
        registro,
        "LoadLibraryW remoto en PID {pid} | {} | código de salida 0x{codigo:08X}",
        ruta.display()
    )
    .map_err(|e| FalloInyeccion::fatal(e.to_string()))?;
    if codigo == 0 {
        mostrar_error_carga(dll);
        return Err(FalloInyeccion::reintentable(format!(
            "LoadLibraryW devolvió 0 en PID {pid}; la DLL no llegó a cargarse"
        )));
    }
    Ok(())
}

fn mostrar_error_carga(dll: &str) {
    let texto = std::ffi::CString::new(format!("No se pudo cargar {dll}"))
        .unwrap_or_else(|_| std::ffi::CString::new("No se pudo cargar el módulo").unwrap());
    thread::spawn(move || unsafe {
        MessageBoxA(
            std::ptr::null_mut(),
            texto.as_ptr().cast(),
            c"MooClient".as_ptr().cast(),
            0,
        );
    });
}

const TOAST_ANCHO: i32 = 380;
const TOAST_ALTO: i32 = 88;
const TOAST_ID_TIMER: usize = 1;
const TOAST_PASO_MS: u32 = 16;
const TOAST_ENTRADA_MS: u32 = 180;
const TOAST_ESPERA_MS: u32 = 7_600;
const TOAST_SALIDA_MS: u32 = 360;
const TOAST_ALFA: u32 = 246;

static TOAST_ACTIVO: AtomicBool = AtomicBool::new(false);
static TOAST_TICKS: AtomicU32 = AtomicU32::new(0);

struct GuardiaToast;

impl Drop for GuardiaToast {
    fn drop(&mut self) {
        TOAST_ACTIVO.store(false, Ordering::Release);
    }
}

fn color_rgb(r: u8, g: u8, b: u8) -> COLORREF {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// Muestra una notificación superpuesta y no intrusiva (sin robar el foco) al
/// juego, independiente del sistema de notificaciones de Slinky.
fn mostrar_bienvenida() {
    let _ = thread::Builder::new()
        .name("moo-bienvenida".into())
        .spawn(|| unsafe { ejecutar_toast_bienvenida() });
}

unsafe fn ejecutar_toast_bienvenida() {
    if TOAST_ACTIVO.swap(true, Ordering::AcqRel) {
        return;
    }
    let _guardia = GuardiaToast;
    TOAST_TICKS.store(0, Ordering::Release);

    let instancia = GetModuleHandleW(std::ptr::null());
    let clase = texto_ancho("MooClientBienvenida");
    let ventana = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(proc_toast),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instancia,
        hIcon: std::ptr::null_mut(),
        hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: clase.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    RegisterClassExW(&ventana);

    let mut area = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) == 0 {
        area = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        };
    }
    let margen = 24;
    let x = (area.right - TOAST_ANCHO - margen).max(area.left + margen);
    let y = (area.bottom - TOAST_ALTO - margen).max(area.top + margen);
    let titulo_ventana = texto_ancho("MooClient");

    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        clase.as_ptr(),
        titulo_ventana.as_ptr(),
        WS_POPUP,
        x,
        y,
        TOAST_ANCHO,
        TOAST_ALTO,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        instancia,
        std::ptr::null(),
    );
    if hwnd.is_null() {
        return;
    }

    let region = CreateRoundRectRgn(0, 0, TOAST_ANCHO + 1, TOAST_ALTO + 1, 28, 28);
    if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
        DeleteObject(region);
    }
    SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
    SetTimer(hwnd, TOAST_ID_TIMER, TOAST_PASO_MS, None);

    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        TOAST_ANCHO,
        TOAST_ALTO,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    UpdateWindow(hwnd);

    let mut mensaje: MSG = std::mem::zeroed();
    while GetMessageW(&mut mensaje, std::ptr::null_mut(), 0, 0) > 0 {
        TranslateMessage(&mensaje);
        DispatchMessageW(&mensaje);
    }
}

unsafe extern "system" fn proc_toast(
    hwnd: HWND,
    mensaje: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match mensaje {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut pintura: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut pintura);
            if !hdc.is_null() {
                pintar_toast(hdc);
            }
            EndPaint(hwnd, &pintura);
            0
        }
        WM_TIMER if wparam == TOAST_ID_TIMER => {
            let ticks = TOAST_TICKS.fetch_add(1, Ordering::AcqRel) + 1;
            let transcurrido = ticks.saturating_mul(TOAST_PASO_MS);
            let alfa = if transcurrido < TOAST_ENTRADA_MS {
                TOAST_ALFA * transcurrido / TOAST_ENTRADA_MS
            } else if transcurrido < TOAST_ESPERA_MS {
                TOAST_ALFA
            } else if transcurrido < TOAST_ESPERA_MS + TOAST_SALIDA_MS {
                TOAST_ALFA * (TOAST_ESPERA_MS + TOAST_SALIDA_MS - transcurrido) / TOAST_SALIDA_MS
            } else {
                KillTimer(hwnd, TOAST_ID_TIMER);
                DestroyWindow(hwnd);
                0
            };
            if alfa > 0 {
                SetLayeredWindowAttributes(hwnd, 0, alfa.min(255) as u8, LWA_ALPHA);
            }
            0
        }
        WM_LBUTTONDOWN | WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TOAST_ID_TIMER);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, mensaje, wparam, lparam),
    }
}

unsafe fn pintar_toast(hdc: HDC) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: TOAST_ANCHO,
        bottom: TOAST_ALTO,
    };
    let fondo = CreateSolidBrush(color_rgb(20, 34, 26));
    if !fondo.is_null() {
        FillRect(hdc, &rc, fondo);
        DeleteObject(fondo);
    }
    rc = RECT {
        left: 1,
        top: 1,
        right: TOAST_ANCHO - 1,
        bottom: TOAST_ALTO - 1,
    };
    let interior = CreateSolidBrush(color_rgb(28, 48, 36));
    if !interior.is_null() {
        FillRect(hdc, &rc, interior);
        DeleteObject(interior);
    }

    let borde = CreatePen(PS_SOLID, 1, color_rgb(84, 164, 112));
    let pincel_previo = SelectObject(hdc, GetStockObject(HOLLOW_BRUSH));
    let lapiz_previo = SelectObject(hdc, borde);
    RoundRect(hdc, 1, 1, TOAST_ANCHO - 1, TOAST_ALTO - 1, 26, 26);

    let acento = CreatePen(PS_SOLID, 2, color_rgb(120, 220, 150));
    SelectObject(hdc, acento);
    Ellipse(hdc, 20, 31, 44, 55);
    MoveToEx(hdc, 26, 43, std::ptr::null_mut());
    LineTo(hdc, 31, 48);
    LineTo(hdc, 39, 38);
    SelectObject(hdc, lapiz_previo);
    SelectObject(hdc, pincel_previo);
    DeleteObject(acento);
    DeleteObject(borde);

    SetBkMode(hdc, TRANSPARENT as i32);
    let nombre_titulo = texto_ancho("Segoe UI Semibold");
    let fuente_titulo = CreateFontW(
        -19,
        0,
        0,
        0,
        FW_SEMIBOLD as i32,
        0,
        0,
        0,
        u32::from(DEFAULT_CHARSET),
        u32::from(OUT_DEFAULT_PRECIS),
        u32::from(CLIP_DEFAULT_PRECIS),
        u32::from(CLEARTYPE_QUALITY),
        u32::from(DEFAULT_PITCH),
        nombre_titulo.as_ptr(),
    );
    if !fuente_titulo.is_null() {
        let anterior = SelectObject(hdc, fuente_titulo);
        SetTextColor(hdc, color_rgb(244, 246, 244));
        let titulo = texto_ancho("Welcome to MooClient");
        let mut rc_titulo = RECT {
            left: 58,
            top: 14,
            right: TOAST_ANCHO - 18,
            bottom: 44,
        };
        DrawTextW(
            hdc,
            titulo.as_ptr(),
            (titulo.len() - 1) as i32,
            &mut rc_titulo,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(hdc, anterior);
        DeleteObject(fuente_titulo);
    }

    let nombre_cuerpo = texto_ancho("Segoe UI");
    let fuente_cuerpo = CreateFontW(
        -14,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        u32::from(DEFAULT_CHARSET),
        u32::from(OUT_DEFAULT_PRECIS),
        u32::from(CLIP_DEFAULT_PRECIS),
        u32::from(CLEARTYPE_QUALITY),
        u32::from(DEFAULT_PITCH),
        nombre_cuerpo.as_ptr(),
    );
    if !fuente_cuerpo.is_null() {
        let anterior = SelectObject(hdc, fuente_cuerpo);
        SetTextColor(hdc, color_rgb(198, 214, 204));
        let subtitulo = texto_ancho("Notificaciones de MooClient activas");
        let mut rc_subtitulo = RECT {
            left: 58,
            top: 43,
            right: TOAST_ANCHO - 18,
            bottom: 70,
        };
        DrawTextW(
            hdc,
            subtitulo.as_ptr(),
            (subtitulo.len() - 1) as i32,
            &mut rc_subtitulo,
            DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(hdc, anterior);
        DeleteObject(fuente_cuerpo);
    }
}

fn fallo_inicializacion(codigo: i32) -> FalloInyeccion {
    let detalle = format!(
        "inicialización falló (código {codigo}: {})",
        describir_error(codigo)
    );
    if es_error_fatal(codigo) {
        FalloInyeccion::fatal(detalle)
    } else {
        FalloInyeccion::reintentable(detalle)
    }
}

/// Espera el resultado que la DLL escribe en `slinky-init.log` al terminar su
/// inicialización y comprueba que el módulo siga cargado.
fn esperar_resultado(
    pid: u32,
    ruta_log: &Path,
    desde: u64,
    modulo: Modulo,
    registro: &mut impl Write,
) -> Result<(), FalloInyeccion> {
    let info = modulo.integrada();
    let dll = info.dll;
    let log = info.log;
    let inicio = Instant::now();
    let limite = inicio + ESPERA_RESULTADO;
    loop {
        if let Some(codigo) = leer_resultado_log(ruta_log, desde, pid) {
            if codigo == 0 {
                if modulo_cargado(pid, dll) {
                    return Ok(());
                }
            } else {
                return Err(fallo_inicializacion(codigo));
            }
        }
        if !modulo_cargado(pid, dll) && inicio.elapsed() >= Duration::from_millis(900) {
            if let Some(codigo) = leer_resultado_log(ruta_log, desde, pid) {
                if codigo == 0 {
                    return Err(FalloInyeccion::reintentable(format!(
                        "la DLL registró una carga correcta pero ya no está presente en el proceso {pid}"
                    )));
                }
                return Err(fallo_inicializacion(codigo));
            }
            return Err(FalloInyeccion::reintentable(format!(
                "{dll} se descargó del proceso {pid} sin registrar el resultado de la inicialización"
            )));
        }
        if Instant::now() >= limite {
            if modulo_cargado(pid, dll) {
                writeln!(
                    registro,
                    "{dll} sigue cargada en PID {pid} sin línea en {log}; se da por buena la carga"
                )
                .map_err(|e| FalloInyeccion::fatal(e.to_string()))?;
                return Ok(());
            }
            return Err(FalloInyeccion::reintentable(format!(
                "{dll} no quedó cargada en el proceso {pid}"
            )));
        }
        thread::sleep(Duration::from_millis(150));
    }
}

fn vigilar(raiz: &Path, detener: &AtomicBool, modulo: Modulo) -> Result<u32, FalloInyeccion> {
    let info = modulo.integrada();
    let dll = info.dll;
    let log = info.log;
    let mut registro = OpenOptions::new()
        .create(true)
        .append(true)
        .open(raiz.join("moo-inyeccion.log"))
        .map_err(|e| FalloInyeccion::fatal(format!("No se pudo abrir moo-inyeccion.log: {e}")))?;
    macro_rules! registrar {
        ($($arg:tt)*) => {
            writeln!(registro, $($arg)*)
                .map_err(|e| FalloInyeccion::fatal(e.to_string()))?;
        };
    }
    macro_rules! sincronizar {
        () => {
            registro
                .sync_data()
                .map_err(|e| FalloInyeccion::fatal(e.to_string()))?;
        };
    }
    registrar!(
        "\n=== {:?} | PID {} | acceso aceptado por MooClient | módulo {} ===",
        std::time::SystemTime::now(),
        std::process::id(),
        modulo.etiqueta()
    );
    registrar!("Inyección remota de {dll} integrada; esperando Minecraft/Lunar Client.");
    sincronizar!();

    let (ruta, ruta_log) = match preparar_dll_embebida(modulo) {
        Ok(valores) => valores,
        Err(error) => {
            let texto = format!("No se pudo preparar {dll}: {error}");
            registrar!("ERROR {texto}");
            sincronizar!();
            return Err(FalloInyeccion::fatal(texto));
        }
    };
    registrar!(
        "DLL integrada verificada | {} | SHA-256 {}",
        ruta.display(),
        info.sha256
    );
    sincronizar!();

    let mut objetivo_pid: Option<u32> = None;
    let mut intentos = 0u32;
    let mut siguiente_intento = Instant::now();
    loop {
        if detener.load(Ordering::Acquire) {
            registrar!("Sesión cerrada en MooClient; se detiene la espera de inyección.");
            sincronizar!();
            return Err(FalloInyeccion::fatal(
                "Inyección detenida al cerrar la sesión",
            ));
        }
        let objetivo = crate::minecraft::pids_del_juego()
            .into_iter()
            .find_map(|pid| {
                ruta_proceso(pid)
                    .filter(|ruta| es_java(ruta))
                    .map(|ruta| (pid, ruta))
            });
        match objetivo {
            Some((pid, ruta_proceso)) => {
                if objetivo_pid != Some(pid) {
                    objetivo_pid = Some(pid);
                    intentos = 0;
                    siguiente_intento = Instant::now() + ESPERA_CARGA;
                    registrar!("OBJETIVO PID {pid} | {}", ruta_proceso.display());
                    sincronizar!();
                }
                if Instant::now() >= siguiente_intento {
                    if modulo_cargado(pid, dll) {
                        registrar!("{dll} ya estaba cargada en PID {pid}");
                        sincronizar!();
                        mostrar_bienvenida();
                        return Ok(pid);
                    }
                    intentos += 1;
                    let desde = tamano_archivo(&ruta_log);
                    let resultado = match inyectar(pid, &ruta, dll, &mut registro) {
                        Ok(()) => esperar_resultado(pid, &ruta_log, desde, modulo, &mut registro),
                        Err(error) => Err(error),
                    };
                    sincronizar!();
                    match resultado {
                        Ok(()) => {
                            registrar!(
                                "OK PID {pid} | intento {intentos} | {dll} cargada y confirmada por {log}"
                            );
                            sincronizar!();
                            mostrar_bienvenida();
                            return Ok(pid);
                        }
                        Err(error) => {
                            registrar!(
                                "ERROR PID {pid} | intento {intentos}/{MAX_INTENTOS} | {error}"
                            );
                            sincronizar!();
                            if error.fatal || intentos >= MAX_INTENTOS {
                                let texto = if error.fatal {
                                    format!("No se pudo inyectar {dll}: {error}")
                                } else {
                                    format!(
                                        "No se pudo inyectar {dll} tras {MAX_INTENTOS} intentos: {error}"
                                    )
                                };
                                registrar!("FALLO DEFINITIVO PID {pid} | {texto}");
                                sincronizar!();
                                return Err(FalloInyeccion::fatal(texto));
                            }
                            siguiente_intento = Instant::now() + REINTENTO;
                        }
                    }
                }
            }
            None => {
                if let Some(pid) = objetivo_pid.take() {
                    intentos = 0;
                    registrar!(
                        "La ventana del PID {pid} desapareció; se continúa esperando a Minecraft/Lunar."
                    );
                    sincronizar!();
                }
            }
        }
        thread::sleep(INTERVALO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_modulos_en_el_proceso_actual() {
        assert!(modulo_cargado(std::process::id(), "KERNEL32.DLL"));
        assert!(!modulo_cargado(
            std::process::id(),
            "modulo_que_no_existe_123.dll"
        ));
    }

    #[test]
    fn verifica_el_hash_antes_de_inyectar() {
        let carpeta = tempfile::tempdir().unwrap();
        let ruta = carpeta.path().join("prueba.dll");
        fs::write(&ruta, b"datos de prueba").unwrap();
        assert!(verificar_archivo(&ruta, "00").is_err());
        let real = format!("{:x}", Sha256::digest(b"datos de prueba"));
        assert!(verificar_archivo(&ruta, &real).is_ok());
        assert!(verificar_archivo(&carpeta.path().join("no-existe.dll"), &real).is_err());
    }

    #[test]
    fn normaliza_rutas_verbatim() {
        let ruta = Path::new(r"\\?\C:\Users\Wf\carpeta\libslinky.dll");
        assert_eq!(
            ruta_para_windows(ruta),
            PathBuf::from(r"C:\Users\Wf\carpeta\libslinky.dll")
        );
    }

    #[test]
    fn lee_el_resultado_del_log_solo_desde_el_desplazamiento() {
        let carpeta = tempfile::tempdir().unwrap();
        let log = carpeta.path().join(Modulo::Slinky.integrada().log);
        fs::write(&log, "pid=100 err=1003\n").unwrap();
        let desde = tamano_archivo(&log);
        assert_eq!(leer_resultado_log(&log, desde, 100), None);
        let mut archivo = OpenOptions::new().append(true).open(&log).unwrap();
        writeln!(archivo, "pid=100 err=0").unwrap();
        writeln!(archivo, "pid=200 err=1002").unwrap();
        assert_eq!(leer_resultado_log(&log, desde, 100), Some(0));
        assert_eq!(leer_resultado_log(&log, desde, 200), Some(1002));
        assert_eq!(leer_resultado_log(&log, desde, 300), None);
    }

    #[test]
    fn describe_errores_conocidos() {
        assert!(describir_error(1003).contains("no soportada"));
        assert!(describir_error(12079).contains("JVMTI 79"));
        assert!(describir_error(9999).contains("9999"));
    }

    #[test]
    fn clasifica_errores_fatales_y_reintentables() {
        assert!(es_error_fatal(1003));
        assert!(!es_error_fatal(1002));
        assert!(!es_error_fatal(2004));
        assert!(!es_error_fatal(12079));
        let fatal = fallo_inicializacion(1003);
        assert!(fatal.fatal);
        assert!(fatal.to_string().contains("no soportada"));
        let reintento = fallo_inicializacion(2004);
        assert!(!reintento.fatal);
        assert!(reintento.to_string().contains("2004"));
    }

    #[test]
    fn reconoce_solo_procesos_java() {
        assert!(es_java(Path::new(
            r"C:\Users\Wf\.lunarclient\jre\bin\javaw.exe"
        )));
        assert!(es_java(Path::new(r"C:\Program Files\Java\bin\JAVA.EXE")));
        assert!(!es_java(Path::new(
            r"C:\Users\Wf\AppData\Local\Programs\Lunar Client\Lunar Client.exe"
        )));
    }

    #[test]
    #[ignore]
    fn prueba_manual_inyeccion_en_java() {
        use std::process::{Command, Stdio};
        let java = r"C:\Users\Wf\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe";
        let dir = r"C:\Users\Wf\AppData\Local\Temp\opencode\slinky_probe";
        let carpeta = tempfile::tempdir().unwrap();
        let (dll, log) = preparar_dll_en(carpeta.path(), Modulo::Slinky).unwrap();
        let mut child = Command::new(java)
            .args(["-XX:+DisableAttachMechanism", "-cp", dir, "SleepKeeper"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_millis(1500));
        let pid = child.id();
        assert!(!modulo_cargado(pid, "libslinky.dll"));
        let desde = tamano_archivo(&log);
        let mut registro = Vec::new();
        inyectar(pid, &dll, "libslinky.dll", &mut registro).unwrap();
        let resultado = esperar_resultado(pid, &log, desde, Modulo::Slinky, &mut registro);
        thread::sleep(Duration::from_millis(300));
        let sigue = modulo_cargado(pid, "libslinky.dll");
        let _ = child.kill();
        let _ = child.wait();
        eprintln!("{}", String::from_utf8_lossy(&registro));
        let err = resultado.unwrap_err();
        assert!(err.fatal);
        assert!(err.to_string().contains("1003"), "{err}");
        assert!(!sigue);
    }

    #[test]
    #[ignore]
    fn muestra_bienvenida_para_revision_visual() {
        mostrar_bienvenida();
        thread::sleep(Duration::from_millis(3000));
    }

    #[test]
    fn prepara_las_dll_integradas_sin_depender_de_archivos_externos() {
        let carpeta = tempfile::tempdir().unwrap();
        for modulo in INTEGRADAS.iter().map(|m| m.modulo) {
            let info = modulo.integrada();
            let (ruta, log) = preparar_dll_en(carpeta.path(), modulo).unwrap();
            assert!(ruta.ends_with(info.dll));
            assert_eq!(fs::read(&ruta).unwrap(), info.bytes);
            assert_eq!(
                format!("{:x}", Sha256::digest(info.bytes)),
                info.sha256,
                "el SHA-256 integrado de {} debe coincidir",
                modulo.etiqueta()
            );
            assert_eq!(log.file_name().unwrap(), info.log);
            assert!(log.parent().unwrap().is_dir());

            let escritura = fs::metadata(&ruta).unwrap().modified().unwrap();
            thread::sleep(Duration::from_millis(30));
            let (ruta2, log2) = preparar_dll_en(carpeta.path(), modulo).unwrap();
            assert_eq!(ruta, ruta2);
            assert_eq!(log, log2);
            assert_eq!(fs::metadata(&ruta).unwrap().modified().unwrap(), escritura);

            fs::write(&ruta, b"corrupto").unwrap();
            let (ruta3, _) = preparar_dll_en(carpeta.path(), modulo).unwrap();
            assert_eq!(fs::read(&ruta3).unwrap(), info.bytes);
        }

        assert!(LIBSLINKY
            .windows(b"Press %s to open GUI\0".len())
            .any(|v| v == b"Press %s to open GUI\0"));
        assert!(!LIBSLINKY
            .windows(b"Welcome to MooClient\0".len())
            .any(|v| v == b"Welcome to MooClient\0"));
        assert!(INTEGRADAS.iter().all(|m| m.modulo != Modulo::MooClient));
    }

    #[test]
    fn la_prueba_entrega_y_consume_el_resultado() {
        let mut prueba = Prueba::default();
        let (tx, rx) = mpsc::channel();
        prueba.resultado = Some(rx);
        assert!(prueba.tomar_resultado().is_none());
        tx.send((Modulo::Slinky, ResultadoInyeccion::Ok { pid: 4242 }))
            .unwrap();
        match prueba.tomar_resultado() {
            Some((Modulo::Slinky, ResultadoInyeccion::Ok { pid: 4242 })) => {}
            other => panic!("se esperaba una carga correcta, obtuve {other:?}"),
        }

        // El receptor se consume al entregar el resultado; se abre un canal nuevo.
        let mut segunda = Prueba::default();
        segunda.iniciada = true;
        segunda.modulo = Some(Modulo::MooClient);
        let (tx2, rx2) = mpsc::channel();
        segunda.resultado = Some(rx2);
        tx2.send((
            Modulo::MooClient,
            ResultadoInyeccion::Fallo {
                mensaje: "fallo de prueba".into(),
                fatal: true,
            },
        ))
        .unwrap();
        match segunda.tomar_resultado() {
            Some((Modulo::MooClient, ResultadoInyeccion::Fallo { mensaje, fatal })) => {
                assert_eq!(mensaje, "fallo de prueba");
                assert!(fatal);
            }
            other => panic!("se esperaba un fallo, obtuve {other:?}"),
        }
        assert!(segunda.tomar_resultado().is_none());
        // Tras un fallo se puede intentar de nuevo.
        assert!(!segunda.iniciada);
        assert_eq!(segunda.modulo, None);

        let mut sin_hilo = Prueba::default();
        sin_hilo.iniciada = true;
        sin_hilo.modulo = Some(Modulo::Slinky);
        let (tx3, rx3) = mpsc::channel();
        sin_hilo.resultado = Some(rx3);
        drop(tx3);
        assert!(matches!(
            sin_hilo.tomar_resultado(),
            Some((
                Modulo::Slinky,
                ResultadoInyeccion::Fallo { fatal: true, .. }
            ))
        ));
        assert!(!sin_hilo.iniciada);
    }

    #[test]
    fn la_eleccion_de_modulo_inicia_y_puede_detenerse() {
        let mut prueba = Prueba::default();
        assert!(!prueba.iniciada);
        prueba.iniciar(Modulo::Slinky);
        assert!(prueba.iniciada);
        assert_eq!(prueba.modulo, Some(Modulo::Slinky));
        let detener = Arc::clone(&prueba.detener);
        // Elegir el mismo módulo no reinicia la carga en curso.
        prueba.iniciar(Modulo::Slinky);
        assert!(Arc::ptr_eq(&detener, &prueba.detener));
        assert!(!detener.load(Ordering::Acquire));
        // El HUD local no corresponde a una DLL.
        prueba.iniciar(Modulo::MooClient);
        assert!(detener.load(Ordering::Acquire));
        assert!(!prueba.iniciada);
        assert_eq!(prueba.modulo, None);
        prueba.detener();
        assert!(!prueba.iniciada);
        assert_eq!(prueba.modulo, None);
        prueba.iniciar(Modulo::Slinky);
        assert!(prueba.iniciada);
        assert_eq!(prueba.modulo, Some(Modulo::Slinky));
    }
}

