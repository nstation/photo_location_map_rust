#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{env, fs::File, path::PathBuf};

    use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
    use image::imageops::FilterType;

    const SOURCE_ICON: &str = "assets/icon.png";
    println!("cargo:rerun-if-changed={SOURCE_ICON}");

    let source = image::open(SOURCE_ICON)?;
    let output_path = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?)
        .join("PhotoLocationMap.ico");

    let mut icon = IconDir::new(ResourceType::Icon);
    for size in [16, 32, 48, 256] {
        let rgba = source
            .resize_exact(size, size, FilterType::Lanczos3)
            .to_rgba8()
            .into_raw();
        let image = IconImage::from_rgba_data(size, size, rgba);
        icon.add_entry(IconDirEntry::encode(&image)?);
    }
    icon.write(File::create(&output_path)?)?;

    winresource::WindowsResource::new()
        .set_icon(output_path.to_str().ok_or("invalid icon output path")?)
        .set("ProductName", "PhotoLocationMap")
        .set("FileDescription", "PhotoLocationMap")
        .set("OriginalFilename", "PhotoLocationMap.exe")
        .compile()?;

    Ok(())
}

#[cfg(not(windows))]
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.png");
}
