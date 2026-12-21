fn main() {
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    // docs.rs cross-documents the Rust API without either platform SDK.
    if std::env::var_os("DOCS_RS").is_some() {
        return;
    }
    println!("cargo:rerun-if-changed=native");
    // Only an explicitly instrumented build supplies a native wrapper.
    // A normal SDK build never reads a sibling checkout or development files.
    println!("cargo:rerun-if-env-changed=WITCHUI_HARNESS");
    let mut build = cc::Build::new();
    let harness = std::env::var_os("WITCHUI_HARNESS").map(std::path::PathBuf::from);
    if let Some(dir) = &harness {
        assert!(
            dir.is_absolute() && dir.is_dir(),
            "WITCHUI_HARNESS must be an absolute directory"
        );
        println!("cargo:rerun-if-changed={}", dir.display());
        build.include("native").include(dir);
    }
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
        if harness.is_some() && std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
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
                .file(harness.map_or_else(|| "native/mac/window.m".into(), |dir| dir.join("mac.m")))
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
                .file(harness.map_or_else(
                    || "native/windows/window.cpp".into(),
                    |dir| dir.join("windows.cpp"),
                ))
                .compile("wui_host");
            for lib in ["d2d1", "dwrite", "user32", "gdi32", "imm32"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        _ => panic!("WitchUI needs macOS or Windows. Use witchui-core for headless targets."),
    }
}
