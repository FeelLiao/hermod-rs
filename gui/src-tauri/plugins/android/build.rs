fn main() {
    // Native methods are private to the host; only the app's typed commands are exposed.
    tauri_plugin::Builder::new(&[])
        .android_path("android")
        .build();
}
