#[path = "build_support/messages.rs"]
mod messages;

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    messages::generate()?;
    #[cfg(feature = "http")]
    {
        println!("cargo:rerun-if-changed=api/numera.proto");
        let schema =
            protox::compile(["api/numera.proto"], ["api"]).map_err(std::io::Error::other)?;
        tonic_prost_build::configure()
            .build_client(false)
            .boxed(".numera.v1.ConvertReply.result.complete")
            .compile_fds(schema)?;
    }
    #[cfg(all(windows, feature = "gui"))]
    add_icon()?;
    Ok(())
}

#[cfg(all(windows, feature = "gui"))]
#[path = "src/gui/icon.rs"]
mod icon;

#[cfg(all(windows, feature = "gui"))]
fn add_icon() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=src/gui/icon.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }

    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("numera.ico");
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 24, 32, 48, 64, 128, 256] {
        let image = ico::IconImage::from_rgba_data(size, size, icon::rgba(size));
        dir.add_entry(ico::IconDirEntry::encode(&image)?);
    }
    dir.write(std::fs::File::create(&path)?)?;
    winresource::WindowsResource::new()
        .set_icon(&path.to_string_lossy())
        .set("ProductName", "Numera")
        .set("FileDescription", "Numera · Numbers and formulas")
        .set("OriginalFilename", "numera-gui.exe")
        .compile_for("numera-gui")
}
