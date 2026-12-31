//! Acceso de Moo mediante el navegador del sistema y un retorno local efímero.
use crate::ids::{APLICACION, SERVIDOR};
use crate::sesion::Tokens;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use reqwest::blocking::{Client, Response};
use reqwest::{redirect::Policy, StatusCode};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use url::Url;

pub const RETORNO: &str = "http://127.0.0.1:58742/discord/callback";
const LOCAL: &str = "127.0.0.1:58742";
const RUTA: &str = "/discord/callback";
const PERMISOS: &str = "identify guilds.members.read";
const USUARIO: &str = "https://discord.com/api/v10/users/@me";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fase {
    Navegador,
    Cuenta,
    Membresia,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identidad {
    pub id: String,
    pub usuario: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Cancelado,
    Tiempo,
    Puerto,
    Navegador,
    Conexion,
    Discord,
    NoMiembro,
}

fn continuar(cancelado: &AtomicBool) -> Result<(), Error> {
    if cancelado.load(Ordering::Acquire) {
        Err(Error::Cancelado)
    } else {
        Ok(())
    }
}

fn aleatorio() -> Result<String, Error> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| Error::Discord)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn autorizar(app: &str, estado: &str, verificador: &str) -> Result<Url, Error> {
    let desafio = URL_SAFE_NO_PAD.encode(Sha256::digest(verificador.as_bytes()));
    let mut url = Url::parse("https://discord.com/oauth2/authorize").map_err(|_| Error::Discord)?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", app),
        ("response_type", "code"),
        ("redirect_uri", RETORNO),
        ("scope", PERMISOS),
        ("state", estado),
        ("code_challenge_method", "S256"),
        ("code_challenge", desafio.as_str()),
        // Obliga a mostrar la pantalla de autorización con la cuenta activa
        // del navegador; sin esto Discord puede reutilizar en silencio una
        // autorización anterior de otra cuenta.
        ("prompt", "consent"),
    ]);
    Ok(url)
}

fn formulario<'a>(
    app: &'a str,
    codigo: &'a str,
    verificador: &'a str,
) -> [(&'static str, &'a str); 5] {
    [
        ("client_id", app),
        ("grant_type", "authorization_code"),
        ("code", codigo),
        ("redirect_uri", RETORNO),
        ("code_verifier", verificador),
    ]
}

// Una petición ajena (incluido /favicon.ico) no consume el intento de acceso.
enum Retorno {
    Ignorar,
    Codigo(String),
    Fallo(Error),
}

fn interpretar(cabeceras: &str, estado: &str) -> Retorno {
    let mut lineas = cabeceras.split("\r\n");
    let mut inicio = lineas.next().unwrap_or_default().split(' ');
    let Some((ruta, parametros)) = inicio
        .next()
        .filter(|metodo| *metodo == "GET")
        .and_then(|_| inicio.next())
        .and_then(|destino| destino.split_once('?'))
    else {
        return Retorno::Ignorar;
    };
    if ruta != RUTA
        || parametros.contains('#')
        || inicio.next() != Some("HTTP/1.1")
        || inicio.next().is_some()
    {
        return Retorno::Ignorar;
    }
    let mut hosts = lineas.take_while(|l| !l.is_empty()).filter_map(|linea| {
        let (k, v) = linea.split_once(':')?;
        k.eq_ignore_ascii_case("host").then(|| v.trim())
    });
    if hosts.next() != Some(LOCAL) || hosts.next().is_some() {
        return Retorno::Ignorar;
    }
    let (mut nonce, mut codigo, mut error, mut emisor) = (None, None, None, None);
    for (nombre, valor) in url::form_urlencoded::parse(parametros.as_bytes()) {
        let campo = match nombre.as_ref() {
            "state" => &mut nonce,
            "code" => &mut codigo,
            "error" => &mut error,
            "iss" => &mut emisor,
            _ => continue,
        };
        if campo.replace(valor).is_some() {
            return Retorno::Ignorar;
        }
    }
    if nonce.as_deref() != Some(estado) {
        return Retorno::Ignorar;
    }
    if !matches!(emisor.as_deref(), None | Some("https://discord.com")) {
        return Retorno::Fallo(Error::Discord);
    }
    match (codigo, error.as_deref()) {
        (Some(c), None) if !c.is_empty() && c.bytes().all(|b| b.is_ascii_graphic()) => {
            Retorno::Codigo(c.into_owned())
        }
        (None, Some("access_denied")) => Retorno::Fallo(Error::Cancelado),
        _ => Retorno::Fallo(Error::Discord),
    }
}

