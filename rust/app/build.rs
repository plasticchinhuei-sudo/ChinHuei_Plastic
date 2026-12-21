use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/chinhuei_logo.png");
    println!("cargo:rerun-if-changed=assets/qr-svg.js");
    println!("cargo:rerun-if-changed=../../VERSION");

    let app_version = fs::read_to_string("../../VERSION")
        .ok()
        .map(|s| s.trim_start_matches('\u{feff}').trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    println!("cargo:rustc-env=CHINHUEI_APP_VERSION={app_version}");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    write_obf_secrets(&out_dir, &app_version);

    #[cfg(windows)]
    {
        let png_path = PathBuf::from("assets/chinhuei_logo.png");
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
        res.set("ProductName", "CHIN HUEI Door Studio");
        res.set(
            "FileDescription",
            "CHIN HUEI Door Studio — Thiết kế cánh cửa & xuất CNC",
        );
        res.set(
            "CompanyName",
            "Chin Huei Plastic Industrial Joint-Stock Company",
        );
        res.set("FileVersion", &app_version);
        res.set("ProductVersion", &app_version);
        match res.compile() {
            Ok(()) => {
                // On x86_64-pc-windows-gnu, GNU ld drops resource.o from libresource.a
                // because no Rust symbol references .rsrc; link resource.o directly.
                let res_obj = out_dir.join("resource.o");
                if res_obj.exists() {
                    println!(
                        "cargo:rustc-link-arg-bin=ChinHuei_Door_Studio={}",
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

fn write_obf_secrets(out_dir: &std::path::Path, app_version: &str) {
    let seed = sha256_bytes(format!("CH_APP_OBF_V1|{app_version}|door_studio").as_bytes());
    let api_base = "https://chinhuei-api.chinhuei-cloudflare-api.workers.dev";
    let hwid_prefix = "CHINHUEI_HWID|";
    let qr_js = fs::read_to_string("assets/qr-svg.js").expect("read assets/qr-svg.js");

    let api_enc = xor_stream(api_base.as_bytes(), &seed, 0x11);
    let hwid_enc = xor_stream(hwid_prefix.as_bytes(), &seed, 0x22);
    let qr_enc = xor_stream(qr_js.as_bytes(), &seed, 0x33);

    let mut code = String::new();
    let _ = writeln!(code, "const OBF_SEED: [u8; 32] = {seed:?};");
    let _ = writeln!(code, "const API_BASE_ENC: &[u8] = &{api_enc:?};");
    let _ = writeln!(code, "const HWID_PREFIX_ENC: &[u8] = &{hwid_enc:?};");
    let _ = writeln!(code, "const QR_SVG_JS_ENC: &[u8] = &{qr_enc:?};");
    code.push_str(
        r#"
use std::sync::OnceLock;

fn sha256_raw(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]);
        }
        for i in 16..64 {
            let s0 = w[i-15].rotate_right(7) ^ w[i-15].rotate_right(18) ^ (w[i-15] >> 3);
            let s1 = w[i-2].rotate_right(17) ^ w[i-2].rotate_right(19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e; e = d.wrapping_add(t1);
            d = c; c = b; b = a; a = t1.wrapping_add(t2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for (idx, v) in vals.into_iter().enumerate() {
            h[idx] = h[idx].wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.into_iter().enumerate() {
        out[i*4..(i+1)*4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn decode_obf(enc: &[u8], tag: u8) -> String {
    let mut out = Vec::with_capacity(enc.len());
    let mut counter: u32 = 0;
    let mut offset = 0usize;
    let mut block_in = [0u8; 37];
    block_in[..32].copy_from_slice(&OBF_SEED);
    block_in[32] = tag;
    while offset < enc.len() {
        block_in[33..37].copy_from_slice(&counter.to_le_bytes());
        let ks = sha256_raw(&block_in);
        let take = (enc.len() - offset).min(32);
        for i in 0..take {
            out.push(enc[offset + i] ^ ks[i]);
        }
        offset += take;
        counter = counter.wrapping_add(1);
    }
    String::from_utf8(out).unwrap_or_default()
}

pub fn api_base() -> &'static str {
    static VAL: OnceLock<String> = OnceLock::new();
    VAL.get_or_init(|| decode_obf(API_BASE_ENC, 0x11))
}

pub fn hwid_seed_prefix() -> &'static str {
    static VAL: OnceLock<String> = OnceLock::new();
    VAL.get_or_init(|| decode_obf(HWID_PREFIX_ENC, 0x22))
}

pub fn qr_svg_js() -> &'static str {
    static VAL: OnceLock<String> = OnceLock::new();
    VAL.get_or_init(|| decode_obf(QR_SVG_JS_ENC, 0x33))
}
"#,
    );

    fs::write(out_dir.join("obf_secrets.rs"), code).expect("write obf_secrets.rs");
}

fn xor_stream(data: &[u8], seed: &[u8; 32], tag: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter: u32 = 0;
    let mut offset = 0usize;
    let mut block_in = [0u8; 37];
    block_in[..32].copy_from_slice(seed);
    block_in[32] = tag;
    while offset < data.len() {
        block_in[33..37].copy_from_slice(&counter.to_le_bytes());
        let ks = sha256_bytes(&block_in);
        let take = (data.len() - offset).min(32);
        for i in 0..take {
            out.push(data[offset + i] ^ ks[i]);
        }
        offset += take;
        counter = counter.wrapping_add(1);
    }
    out
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for (idx, v) in vals.into_iter().enumerate() {
            h[idx] = h[idx].wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.into_iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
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
