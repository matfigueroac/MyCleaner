fn main() {
    if cfg!(target_os = "windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/mycleaner.ico");
        res.set("ProductName", "MyCleaner");
        res.set("FileDescription", "MyCleaner · Mantenimiento de Windows");
        res.set("CompanyName", "Matías Figueroa");
        res.set("LegalCopyright", "Copyright © 2026 Matías Figueroa (MIT)");
        res.compile()
            .expect("No se pudieron compilar los recursos de Windows");
    }
}
