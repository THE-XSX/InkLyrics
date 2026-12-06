#[cfg(target_os = "windows")]
fn has_windres() -> bool {
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path_var) {
        for cand in ["windres.exe", "x86_64-w64-mingw32-windres.exe", "windres", "x86_64-w64-mingw32-windres"] {
            if dir.join(cand).is_file() {
                return true;
            }
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=../assets/logo.ico");

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" && !has_windres() {
        println!("cargo:warning=windres not found in PATH; skipping Windows .ico resource embedding on GNU host");
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("../assets/logo.ico")
        .set("ProductName", "墨词 InkLyrics")
        .set("FileDescription", "墨词 InkLyrics PC Companion");
    if let Err(e) = res.compile() {
        panic!("Failed to compile Windows resources: {}", e);
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {}
