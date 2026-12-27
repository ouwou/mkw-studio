fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "Mario Kart Wii Studio").set("FileDescription", "Mario Kart Wii Studio");
    if let Err(e) = r.compile() { println!("cargo:warning=no icon in the exe: {e}"); }
}
