fn main() {
    // ZIP alignment alone cannot change ELF PT_LOAD alignment on 16 KiB devices.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384");
    }
    tauri_build::build();
}
