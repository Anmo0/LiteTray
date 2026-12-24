fn main() {
    // The Arabic texts are one file for the windows and the Rust code (litetray_core::lang).
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("../core/lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).expect("slint");
    write_version_header();
    embed_resource::compile("litetray.rc", embed_resource::NONE).manifest_optional().expect("resources");
}

/// The version the exe reports: the release tag when the release workflow sets
/// LITETRAY_VERSION (e.g. "v1.5.3"), else Cargo.toml's. Before this, every release reported
/// Cargo.toml's 1.5.0, so the updater kept offering the same release again.
fn version() -> String {
    println!("cargo:rerun-if-env-changed=LITETRAY_VERSION");
    match std::env::var("LITETRAY_VERSION") {
        Ok(tag) if !tag.trim().is_empty() => {
            let v = tag.trim().trim_start_matches(['v', 'V']).to_string();
            let ok = v.split('.').count() == 3 && v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            assert!(ok, "LITETRAY_VERSION must look like v1.2.3, got {tag:?}");
            v
        }
        _ => env!("CARGO_PKG_VERSION").to_string(),
    }
}

/// version.h (next to litetray.rc, git-ignored) gives the exe's version resource the same
/// version the app reports (see `version`). Written only when it changes, so it doesn't force rebuilds.
fn write_version_header() {
    let v = version();
    println!("cargo:rustc-env=LT_VERSION={v}");
    let v = v.as_str();
    let mut n = v.split(['.', '-']).map(|p| p.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    let text = format!("#define LT_VER_NUM {a},{b},{c},0\n#define LT_VER_STR \"{v}\"\n");
    let path = std::path::Path::new("version.h");
    if std::fs::read_to_string(path).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(path, text).expect("version.h");
    }
}
