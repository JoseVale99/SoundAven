fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/soundaven.ico");
        println!("cargo:rerun-if-changed=assets/soundaven.rc");
        embed_resource::compile("assets/soundaven.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Embed SoundAven Windows icon");
    }
    println!("cargo:rerun-if-changed=src/pw.c");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "linux" {
        let pw = pkg_config::Config::new()
            .cargo_metadata(false)
            .probe("libpipewire-0.3")
            .expect("Install pipewire-devel or libpipewire-0.3-dev");
        cc::Build::new()
            .std("gnu11")
            .includes(pw.include_paths)
            .file("src/pw.c")
            .compile("timbryx_pw");
        println!("cargo:rustc-link-lib=pipewire-0.3");
    }
}
