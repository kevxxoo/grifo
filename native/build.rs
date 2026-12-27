fn main() {
    // Payload del instalador: GRIFO_PAYLOAD apunta a Grifo.exe en el workflow;
    // sin él, un archivo vacío (el instalador se copia a sí mismo).
    println!("cargo:rerun-if-env-changed=GRIFO_PAYLOAD");
    if std::env::var_os("GRIFO_PAYLOAD").is_none() {
        let stub = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload-vacio.bin");
        let _ = std::fs::write(&stub, b"");
        println!("cargo:rustc-env=GRIFO_PAYLOAD={}", stub.display());
    }
    // Icono oficial embebido como recurso Windows (RT_ICON/RT_GROUP_ICON)
    // para que Grifo.exe y sus accesos directos muestren el logo, no el genérico.
    println!("cargo:rerun-if-changed=grifo.rc");
    println!("cargo:rerun-if-changed=../assets/logo-grifo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("grifo.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
