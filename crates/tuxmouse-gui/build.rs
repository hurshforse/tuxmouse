//! Builds the cxx-qt bridge, the C++ helpers and the `io.github.tuxmouse`
//! QML module. Every `qml/*.qml` file is compiled into the binary.

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn qml_files() -> Vec<String> {
    println!("cargo::rerun-if-changed=qml");
    let mut files: Vec<String> = std::fs::read_dir("qml")
        .expect("qml directory")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".qml"))
        .map(|n| format!("qml/{n}"))
        .collect();
    files.sort();
    files
}

/// Include directories of the KDE Frameworks used by the tray
/// (KStatusNotifierItem, KDBusAddons). KF6 ships no pkg-config files: the
/// headers live under `<prefix>/include/KF6/<Module>`. `KF6_INCLUDE_DIR`
/// and `KF6_LIB_DIR` override the search.
fn kf6_paths() -> (Vec<String>, Option<String>) {
    println!("cargo::rerun-if-env-changed=KF6_INCLUDE_DIR");
    println!("cargo::rerun-if-env-changed=KF6_LIB_DIR");
    let roots: Vec<String> = match std::env::var("KF6_INCLUDE_DIR") {
        Ok(d) if !d.is_empty() => vec![d],
        _ => vec!["/usr/include/KF6".into(), "/usr/local/include/KF6".into()],
    };
    let root = roots
        .iter()
        .find(|r| std::path::Path::new(&format!("{r}/KStatusNotifierItem")).is_dir())
        .unwrap_or_else(|| {
            panic!(
                "KStatusNotifierItem headers not found in {roots:?}; install \
                 kf6-kstatusnotifieritem-devel and kf6-kdbusaddons-devel (Fedora) \
                 or set KF6_INCLUDE_DIR"
            )
        });
    let includes = ["KStatusNotifierItem", "KDBusAddons"]
        .iter()
        .map(|m| format!("{root}/{m}"))
        .collect();
    let lib_dir = std::env::var("KF6_LIB_DIR").ok().filter(|d| !d.is_empty());
    (includes, lib_dir)
}

fn main() {
    let (kf6_includes, kf6_lib_dir) = kf6_paths();
    let builder =
        CxxQtBuilder::new_qml_module(QmlModule::new("io.github.tuxmouse").qml_files(qml_files()))
            .qt_module("Gui")
            .qt_module("Widgets")
            .qt_module("Quick")
            .qt_module("QuickControls2")
            .qt_module("DBus")
            .files(["src/bridge.rs"])
            .qrc("qml/resources.qrc")
            .cpp_file("cpp/app.cpp")
            // A header is run through moc (TuxTray is a QObject).
            .cpp_file("cpp/tray.h")
            .cpp_file("cpp/tray.cpp");
    // GCC 16 warns about Qt's own headers (-Wsfinae-incomplete); keep the
    // build log readable.
    let builder = unsafe {
        builder.cc_builder(|cc| {
            cc.flag_if_supported("-Wno-sfinae-incomplete");
            for dir in &kf6_includes {
                cc.include(dir);
            }
        })
    };
    builder.build();
    if let Some(dir) = kf6_lib_dir {
        println!("cargo::rustc-link-search=native={dir}");
    }
    println!("cargo::rustc-link-lib=KF6StatusNotifierItem");
    println!("cargo::rustc-link-lib=KF6DBusAddons");
}
