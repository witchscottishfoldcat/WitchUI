fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=tools/mac-probe.m");
    println!("cargo:rerun-if-changed=tools/desk-probe.m");
    println!("cargo:rerun-if-changed=tools/windows-probe.m");
    println!("cargo:rerun-if-changed=tools/paced-probe.m");
    match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => {
            cc::Build::new()
                .file("native/mac/window.m")
                .flag("-fobjc-arc")
                .compile("wui_host");
            for lib in ["Cocoa", "CoreText", "QuartzCore"] {
                println!("cargo:rustc-link-lib=framework={lib}");
            }
        }
        "windows" => {
            cc::Build::new()
                .cpp(true)
                .std("c++17")
                .file("native/windows/window.cpp")
                .compile("wui_host");
            for lib in ["d2d1", "dwrite", "user32", "gdi32", "imm32"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        _ => panic!("WitchUI needs macOS or Windows. Use witchui-core for headless targets."),
    }
}
