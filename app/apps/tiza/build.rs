fn main() {
    println!("cargo:rerun-if-changed=../../assets/app-icon/icono.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../../assets/app-icon/icono.ico").set("ProductName", "Tiza").set("FileDescription", "Tiza");
        if let Err(e) = r.compile() {
            println!("cargo:warning={e}");
        }
    }
}
