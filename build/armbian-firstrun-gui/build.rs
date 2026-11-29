fn main() {
    // Translations: po/<lang>/LC_MESSAGES/armbian-firstrun-gui.po. Slint bundles them for the
    // window. The i18n module reads the same files: CATALOGS lists them.
    let mut catalogs = vec![];
    for entry in std::fs::read_dir("po").expect("po directory").flatten() {
        let file = entry.path().join("LC_MESSAGES/armbian-firstrun-gui.po");
        if file.is_file() {
            let lang = entry.file_name().to_string_lossy().into_owned();
            let path = std::fs::canonicalize(&file).expect("po file");
            catalogs.push(format!("    ({lang:?}, include_str!({:?})),\n", path.display().to_string()));
        }
    }
    catalogs.sort();
    // Keyboard names: po/xkeyboard-config/<lang>.po (po/xkb.py).
    let mut keyboards = vec![];
    for entry in std::fs::read_dir("po/xkeyboard-config").expect("po/xkeyboard-config directory").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(lang) = name.strip_suffix(".po") {
            let path = std::fs::canonicalize(entry.path()).expect("po file");
            keyboards.push(format!("    ({lang:?}, include_str!({:?})),\n", path.display().to_string()));
        }
    }
    keyboards.sort();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("catalogs.rs");
    let code = format!(
        "pub static CATALOGS: &[(&str, &str)] = &[\n{}];\npub static KEYBOARDS: &[(&str, &str)] = &[\n{}];\n",
        catalogs.concat(),
        keyboards.concat()
    );
    std::fs::write(out, code).unwrap();
    println!("cargo:rerun-if-changed=po");

    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()).with_bundled_translations("po");
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint build failed");
}
