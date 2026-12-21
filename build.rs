fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=tools/canvas-probe.m");
    println!("cargo:rerun-if-changed=tools/studio-probe.m");
    println!("cargo:rerun-if-changed=tools/mac-probe.m");
    println!("cargo:rerun-if-changed=tools/desk-probe.m");
    println!("cargo:rerun-if-changed=tools/windows-probe.m");
    println!("cargo:rerun-if-changed=tools/paced-probe.m");
    println!("cargo:rerun-if-changed=tools/motion-probe.m");
    println!("cargo:rerun-if-changed=tools/soak-probe.m");
    println!("cargo:rerun-if-changed=tools/platform-probe.m");
    let mut build = cc::Build::new();
    if std::env::var_os("CARGO_FEATURE_ACCESSIBILITY").is_some() {
        build.define("WUI_AX", None);
    }

    if std::env::var_os("CARGO_FEATURE_MOTION").is_some() {
        build.define("WUI_MOTION", None);
    }

    if std::env::var_os("CARGO_FEATURE_VIEW").is_some() {
        build.define("WUI_VIEW", None);
    }
    if std::env::var_os("CARGO_FEATURE_TELEMETRY").is_some() {
        build.define("WUI_TRACE", None);
        if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
            println!("cargo:rustc-link-lib=psapi");
        }
    }
    if std::env::var_os("CARGO_FEATURE_STUDIO").is_some() {
        build.define("WUI_STUDIO", None);
        if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
            println!("cargo:rustc-link-lib=comdlg32");
        }
    }
    if std::env::var_os("CARGO_FEATURE_VECTOR").is_some() {
        build.define("WUI_VECTOR", None);
    }
    match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => {
            build
                .file("native/mac/window.m")
                .flag("-fobjc-arc")
                .compile("wui_host");
            for lib in ["Cocoa", "CoreText", "QuartzCore"] {
                println!("cargo:rustc-link-lib=framework={lib}");
            }
        }
        "windows" => {
            build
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
