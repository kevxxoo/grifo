fn main() {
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
