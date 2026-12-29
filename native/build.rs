fn main() {
    // Payload del instalador: GRIFO_PAYLOAD apunta al portable compilado
    // (grifo.exe) al compilar grifo-setup; sin él, un archivo vacío y el
    // instalador da error claro en vez de instalarse a sí mismo.
    println!("cargo:rerun-if-env-changed=GRIFO_PAYLOAD");
    if std::env::var_os("GRIFO_PAYLOAD").is_none() {
        let stub = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("payload-vacio.bin");
        let _ = std::fs::write(&stub, b"");
        println!("cargo:rustc-env=GRIFO_PAYLOAD={}", stub.display());
    }
    // Icono oficial embebido como recurso Windows (RT_ICON/RT_GROUP_ICON)
    // para que Grifo.exe y sus accesos directos muestren el logo, no el genérico.
    println!("cargo:rerun-if-changed=grifo.rc");
    println!("cargo:rerun-if-changed=grifo-admin.rc");
    println!("cargo:rerun-if-changed=grifo.manifest");
    println!("cargo:rerun-if-changed=grifo-setup.manifest");
    println!("cargo:rerun-if-changed=../assets/logo-grifo.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Solo el programa pide administrador (un UAC al abrir, medición ETW
        // y reglas sin banner). El instalador/desinstalador lleva el mismo
        // icono pero sin manifiesto: instalar encima no pide permisos.
        embed_resource::compile_for("grifo-admin.rc", ["grifo"], embed_resource::NONE)
            .manifest_required()
            .unwrap();
        embed_resource::compile_for("grifo.rc", ["grifo-setup"], embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
