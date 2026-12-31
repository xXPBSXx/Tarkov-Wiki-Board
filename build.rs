fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("icon.ico");
        r.set("ProductName", "Tarkov Wiki Board");
        r.set("FileDescription", "Tarkov Wiki Board");
        r.set("CompanyName", "xXPBSXx");
        r.set("OriginalFilename", "Tarkov-Wiki-Board.exe");
        if let Err(e) = r.compile() {
            println!("cargo:warning=no program icon: {e}");
        }
    }
}
