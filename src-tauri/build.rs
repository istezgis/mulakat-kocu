// build.rs, asıl kod derlenmeden önce çalışır. Tauri burada ikonları ve izinleri hazırlar.
fn main() {
    tauri_build::build()
}
