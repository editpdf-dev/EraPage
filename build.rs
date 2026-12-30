fn main() {
    // En Windows incrusta el icono en el ejecutable para que el acceso directo,
    // el instalador y el Explorador muestren el icono de EraPage.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=icons/icon.ico");
        let mut recurso = winresource::WindowsResource::new();
        recurso.set_icon("icons/icon.ico");
        recurso.compile().expect("no se pudo incrustar el icono");
    }
}
