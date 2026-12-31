//! Instalación del complemento propio de MooClient para Forge 1.8.9.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const JAR: &[u8] = include_bytes!("../../modules/MooClient-1.8.9.jar");
const NOMBRE: &str = "MooClient-1.8.9.jar";

fn apartar_anterior(ruta: &Path) -> io::Result<Option<PathBuf>> {
    if !ruta.is_file() {
        return Ok(None);
    }
    for numero in 0..1000 {
        let sufijo = if numero == 0 {
            "jar.disabled".to_owned()
        } else {
            format!("jar.disabled.{numero}")
        };
        let respaldo = ruta.with_extension(sufijo);
        if !respaldo.exists() {
            fs::rename(ruta, &respaldo)?;
            return Ok(Some(respaldo));
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "demasiados respaldos de MooClient",
    ))
}

fn restaurar(ruta: &Path, respaldo: Option<PathBuf>) -> io::Result<()> {
    if let Some(respaldo) = respaldo {
        fs::rename(respaldo, ruta)?;
    }
    Ok(())
}

/// Instala sólo el JAR de MooClient. Los JAR anteriores quedan desactivados
/// con un nombre de respaldo; Forge no puede cargar dos copias del mismo mod.
fn instalar_en(appdata: &Path, jar: &[u8]) -> io::Result<bool> {
    let mods = appdata.join(".minecraft").join("mods");
    let destino = mods.join("1.8.9").join(NOMBRE);
    let anterior_raiz = mods.join(NOMBRE);
    if destino.is_file() && fs::read(&destino)? == jar {
        return Ok(apartar_anterior(&anterior_raiz)?.is_some());
    }
    fs::create_dir_all(destino.parent().expect("destino con directorio"))?;
    let mut temporal = tempfile::NamedTempFile::new_in(destino.parent().unwrap())?;
    temporal.write_all(jar)?;
    temporal.flush()?;
    let respaldo_raiz = apartar_anterior(&anterior_raiz)?;
    let respaldo_destino = match apartar_anterior(&destino) {
        Ok(respaldo) => respaldo,
        Err(error) => {
            restaurar(&anterior_raiz, respaldo_raiz)?;
            return Err(error);
        }
    };
    if let Err(error) = temporal.persist_noclobber(&destino) {
        restaurar(&destino, respaldo_destino)?;
        restaurar(&anterior_raiz, respaldo_raiz)?;
        return Err(error.error);
    }
    Ok(true)
}

pub fn instalar() -> io::Result<bool> {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA no disponible"))?;
    instalar_en(&appdata, JAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instala_una_vez_y_desactiva_jar_anterior() {
        let base = tempfile::tempdir().unwrap();
        let mods = base.path().join(".minecraft").join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join(NOMBRE), b"version anterior").unwrap();
        assert!(instalar_en(base.path(), b"nueva version").unwrap());
        assert_eq!(
            fs::read(mods.join("1.8.9").join(NOMBRE)).unwrap(),
            b"nueva version"
        );
        assert_eq!(
            fs::read(mods.join("MooClient-1.8.9.jar.disabled")).unwrap(),
            b"version anterior"
        );
        assert!(!instalar_en(base.path(), b"nueva version").unwrap());
        assert!(instalar_en(base.path(), b"version final").unwrap());
        assert_eq!(
            fs::read(mods.join("1.8.9").join(NOMBRE)).unwrap(),
            b"version final"
        );
        assert_eq!(
            fs::read(mods.join("1.8.9").join("MooClient-1.8.9.jar.disabled")).unwrap(),
            b"nueva version"
        );
    }

    #[test]
    fn un_destino_invalido_conserva_el_mod_anterior() {
        let base = tempfile::tempdir().unwrap();
        let mods = base.path().join(".minecraft").join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join(NOMBRE), b"version anterior").unwrap();
        fs::write(mods.join("1.8.9"), b"no es un directorio").unwrap();
        assert!(instalar_en(base.path(), b"version nueva").is_err());
        assert_eq!(fs::read(mods.join(NOMBRE)).unwrap(), b"version anterior");
    }
}
