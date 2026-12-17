fn main() {
    println!("cargo:rerun-if-changed=assets");
    // The setup runs in the downloads folder. It must not load libraries that lie beside it there.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    embed_resource::compile("assets/nervus.rc", embed_resource::NONE).manifest_required().expect("resources");
}
