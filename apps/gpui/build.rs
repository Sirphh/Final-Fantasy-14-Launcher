fn main() {
    #[cfg(windows)]
    if cfg!(feature = "gui") {
        println!("cargo:rerun-if-changed=../../packaging/aethergate.rc");
        println!("cargo:rerun-if-changed=../../assets/crystal.ico");
        let version = env!("CARGO_PKG_VERSION");
        let numbers = format!(
            "{},{},{},0",
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR"),
            env!("CARGO_PKG_VERSION_PATCH")
        );
        let output =
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("aethergate.rc");
        let resource = include_str!("../../packaging/aethergate.rc")
            .replace("assets/crystal.ico", "../../assets/crystal.ico")
            .replace("VERSION_NUMBERS", &numbers)
            .replace("VERSION_TEXT", &format!(r#""{version}""#));
        std::fs::write(&output, resource).expect("write Windows resource");
        embed_resource::compile(output, embed_resource::NONE)
            .manifest_required()
            .expect("compile Aethergate icon and version");
    }
}
