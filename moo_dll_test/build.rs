use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-env-changed=MOO_AGENT_JAR");
    println!("cargo:rustc-check-cfg=cfg(moo_agent_bundle)");
    if let Some(source) = env::var_os("MOO_AGENT_JAR") {
        let source = PathBuf::from(source);
        assert!(
            source.is_file(),
            "MOO_AGENT_JAR debe apuntar a un JAR existente"
        );
        println!("cargo:rerun-if-changed={}", source.display());
        let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("moo-agent.jar");
        std::fs::copy(source, &output).expect("No se pudo integrar el agente de MooClient");
        println!("cargo:rustc-env=MOO_AGENT_BUNDLE={}", output.display());
        println!("cargo:rustc-cfg=moo_agent_bundle");
    }
    println!("cargo:rerun-if-changed=resources.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let numeros = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let plantilla = std::fs::read_to_string("resources.rc").unwrap();
    let recurso = dir.join("moo.rc");
    std::fs::write(
        &recurso,
        plantilla
            .replace("MOO_FILEVERSION", &numeros)
            .replace("MOO_VERSION", &format!("\"{version}\\0\"")),
    )
    .unwrap();
    let (salida, resultado) = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let archivo = dir.join("moo.res");
        let estado = Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&archivo)
            .arg(&recurso)
            .status()
            .expect("Abre la consola de desarrollo de Visual Studio con el SDK de Windows.");
        (archivo, estado)
    } else {
        let archivo = dir.join("moo-icon.o");
        let estado = Command::new(env::var_os("WINDRES").unwrap_or_else(|| "windres".into()))
            .arg(&recurso)
            .args(["-I", ".", "-O", "coff", "-o"])
            .arg(&archivo)
            .status()
            .expect("Se requiere windres de MinGW para compilar el icono de Windows.");
        (archivo, estado)
    };
    assert!(
        resultado.success(),
        "No se pudo compilar el icono de Moo Client."
    );
    println!("cargo:rustc-link-arg={}", salida.display());
}
