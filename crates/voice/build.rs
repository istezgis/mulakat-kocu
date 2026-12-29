//! Eski macOS sürümlerini de desteklerken whisper'ın Metal kodu "bu sürümde var mı?" diye sorar.
//! Sorunun cevabı Apple derleyicisinin kendi kitaplığındadır; Rust onu kendiliğinden bağlamaz.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let output = Command::new("xcrun")
        .args(["clang", "--print-runtime-dir"])
        .output()
        .expect("Xcode komut satırı araçları gerekli");
    let folder = String::from_utf8(output.stdout).expect("klasör adı okunamadı");
    println!("cargo:rustc-link-search=native={}", folder.trim());
    println!("cargo:rustc-link-lib=static=clang_rt.osx");
}
