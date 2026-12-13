use std::{env, fs, path::PathBuf};

fn main() {
    // Slint compiles the UI catalog. Generate a matching static lookup for
    // tray menus, services and other Rust code from the very same PO file.
    let path = "locales/zh-CN/LC_MESSAGES/glint.po";
    println!("cargo:rerun-if-changed={path}");
    let mut catalog = rspolib::pofile(path).expect("read Glint translations");
    // Rust uses binary search, independent of the order saved by the PO editor.
    catalog
        .entries
        .sort_unstable_by(|a, b| a.msgid.cmp(&b.msgid));
    let mut entries = String::from("const MESSAGES: &[(&str, &str)] = &[\n");
    for entry in catalog.entries {
        let translated = entry.msgstr.expect("missing translation");
        assert!(
            !translated.is_empty(),
            "empty translation for {}",
            entry.msgid
        );
        entries.push_str(&format!("({:?}, {:?}),\n", entry.msgid, translated));
    }
    entries.push_str("];\n");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("messages.rs");
    fs::write(output, entries).unwrap();
    let cfg = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_default_translation_context(slint_build::DefaultTranslationContext::None)
        .with_bundled_translations("locales");
    slint_build::compile_with_config("ui/app.slint", cfg).unwrap();
}
