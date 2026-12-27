fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=app.manifest");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set_manifest_file("app.manifest")
            .set("ProductName", "Honor ADB Package Manager")
            .set("FileDescription", "Honor ADB Package Manager (Rust)")
            .set("CompanyName", "HonorAdbPackageManager")
            .set("LegalCopyright", "For personal use only")
            .set("FileVersion", "1.4.0.0")
            .set("ProductVersion", "1.4.0.0");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Windows resource compilation skipped: {err}");
        }
    }
}
