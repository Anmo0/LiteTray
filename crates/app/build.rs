fn main() {
    slint_build::compile("ui/app.slint").expect("slint");
    embed_resource::compile("litetray.rc", embed_resource::NONE).manifest_optional().expect("resources");
}
