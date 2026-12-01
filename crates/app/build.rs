fn main() {
    slint_build::compile("ui/app.slint").expect("slint");
    write_version_header();
    embed_resource::compile("litetray.rc", embed_resource::NONE).manifest_optional().expect("resources");
}

/// version.h (next to litetray.rc, git-ignored) gives the exe's version resource the version
/// from Cargo.toml. Written only when it changes, so it doesn't force rebuilds.
fn write_version_header() {
    let v = env!("CARGO_PKG_VERSION");
    let mut n = v.split(['.', '-']).map(|p| p.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    let text = format!("#define LT_VER_NUM {a},{b},{c},0\n#define LT_VER_STR \"{v}\"\n");
    let path = std::path::Path::new("version.h");
    if std::fs::read_to_string(path).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(path, text).expect("version.h");
    }
}
