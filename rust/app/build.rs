fn main() {
    println!("cargo:rerun-if-changed=../../reference/original/mn_door/icon/door_manager.png");

    #[cfg(windows)]
    {
        use std::path::PathBuf;
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
        let png_path = PathBuf::from("../../reference/original/mn_door/icon/door_manager.png");
        let ico_path = out_dir.join("mn_door.ico");

        if let Ok(img) = image::open(&png_path) {
            let resized = img.resize_exact(64, 64, image::imageops::FilterType::Lanczos3);
            if let Err(e) = resized.save_with_format(&ico_path, image::ImageFormat::Ico) {
                println!("cargo:warning=Could not generate ICO: {e}");
            }
        }

        let mut res = winres::WindowsResource::new();
        if ico_path.exists() {
            res.set_icon(ico_path.to_str().unwrap_or(""));
        }
        res.set("ProductName", "MN_Door - Hệ Cửa Composite & Preview CAD");
        res.set(
            "FileDescription",
            "MN_Door - Thiết kế cánh cửa Composite & xuất CNC DXF / 3D OBJ",
        );
        res.set("CompanyName", "Mộc Nguyên Class");
        res.set("FileVersion", "0.1.0");
        res.set("ProductVersion", "0.1.0");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres compile failed: {e}");
        }
    }
}
