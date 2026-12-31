use crate::acceso::Error;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub enum Idioma {
    #[default]
    Es,
    En,
}
impl Idioma {
    pub fn texto<'a>(self, es: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Es => es,
            Self::En => en,
        }
    }
    pub fn otro(self) -> Self {
        match self {
            Self::Es => Self::En,
            Self::En => Self::Es,
        }
    }
    fn ruta() -> Option<PathBuf> {
        Some(PathBuf::from(env::var_os("LOCALAPPDATA")?))
            .filter(|p| p.is_absolute())
            .map(|p| p.join("Moo Client").join("idioma.txt"))
    }
    fn cargar(ruta: &Path) -> Self {
        match fs::read_to_string(ruta).as_deref() {
            Ok("en") => Self::En,
            _ => Self::Es,
        }
    }
    pub fn leer() -> Self {
        Self::ruta()
            .as_deref()
            .map(Self::cargar)
            .unwrap_or_default()
    }
    fn escribir(self, ruta: &Path) -> io::Result<()> {
        let dir = ruta.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        let mut archivo = tempfile::NamedTempFile::new_in(dir)?;
        archivo.write_all(self.texto("es", "en").as_bytes())?;
        archivo.persist(ruta).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn guardar(self) -> io::Result<()> {
        self.escribir(&Self::ruta().ok_or(io::ErrorKind::NotFound)?)
    }
}

#[derive(Debug)]
pub enum Aviso {
    Inicio,
    Acceso(Error),
    Guardar,
    Borrar,
    Idioma,
    Copiado,
}
impl Aviso {
    pub fn texto(&self, idioma: Idioma) -> &'static str {
        let (es, en) = match self {
            Self::Inicio => (
                "No se pudo iniciar el acceso. Vuelve a intentarlo.",
                "Sign-in could not start. Try again.",
            ),
            Self::Acceso(e) => match e {
                Error::Cancelado => (
                    "Cancelaste el acceso. Puedes volver a intentarlo.",
                    "Sign-in cancelled. You can try again.",
                ),
                Error::Tiempo => (
                    "Discord no respondió. Comprueba tu conexión.",
                    "Discord did not respond. Check your connection.",
                ),
                Error::Puerto => (
                    "Cierra otras ventanas de acceso. El puerto 58742 está ocupado.",
                    "Port 58742 is busy. Close other sign-in windows.",
                ),
                Error::Navegador => (
                    "Comprueba el navegador predeterminado y vuelve a intentarlo.",
                    "Check your default browser and try again.",
                ),
                Error::Conexion => (
                    "Sin conexión a Discord. Comprueba tu red y vuelve a intentarlo.",
                    "Could not reach Discord. Check your network and try again.",
                ),
                Error::Discord => (
                    "Discord no pudo verificar tu cuenta. Vuelve a intentarlo.",
                    "Discord could not verify your account. Try again.",
                ),
                Error::NoMiembro => (
                    "Únete al servidor o usa una cuenta que ya pertenezca a él.",
                    "Join the server or use an account that is already a member.",
                ),
            },
            Self::Guardar => (
                "Windows no pudo guardar el acceso. Vuelve a entrar al abrir Moo.",
                "Windows could not save your session. Sign in again when you reopen Moo.",
            ),
            Self::Borrar => (
                "Revisa los permisos de Windows e intenta cerrar sesión de nuevo.",
                "Check Windows permissions and try signing out again.",
            ),
            Self::Idioma => (
                "No se guardó el idioma. Revisa los permisos de Windows.",
                "Language preference not saved. Check Windows permissions.",
            ),
            Self::Copiado => (
                "Dirección copiada. Pulsa Esc para volver.",
                "URL copied. Press Esc to go back.",
            ),
        };
        idioma.texto(es, en)
    }
}
#[test]
fn idioma_persistente_independiente_de_la_sesion() {
    let carpeta = tempfile::tempdir().unwrap();
    let ruta = carpeta.path().join("idioma.txt");
    for i in [Idioma::En, Idioma::Es] {
        i.escribir(&ruta).unwrap();
        assert_eq!(Idioma::cargar(&ruta), i);
    }
    fs::write(&ruta, b"?").unwrap();
    assert_eq!(Idioma::cargar(&ruta), Idioma::default());
}
