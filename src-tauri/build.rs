fn main() {
    #[cfg(target_os = "macos")]
    link_macos_clang_rt();

    tauri_build::build()
}

#[cfg(target_os = "macos")]
fn link_macos_clang_rt() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let Ok(output) = std::process::Command::new("clang")
        .arg("--print-resource-dir")
        .output()
    else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let resource_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if resource_dir.is_empty() {
        return;
    }
    let darwin_dir = std::path::PathBuf::from(resource_dir)
        .join("lib")
        .join("darwin");
    if darwin_dir.join("libclang_rt.osx.a").is_file() {
        println!("cargo:rustc-link-search=native={}", darwin_dir.display());
        println!("cargo:rustc-link-lib=static=clang_rt.osx");
    }
}
