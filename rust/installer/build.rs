fn main() {
    println!("cargo:rerun-if-changed=../app/assets/chinhuei_logo.png");
    println!("cargo:rerun-if-changed=../../dist/ChinHuei_Door_Studio.exe");

    #[cfg(windows)]
    {
        use std::path::PathBuf;
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
        let png_path = PathBuf::from("../app/assets/chinhuei_logo.png");
        let ico_path = out_dir.join("chinhuei_door_studio.ico");

        if let Err(e) = write_multi_size_ico(&png_path, &ico_path) {
            println!("cargo:warning=Multi-size ICO fallback: {e}");
            if let Ok(img) = image::open(&png_path) {
                let resized = img.resize_exact(256, 256, image::imageops::FilterType::Lanczos3);
                if let Err(e2) = resized.save_with_format(&ico_path, image::ImageFormat::Ico) {
                    println!("cargo:warning=Could not generate ICO: {e2}");
                }
            }
        }

        let mut res = winres::WindowsResource::new();
        if ico_path.exists() {
            res.set_icon(ico_path.to_str().unwrap_or(""));
        }
        res.set("ProductName", "CHIN HUEI Door Studio Installer");
        res.set("FileDescription", "Trình cài đặt CHIN HUEI Door Studio");
        res.set(
            "CompanyName",
            "Chin Huei Plastic Industrial Joint-Stock Company",
        );
        res.set("FileVersion", "0.1.0");
        res.set("ProductVersion", "0.1.0");
        match res.compile() {
            Ok(()) => {
                // On x86_64-pc-windows-gnu, GNU ld drops resource.o from libresource.a
                // because no Rust symbol references .rsrc; link resource.o directly.
                let res_obj = out_dir.join("resource.o");
                if res_obj.exists() {
                    println!(
                        "cargo:rustc-link-arg-bin=ChinHuei_Door_Studio_Setup={}",
                        res_obj.display()
                    );
                }
            }
            Err(e) => {
                println!("cargo:warning=winres compile failed: {e}");
            }
        }
    }
}

#[cfg(windows)]
fn write_multi_size_ico(
    png_path: &std::path::Path,
    ico_path: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};

    let img = image::open(png_path)?;
    let sizes = [16u32, 32, 48, 64, 256];
    let mut frames = Vec::with_capacity(sizes.len());

    for sz in sizes {
        let rgba = img
            .resize_exact(sz, sz, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        frames.push(IcoFrame::as_png(
            rgba.as_raw(),
            sz,
            sz,
            image::ExtendedColorType::Rgba8,
        )?);
    }

    let file = std::fs::File::create(ico_path)?;
    IcoEncoder::new(file).encode_images(&frames)?;
    Ok(())
}
