fn main() {
    let c = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/main.slint", c).expect("window layout");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../src-tauri/icons/icon.ico");
    r.set("ProductName", "MediaBot").set("FileDescription", "MediaBot");
    r.set("LegalCopyright", "GPL-3.0-or-later").set("OriginalFilename", "mediabot.exe");
    r.compile().expect("icon and version information");
}
