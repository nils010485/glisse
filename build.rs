use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    for file in ["glisse.rc", "glisse.manifest", "glisse.ico"] {
        println!("cargo:rerun-if-changed=packaging/windows/{file}");
    }
    let version = env!("CARGO_PKG_VERSION");
    embed_resource::compile(
        "packaging/windows/glisse.rc",
        embed_resource::ParamsMacrosAndIncludeDirs(
            &[
                format!("GLISSE_VERSION={version}"),
                format!("GLISSE_NUMBERS={},0", version.replace('.', ",")),
            ],
            &["packaging/windows"],
        ),
    )
    .manifest_required()
    .expect("Windows application resources");
}
