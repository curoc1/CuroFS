fn main() {
    for path in ["setup/app.rc", "setup/app.manifest", "setup/CuroFS.ico"] {
        println!("cargo:rerun-if-changed={path}");
    }
    embed_resource::compile("setup/app.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
