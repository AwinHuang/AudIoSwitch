fn main() {
    println!("cargo:rerun-if-changed=assets/AudIoSwitch.rc");
    println!("cargo:rerun-if-changed=assets/AudIoSwitch.ico");
    embed_resource::compile("assets/AudIoSwitch.rc", embed_resource::NONE)
        .manifest_required()
        .expect("failed to embed the AudIoSwitch icon");
}
