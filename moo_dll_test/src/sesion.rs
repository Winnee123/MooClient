//! Recuerdo local de una sesión verificada. Los tokens OAuth se guardan
//! cifrados con DPAPI para el usuario actual de Windows y se revalidan contra
//! Discord antes de conceder acceso o inyectar.
use crate::ids::{APLICACION, SERVIDOR};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    ptr, slice,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub acceso: String,
    pub refresco: String,
    pub expira: u64,
}

#[derive(Clone)]
pub struct Recuerdo {
    archivo: PathBuf,
}

impl Recuerdo {
    pub fn local() -> Option<Self> {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|raiz| raiz.is_absolute())
            .map(|raiz| Self::en(&raiz.join("Moo Client")))
    }

    pub fn en(carpeta: &Path) -> Self {
        Self {
            archivo: carpeta.join(format!("sesion-{APLICACION}-{SERVIDOR}.dat")),
        }
    }

    pub fn cargar(&self) -> Option<Tokens> {
        let archivo = fs::File::open(&self.archivo).ok()?;
        let mut bytes = Vec::new();
        archivo.take(16_385).read_to_end(&mut bytes).ok()?;
        if bytes.is_empty() || bytes.len() > 16_384 {
            return None;
        }
        let claro = dpapi(&mut bytes, Operacion::Leer).ok()?;
        let datos: Value = serde_json::from_slice(&claro).ok()?;
        if datos["v"].as_u64() != Some(1) {
            return None;
        }
        let acceso = datos["access_token"]
            .as_str()
            .filter(|v| !v.is_empty())?
            .to_owned();
        let refresco = datos["refresh_token"]
            .as_str()
            .filter(|v| !v.is_empty())?
            .to_owned();
        let expira = datos["expires_at"].as_u64()?;
        Some(Tokens {
            acceso,
            refresco,
            expira,
        })
    }

    pub fn guardar(&self, tokens: &Tokens) -> io::Result<()> {
        if tokens.acceso.is_empty() || tokens.refresco.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut claro = serde_json::to_vec(&json!({
            "v": 1,
            "access_token": &tokens.acceso,
            "refresh_token": &tokens.refresco,
            "expires_at": tokens.expira,
        }))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let cifrado = dpapi(&mut claro, Operacion::Guardar)?;
        let directorio = self.archivo.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(directorio)?;
        let mut nuevo = tempfile::NamedTempFile::new_in(directorio)?;
        nuevo.write_all(&cifrado)?;
        nuevo.as_file().sync_all()?;
        nuevo.persist(&self.archivo).map_err(|e| e.error)?;
        Ok(())
    }

    pub fn olvidar(&self) -> io::Result<()> {
        match fs::remove_file(&self.archivo) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            resultado => resultado,
        }
    }
}

enum Operacion {
    Guardar,
    Leer,
}

fn dpapi(datos: &mut [u8], operacion: Operacion) -> io::Result<Vec<u8>> {
    let entrada = CRYPT_INTEGER_BLOB {
        cbData: datos
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: datos.as_mut_ptr(),
    };
    let mut salida = CRYPT_INTEGER_BLOB::default();
    // SAFETY: la entrada y la salida viven durante la llamada. Se usa el
    // contexto del usuario actual, sin interfaz y sin permisos de máquina.
    let ok = unsafe {
        match operacion {
            Operacion::Guardar => CryptProtectData(
                &entrada,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut salida,
            ),
            Operacion::Leer => CryptUnprotectData(
                &entrada,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut salida,
            ),
        }
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if salida.pbData.is_null() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: Windows entregó cbData bytes válidos. Copiamos antes de
    // liberar la memoria una sola vez mediante LocalFree.
    unsafe {
        let copia = slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec();
        LocalFree(salida.pbData.cast());
        Ok(copia)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ejemplo() -> Tokens {
        Tokens {
            acceso: "acceso-de-prueba".into(),
            refresco: "refresco-de-prueba".into(),
            expira: 1_900_000_000,
        }
    }

    #[test]
    fn legible_al_reabrir_y_borrado_idempotente() {
        let entorno = tempfile::tempdir().unwrap();
        let primer_inicio = Recuerdo::en(entorno.path());
        let tokens = ejemplo();
        assert!(primer_inicio.cargar().is_none());
        primer_inicio.guardar(&tokens).unwrap();
        let datos = fs::read(&primer_inicio.archivo).unwrap();
        assert_ne!(
            datos,
            br#"{"v":1,"access_token":"acceso-de-prueba","refresh_token":"refresco-de-prueba","expires_at":1900000000}"#
        );
        let reinicio = Recuerdo::en(entorno.path());
        assert_eq!(reinicio.cargar(), Some(tokens));
        reinicio.olvidar().unwrap();
        reinicio.olvidar().unwrap();
        assert!(primer_inicio.cargar().is_none());
    }

    #[test]
    fn ignora_un_registro_incompleto_o_distinto() {
        let entorno = tempfile::tempdir().unwrap();
        let local = Recuerdo::en(entorno.path());
        fs::write(&local.archivo, b"registro incompleto").unwrap();
        assert!(local.cargar().is_none());
        let ajeno = dpapi(&mut b"OtraAplicacion".to_vec(), Operacion::Guardar).unwrap();
        fs::write(&local.archivo, ajeno).unwrap();
        assert!(local.cargar().is_none());
        let mut sin_refresco = ejemplo();
        sin_refresco.refresco.clear();
        assert!(local.guardar(&sin_refresco).is_err());
        local.guardar(&ejemplo()).unwrap();
        assert_eq!(local.cargar(), Some(ejemplo()));
    }
}
