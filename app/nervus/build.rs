fn main() {
    println!("cargo:rerun-if-changed=assets");
    embed_resource::compile("assets/nervus.rc", embed_resource::NONE).manifest_required().expect("resources");
}
