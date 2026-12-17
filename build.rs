fn main() {
    #[cfg(target_os = "windows")]
    {
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let ico_path = std::path::Path::new(&out_dir).join("monokai_knight.ico");

        let ico_bytes = generate_knight_ico();
        std::fs::write(&ico_path, ico_bytes).expect("Не удалось записать .ico файл");

        let mut res = winres::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.compile().expect("Не удалось скомпилировать ресурсы Windows");
    }
}

#[cfg(target_os = "windows")]
fn generate_knight_ico() -> Vec<u8> {
    let size = 64_usize;
    let sprite: [&str; 32] = [
        "................................",
        "................................",
        "...........###..................",
        "..........#####.................",
        ".........########...............",
        "........###########.............",
        ".......#############............",
        "......###############...........",
        ".....#################..........",
        "....######.############.........",
        "...####################.........",
        "..######################........",
        "..######################........",
        ".########################.......",
        ".########################.......",
        ".##########..############.......",
        "..########....###########.......",
        "...######.....###########.......",
        "..............###########.......",
        ".............############.......",
        "............#############.......",
        "...........##############.......",
        "..........###############.......",
        ".........################.......",
        "........##################......",
        ".......####################.....",
        "......######################....",
        ".....########################...",
        "....##########################..",
        "....##########################..",
        "................................",
        "................................",
    ];

    let is_knight = |x: f32, y: f32| -> bool {
        let sx = (x * 0.5).floor() as i32;
        let sy = (y * 0.5).floor() as i32;
        if !(0..32).contains(&sx) || !(0..32).contains(&sy) {
            return false;
        }
        sprite[sy as usize].as_bytes()[sx as usize] == b'#'
    };

    // В формате BMP/ICO строки идут снизу вверх, а цвет хранится как BGRA
    let mut bgra = vec![0_u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mut bg_hits = 0.0_f32;
            let mut knight_hits = 0.0_f32;
            let mut border_hits = 0.0_f32;

            for sub_y in [0.25_f32, 0.75] {
                for sub_x in [0.25_f32, 0.75] {
                    let fx = x as f32 + sub_x;
                    let fy = y as f32 + sub_y;

                    let cx = (fx - 32.0).abs() - 20.0;
                    let cy = (fy - 32.0).abs() - 20.0;
                    let outside =
                        (cx.max(0.0).powi(2) + cy.max(0.0).powi(2)).sqrt() + cx.min(0.0).max(cy.min(0.0));
                    let dist = outside - 10.0;

                    if dist <= 0.0 {
                        bg_hits += 0.25;
                        if dist >= -2.4 {
                            border_hits += 0.25;
                        }
                        if is_knight(fx, fy) {
                            knight_hits += 0.25;
                        }
                    }
                }
            }

            let bmp_y = size - 1 - y;
            let idx = (bmp_y * size + x) * 4;
            if bg_hits == 0.0 {
                continue;
            }

            let mut r = 39.0_f32;
            let mut g = 40.0_f32;
            let mut b = 34.0_f32;

            if border_hits > 0.0 {
                let t = (x + y) as f32 / (2.0 * size as f32);
                r = r * (1.0 - border_hits) + (174.0 * (1.0 - t) + 166.0 * t) * border_hits;
                g = g * (1.0 - border_hits) + (129.0 * (1.0 - t) + 226.0 * t) * border_hits;
                b = b * (1.0 - border_hits) + (255.0 * (1.0 - t) + 46.0 * t) * border_hits;
            }

            if knight_hits > 0.0 {
                let t = (x as f32 * 0.4 + y as f32 * 0.6) / size as f32;
                r = r * (1.0 - knight_hits) + (249.0 * (1.0 - t) + 230.0 * t) * knight_hits;
                g = g * (1.0 - knight_hits) + (38.0 * (1.0 - t) + 219.0 * t) * knight_hits;
                b = b * (1.0 - knight_hits) + (114.0 * (1.0 - t) + 116.0 * t) * knight_hits;
            }

            bgra[idx] = b.round() as u8;
            bgra[idx + 1] = g.round() as u8;
            bgra[idx + 2] = r.round() as u8;
            bgra[idx + 3] = (bg_hits * 255.0).round() as u8;
        }
    }

    let and_mask_size = (size / 8) * size; // 8 байт на строку * 64 строки = 512 байт
    let dib_size = 40 + bgra.len() + and_mask_size;
    let mut ico = Vec::with_capacity(22 + dib_size);

    // ICONDIR (6 байт)
    ico.extend_from_slice(&0_u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1_u16.to_le_bytes()); // type = 1 (icon)
    ico.extend_from_slice(&1_u16.to_le_bytes()); // count = 1

    // ICONDIRENTRY (16 байт)
    ico.push(size as u8); // width
    ico.push(size as u8); // height
    ico.push(0); // color count
    ico.push(0); // reserved
    ico.extend_from_slice(&1_u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32_u16.to_le_bytes()); // bit count (32-bit BGRA)
    ico.extend_from_slice(&(dib_size as u32).to_le_bytes()); // bytes in resource
    ico.extend_from_slice(&22_u32.to_le_bytes()); // offset (6 + 16)

    // BITMAPINFOHEADER (40 байт)
    ico.extend_from_slice(&40_u32.to_le_bytes()); // header size
    ico.extend_from_slice(&(size as i32).to_le_bytes()); // width
    ico.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // height * 2 (XOR + AND)
    ico.extend_from_slice(&1_u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32_u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&0_u32.to_le_bytes()); // compression (BI_RGB)
    ico.extend_from_slice(&((bgra.len() + and_mask_size) as u32).to_le_bytes()); // image size
    ico.extend_from_slice(&[0_u8; 16]); // ppm & colors

    // Пиксели и маска прозрачности
    ico.extend_from_slice(&bgra);
    ico.extend(std::iter::repeat_n(0_u8, and_mask_size));
    ico
}