fn recibir(stream: &mut TcpStream, estado: &str, cancelado: &AtomicBool) -> Retorno {
    let espera = Some(Duration::from_millis(450));
    if stream.set_nonblocking(false).is_err()
        || stream.set_read_timeout(espera).is_err()
        || stream.set_write_timeout(espera).is_err()
    {
        return Retorno::Ignorar;
    }
    let mut datos = [0u8; 16_384];
    let mut usados = 0;
    let limite = Instant::now() + Duration::from_secs(2);
    while usados < datos.len() && Instant::now() < limite && continuar(cancelado).is_ok() {
        match stream.read(&mut datos[usados..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => usados += n,
        }
        if let Some(fin) = datos[..usados].windows(4).position(|p| p == b"\r\n\r\n") {
            let texto = std::str::from_utf8(&datos[..fin]).unwrap_or_default();
            let resultado = interpretar(texto, estado);
            let (estado_http, cuerpo) = match &resultado {
                Retorno::Codigo(_) => (
                    "200 OK",
                    "Vuelve a Moo para ver el resultado. Ya puedes cerrar esta pestaña.",
                ),
                Retorno::Fallo(_) => ("400 Bad Request", "No se completó el acceso. Vuelve a Moo."),
                Retorno::Ignorar => (
                    "404 Not Found",
                    "Esta solicitud no corresponde al acceso en curso.",
                ),
            };
            let _ = write!(stream,
                "HTTP/1.1 {estado_http}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{cuerpo}",
                cuerpo.len()
            );
            return resultado;
        }
    }
    Retorno::Ignorar
}

fn codigo_local(
    listener: TcpListener,
    url: &Url,
    estado: &str,
    cancelado: &AtomicBool,
    reabrir: &AtomicBool,
    notificar: impl Fn(Fase),
    abrir: impl Fn(&str) -> Result<(), Error>,
) -> Result<String, Error> {
    listener.set_nonblocking(true).map_err(|_| Error::Puerto)?;
    let mostrar = || {
        continuar(cancelado)?;
        abrir(url.as_str())?;
        continuar(cancelado)?;
        notificar(Fase::Navegador);
        Ok::<(), Error>(())
    };
    mostrar()?;
    // El usuario puede seguir en el navegador o cancelar desde la ventana.
    loop {
        continuar(cancelado)?;
        match listener.accept() {
            Ok((mut stream, origen)) if origen.ip().is_loopback() => {
                match recibir(&mut stream, estado, cancelado) {
                    Retorno::Codigo(c) => {
                        continuar(cancelado)?;
                        notificar(Fase::Cuenta);
                        return Ok(c);
                    }
                    Retorno::Fallo(e) => return Err(e),
                    Retorno::Ignorar => continue,
                }
            }
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                // Un retorno ya recibido tiene prioridad ante una reapertura simultánea.
                if reabrir.swap(false, Ordering::AcqRel) {
                    mostrar()?;
                }
                thread::sleep(Duration::from_millis(45));
            }
            Err(_) => return Err(Error::Puerto),
        }
    }
}

fn error_red(e: reqwest::Error) -> Error {
    if e.is_timeout() {
        Error::Tiempo
    } else if e.is_connect() || e.is_request() || e.is_body() {
        Error::Conexion
    } else {
        Error::Discord
    }
}

fn json(respuesta: Response) -> Result<Value, Error> {
    let mut datos = Vec::new();
    respuesta
        .take(262_145)
        .read_to_end(&mut datos)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::TimedOut => Error::Tiempo,
            _ => Error::Conexion,
        })?;
    if datos.len() > 262_144 {
        return Err(Error::Discord);
    }
    serde_json::from_slice(&datos).map_err(|_| Error::Discord)
}

fn cliente() -> Result<Client, Error> {
    Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .user_agent("DiscordBot (https://vapecito.winne.me, 1.0)")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(error_red)
}

