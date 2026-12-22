fn main() {
    if std::env::var_os("CARGO_FEATURE_CUSTOM_PROTOCOL").is_some() {
        println!("cargo:rerun-if-changed=../dist");
    }
    println!("cargo:rerun-if-changed=../src/providers.json");
    tauri_build::build()
}
