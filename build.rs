// A multi-resolution application mark. ICO / 32-bit DIB, generated at build time.
use std::{fs, path::PathBuf};
fn mark(x: f32, y: f32) -> [u8; 4] {
    let corner = (x - 32.0).abs() - 18.0;
    let side = (y - 32.0).abs() - 18.0;
    if corner.max(0.0).hypot(side.max(0.0)) > 14.0 {
        return [0; 4];
    }
    for (i, (l, r)) in [(24., 50.), (14., 40.), (25., 46.)].into_iter().enumerate() {
        let dy = y - 18. - 14. * i as f32;
        if dy.hypot(x - x.clamp(l, r)) <= 4.0 {
            return if i == 1 {
                [230, 255, 248, 255]
            } else {
                [90, 224, 186, 255]
            };
        }
    }
    [16, 44, 46, 255]
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let sizes = [16u32, 24, 32, 48, 64, 128];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut bodies = Vec::new();
    for n in sizes {
        let mut data = Vec::new();
        for v in [40, n, n * 2, 0x200001, 0, n * n * 4, 0, 0, 0, 0] {
            data.extend(v.to_le_bytes());
        }
        for y in (0..n).rev() {
            for x in 0..n {
                let mut c = [0u32; 4];
                for yy in 0..4 {
                    for xx in 0..4 {
                        let k = 16.0 / n as f32;
                        let color = mark(
                            (x as f32 * 4. + xx as f32 + 0.5) * k,
                            (y as f32 * 4. + yy as f32 + 0.5) * k,
                        );
                        for i in 0..4 {
                            c[i] += color[i] as u32
                        }
                    }
                }
                data.extend([2, 1, 0, 3].map(|i| (c[i] / 16) as u8));
            }
        }
        data.resize(data.len() + (n.div_ceil(32) * 4 * n) as usize, 0);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((data.len() as u32).to_le_bytes());
        ico.extend((6 + 16 * sizes.len() as u32 + bodies.len() as u32).to_le_bytes());
        bodies.extend(data);
    }
    ico.extend(bodies);
    let path = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("timeline.ico");
    fs::write(&path, ico).unwrap();
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("FileDescription", "Codex Timeline")
        .set("ProductName", "Codex Timeline")
        .compile()
        .unwrap();
}