fn ahora() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn aplicar_tokens(tokens: &mut Tokens, datos: &Value) -> Result<(), Error> {
    let acceso = datos["access_token"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or(Error::Discord)?;
    if !datos["token_type"]
        .as_str()
        .is_some_and(|t| t.eq_ignore_ascii_case("bearer"))
    {
        return Err(Error::Discord);
    }
    let segundos = datos["expires_in"]
        .as_u64()
        .filter(|s| *s > 0)
        .ok_or(Error::Discord)?;
    tokens.acceso = acceso.to_owned();
    if let Some(refresco) = datos["refresh_token"].as_str().filter(|v| !v.is_empty()) {
        tokens.refresco = refresco.to_owned();
    }
    tokens.expira = ahora().saturating_add(segundos);
    Ok(())
}

fn refrescar(cliente: &Client, tokens: &mut Tokens) -> Result<(), Error> {
    let respuesta = cliente
        .post("https://discord.com/api/oauth2/token")
        .form(&[
            ("client_id", APLICACION),
            ("grant_type", "refresh_token"),
            ("refresh_token", tokens.refresco.as_str()),
        ])
        .send()
        .map_err(error_red)?;
    if respuesta.status() != StatusCode::OK {
        return Err(Error::Discord);
    }
    let datos = json(respuesta)?;
    aplicar_tokens(tokens, &datos)
}

fn valido(id: &str) -> bool {
    id.bytes().all(|b| b.is_ascii_digit()) && matches!(id.parse::<u64>(), Ok(n) if n > 0)
}

fn verificar_miembro(estado: StatusCode, datos: &Value, id: &str) -> Result<(), Error> {
    if estado == StatusCode::NOT_FOUND && datos["code"].as_u64() == Some(10007) {
        return Err(Error::NoMiembro);
    }
    if estado != StatusCode::OK || !valido(id) || !datos["roles"].is_array() {
        return Err(Error::Discord);
    }
    if datos["pending"].as_bool() == Some(true) {
        return Err(Error::NoMiembro);
    }
    if let Some(usuario) = datos.get("user") {
        if usuario["id"].as_str() != Some(id) {
            return Err(Error::Discord);
        }
    }
    Ok(())
}

fn leer_identidad(perfil: &Value) -> Result<Identidad, Error> {
    let id = perfil["id"]
        .as_str()
        .filter(|id| valido(id))
        .ok_or(Error::Discord)?;
    let usuario = perfil["username"]
        .as_str()
        .filter(|usuario| !usuario.is_empty())
        .ok_or(Error::Discord)?;
    Ok(Identidad {
        id: id.to_owned(),
        usuario: usuario.to_owned(),
    })
}

fn comprobar_miembro(
    cliente: &Client,
    tokens: &Tokens,
    cancelado: &AtomicBool,
) -> Result<Identidad, Error> {
    continuar(cancelado)?;
    let perfil = cliente
        .get(USUARIO)
        .bearer_auth(&tokens.acceso)
        .send()
        .map_err(error_red)?;
    if perfil.status() != StatusCode::OK {
        return Err(Error::Discord);
    }
    let perfil = json(perfil)?;
    let identidad = leer_identidad(&perfil)?;
    continuar(cancelado)?;
    let miembro = cliente
        .get(format!("{USUARIO}/guilds/{SERVIDOR}/member"))
        .bearer_auth(&tokens.acceso)
        .send()
        .map_err(error_red)?;
    let estado_http = miembro.status();
    let resultado = json(miembro)?;
    continuar(cancelado)?;
    let verificacion = verificar_miembro(estado_http, &resultado, &identidad.id);
    verificacion.map(|()| identidad)
}

/// Revalida una sesión guardada contra Discord y refresca el token si hace
/// falta. Nunca concede acceso sin comprobar la membresía actual.
pub fn revalidar(
    tokens: &mut Tokens,
    cancelado: &AtomicBool,
    notificar: impl Fn(Fase),
) -> Result<Identidad, Error> {
    continuar(cancelado)?;
    if !valido(APLICACION) || !valido(SERVIDOR) {
        return Err(Error::Discord);
    }
    notificar(Fase::Membresia);
    let cliente = cliente()?;
    if tokens.expira <= ahora().saturating_add(60) {
        refrescar(&cliente, tokens)?;
        continuar(cancelado)?;
    }
    match comprobar_miembro(&cliente, tokens, cancelado) {
        Err(Error::Discord) => {
            refrescar(&cliente, tokens)?;
            continuar(cancelado)?;
            comprobar_miembro(&cliente, tokens, cancelado)
        }
        resultado => resultado,
    }
}

pub fn entrar(
    cancelado: &AtomicBool,
    reabrir: &AtomicBool,
    notificar: impl Fn(Fase),
) -> Result<(Tokens, Identidad), Error> {
    continuar(cancelado)?;
    if !valido(APLICACION) || !valido(SERVIDOR) {
        return Err(Error::Discord);
    }
    let estado = aleatorio()?;
    let verificador = aleatorio()?;
    let url = autorizar(APLICACION, &estado, &verificador)?;
    let listener = TcpListener::bind(LOCAL).map_err(|_| Error::Puerto)?;
    let codigo = codigo_local(
        listener,
        &url,
        &estado,
        cancelado,
        reabrir,
        &notificar,
        |destino| webbrowser::open(destino).map_err(|_| Error::Navegador),
    )?;
    continuar(cancelado)?;
    let cliente = cliente()?;
    let canje = cliente
        .post("https://discord.com/api/oauth2/token")
        .form(&formulario(APLICACION, &codigo, &verificador))
        .send()
        .map_err(error_red)?;
    if canje.status() != StatusCode::OK {
        return Err(Error::Discord);
    }
    let datos = json(canje)?;
    let refresco = datos["refresh_token"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or(Error::Discord)?
        .to_owned();
    let mut tokens = Tokens {
        acceso: String::new(),
        refresco,
        expira: 0,
    };
    aplicar_tokens(&mut tokens, &datos)?;
    continuar(cancelado)?;
    notificar(Fase::Membresia);
    let identidad = comprobar_miembro(&cliente, &tokens, cancelado)?;
    Ok((tokens, identidad))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn autorizacion_y_canje_pkce() {
        let verificador = "verificador-de-ejemplo-solo-para-las-pruebas-locales";
        let url = autorizar("111111111111111111", "prueba", verificador).unwrap();
        assert_eq!(url.host_str(), Some("discord.com"));
        let p: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(p["response_type"], "code");
        assert_eq!(p["scope"], PERMISOS);
        assert_eq!(p["state"], "prueba");
        assert_eq!(p["redirect_uri"], RETORNO);
        assert_eq!(p["prompt"], "consent");
        assert_eq!(p["code_challenge_method"], "S256");
        assert_eq!(
            p["code_challenge"],
            URL_SAFE_NO_PAD.encode(Sha256::digest(verificador.as_bytes()))
        );
        assert!(!p.contains_key("code_verifier"));
        let campos: HashMap<_, _> = formulario(&p["client_id"], "ejemplo", verificador)
            .into_iter()
            .collect();
        assert_eq!(campos["grant_type"], "authorization_code");
        assert_eq!(campos["code_verifier"], verificador);
        assert_eq!(campos["code"], "ejemplo");
        assert_eq!(campos["redirect_uri"], RETORNO);
        assert!(!campos.contains_key("client_secret"));
    }

    #[test]
    fn retorno_solo_para_el_intento_actual() {
        let probar = |consulta: &str| {
            interpretar(
                &format!("GET {RUTA}?{consulta} HTTP/1.1\r\nHost: {LOCAL}\r\n\r\n"),
                "prueba",
            )
        };
        assert!(
            matches!(probar("code=ejemplo&state=prueba&iss=https%3A%2F%2Fdiscord.com"),
            Retorno::Codigo(c) if c == "ejemplo")
        );
        assert!(matches!(
            probar("state=prueba&error=access_denied"),
            Retorno::Fallo(Error::Cancelado)
        ));
        assert!(matches!(
            probar("state=prueba&code=ejemplo&iss=otro"),
            Retorno::Fallo(Error::Discord)
        ));
        assert!(matches!(
            probar("state=otro&code=ejemplo"),
            Retorno::Ignorar
        ));
        assert!(matches!(
            probar("state=prueba&state=otro&code=ejemplo"),
            Retorno::Ignorar
        ));
        assert!(matches!(
            interpretar("GET /favicon.ico HTTP/1.1\r\nHost: localhost", "prueba"),
            Retorno::Ignorar
        ));
    }

    #[test]
    fn afiliacion_comprobada_y_errores_distintos() {
        let id = "333333333333333333";
        let miembro = json!({"user":{"id":id}, "pending":false,"roles":[]});
        assert_eq!(verificar_miembro(StatusCode::OK, &miembro, id), Ok(()));
        assert_eq!(
            verificar_miembro(StatusCode::OK, &miembro, "444444444444444444"),
            Err(Error::Discord)
        );
        assert_eq!(
            verificar_miembro(StatusCode::OK, &json!({}), id),
            Err(Error::Discord)
        );
        assert_eq!(
            verificar_miembro(StatusCode::NOT_FOUND, &json!({"code":10007}), id),
            Err(Error::NoMiembro)
        );
        assert_eq!(
            verificar_miembro(StatusCode::NOT_FOUND, &json!({"code":10004}), id),
            Err(Error::Discord)
        );
        assert_eq!(
            verificar_miembro(StatusCode::SERVICE_UNAVAILABLE, &miembro, id),
            Err(Error::Discord)
        );
        assert_eq!(
            verificar_miembro(StatusCode::OK, &json!({"roles":[]}), id),
            Ok(())
        );
        assert_eq!(
            verificar_miembro(
                StatusCode::OK,
                &json!({"user":{"id":id},"pending":true,"roles":[]}),
                id
            ),
            Err(Error::NoMiembro)
        );
    }

    #[test]
    fn identifica_la_cuenta_autorizada() {
        let perfil = json!({"id":"333333333333333333","username":"prueba","global_name":"Prueba"});
        assert_eq!(
            leer_identidad(&perfil),
            Ok(Identidad {
                id: "333333333333333333".into(),
                usuario: "prueba".into()
            })
        );
        assert_eq!(
            leer_identidad(&json!({"username":"prueba"})),
            Err(Error::Discord)
        );
        assert_eq!(
            leer_identidad(&json!({"id":"333333333333333333"})),
            Err(Error::Discord)
        );
        assert_eq!(
            leer_identidad(&json!({"id":"no-numerico","username":"prueba"})),
            Err(Error::Discord)
        );
    }

    #[test]
    fn cancelacion_previa_al_navegador() {
        assert_eq!(
            entrar(
                &AtomicBool::new(true),
                &AtomicBool::new(false),
                |_| panic!()
            ),
            Err(Error::Cancelado)
        );
    }

    #[test]
    fn reabrir_conserva_el_intento_y_notifica_el_retorno() {
        use std::sync::{mpsc, Arc};
        let escucha = TcpListener::bind("127.0.0.1:0").unwrap();
        let local = escucha.local_addr().unwrap();
        let reabrir = Arc::new(AtomicBool::new(false));
        let bandera = Arc::clone(&reabrir);
        let (tx, rx) = mpsc::channel();
        let hilo = thread::spawn(move || {
            let url = Url::parse("https://ejemplo.invalid/autorizacion").unwrap();
            let aperturas = std::cell::Cell::new(0);
            let respuesta = codigo_local(
                escucha,
                &url,
                "prueba",
                &AtomicBool::new(false),
                &bandera,
                |fase| tx.send(fase).unwrap(),
                |destino| {
                    assert_eq!(destino, url.as_str());
                    aperturas.set(aperturas.get() + 1);
                    Ok(())
                },
            );
            assert_eq!(aperturas.get(), 2);
            respuesta
        });
        let fase = || rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(fase(), Fase::Navegador);
        reabrir.store(true, Ordering::Release);
        assert_eq!(fase(), Fase::Navegador);
        assert!(!reabrir.load(Ordering::Acquire));
        let mut conexion = TcpStream::connect(local).unwrap();
        write!(
            conexion,
            "GET {RUTA}?code=ficticio&state=prueba HTTP/1.1\r\nHost: {LOCAL}\r\n\r\n"
        )
        .unwrap();
        assert_eq!(fase(), Fase::Cuenta);
        assert_eq!(hilo.join().unwrap().unwrap(), "ficticio");
    }

    #[test]
    fn cancelar_mientras_espera_impide_reabrir() {
        let escucha = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse("https://ejemplo.invalid/autorizacion").unwrap();
        let cancelado = AtomicBool::new(false);
        let reabrir = AtomicBool::new(false);
        let aperturas = std::cell::Cell::new(0);
        let resultado = codigo_local(
            escucha,
            &url,
            "prueba",
            &cancelado,
            &reabrir,
            |fase| {
                assert_eq!(fase, Fase::Navegador);
                reabrir.store(true, Ordering::Release);
                cancelado.store(true, Ordering::Release);
            },
            |_| {
                aperturas.set(aperturas.get() + 1);
                Ok(())
            },
        );
        assert_eq!(resultado, Err(Error::Cancelado));
        assert_eq!(aperturas.get(), 1);
    }

    #[test]
    fn respuesta_del_navegador_en_loopback() {
        let escucha = TcpListener::bind("127.0.0.1:0").unwrap();
        let local = escucha.local_addr().unwrap();
        let hilo = thread::spawn(move || {
            let (mut cliente, _) = escucha.accept().unwrap();
            let r = recibir(&mut cliente, "estado-ficticio", &AtomicBool::new(false));
            assert!(matches!(r, Retorno::Codigo(ref c) if c=="ejemplo"));
        });
        let mut conexion = TcpStream::connect(local).unwrap();
        conexion
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write!(
            conexion,
            "GET {RUTA}?code=ejemplo&state=estado-ficticio HTTP/1.1\r\nHost: {LOCAL}\r\n\r\n"
        )
        .unwrap();
        let mut respuesta = String::new();
        conexion.read_to_string(&mut respuesta).unwrap();
        hilo.join().unwrap();
        assert!(respuesta.starts_with("HTTP/1.1 200 OK"));
        assert!(respuesta.contains("Cache-Control: no-store"));
        assert!(!respuesta.contains("estado-ficticio") && !respuesta.contains("ejemplo"));
    }
}
