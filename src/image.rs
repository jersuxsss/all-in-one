use ab_glyph::{FontArc, PxScale};
use image::{Rgba, RgbaImage, imageops::FilterType};
use imageproc::drawing::{draw_line_segment_mut, draw_text_mut, text_size};
use rand::RngExt;
use std::io::Cursor;
use std::sync::OnceLock;

pub const PINK: [u8; 3] = [252, 38, 115];
pub const VIOLET: [u8; 3] = [138, 79, 232];
pub const BLUE: [u8; 3] = [77, 108, 240];
pub const AMBER: [u8; 3] = [255, 178, 30];
pub const GREEN: [u8; 3] = [79, 174, 77];
pub const RED: [u8; 3] = [255, 106, 77];
pub const MUTED: [u8; 3] = [168, 170, 190];
pub const WHITE: [u8; 3] = [255, 255, 255];

fn font_regular() -> &'static FontArc {
    static FONT: OnceLock<FontArc> = OnceLock::new();
    FONT.get_or_init(|| {
        FontArc::try_from_slice(include_bytes!("../assets/fonts/NotoSans-Regular.ttf"))
            .expect("NotoSans-Regular.ttf")
    })
}

fn font_bold() -> &'static FontArc {
    static FONT: OnceLock<FontArc> = OnceLock::new();
    FONT.get_or_init(|| {
        FontArc::try_from_slice(include_bytes!("../assets/fonts/NotoSans-Bold.ttf"))
            .expect("NotoSans-Bold.ttf")
    })
}

fn font(bold: bool) -> &'static FontArc {
    if bold { font_bold() } else { font_regular() }
}

fn rgba(c: [u8; 3], a: u8) -> Rgba<u8> {
    Rgba([c[0], c[1], c[2], a])
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn lerp_color(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        lerp(a[0] as f32, b[0] as f32, t).round() as u8,
        lerp(a[1] as f32, b[1] as f32, t).round() as u8,
        lerp(a[2] as f32, b[2] as f32, t).round() as u8,
    ]
}

fn blend(img: &mut RgbaImage, x: i32, y: i32, color: [u8; 3], alpha: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let dst = img.get_pixel_mut(x as u32, y as u32);
    let da = dst[3] as f32 / 255.0;
    let out_a = a + da * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        let src_c = color[i] as f32;
        let dst_c = dst[i] as f32;
        let out = (src_c * a + dst_c * da * (1.0 - a)) / out_a;
        dst[i] = out.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn gradient(w: u32, h: u32, c1: [u8; 3], c2: [u8; 3], diagonal: bool) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let t = if diagonal {
                (x as f32 / w as f32 + y as f32 / h as f32) / 2.0
            } else {
                y as f32 / h as f32
            };
            let c = lerp_color(c1, c2, t);
            img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
        }
    }
    img
}

fn glow(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: [u8; 3], strength: f32) {
    let x0 = (cx - radius).floor() as i32;
    let x1 = (cx + radius).ceil() as i32;
    let y0 = (cy - radius).floor() as i32;
    let y1 = (cy + radius).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            if d < radius {
                let t = 1.0 - d / radius;
                blend(img, x, y, color, strength * t * t);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rounded_rect(
    img: &mut RgbaImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: [u8; 3],
    alpha: f32,
) {
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let hw = w / 2.0;
    let hh = h / 2.0;
    let r = radius.min(hw).min(hh);
    let x0 = (x - 1.0).floor() as i32;
    let x1 = (x + w + 1.0).ceil() as i32;
    let y0 = (y - 1.0).floor() as i32;
    let y1 = (y + h + 1.0).ceil() as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let qx = (px as f32 - cx).abs() - (hw - r);
            let qy = (py as f32 - cy).abs() - (hh - r);
            let ax = qx.max(0.0);
            let ay = qy.max(0.0);
            let d = (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r;
            let a = (0.5 - d).clamp(0.0, 1.0) * alpha;
            if a > 0.0 {
                blend(img, px, py, color, a);
            }
        }
    }
}

fn circle(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: [u8; 3], alpha: f32) {
    let x0 = (cx - radius - 1.0).floor() as i32;
    let x1 = (cx + radius + 1.0).ceil() as i32;
    let y0 = (cy - radius - 1.0).floor() as i32;
    let y1 = (cy + radius + 1.0).ceil() as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = px as f32 - cx;
            let dy = py as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt() - radius;
            let a = (0.5 - d).clamp(0.0, 1.0) * alpha;
            if a > 0.0 {
                blend(img, px, py, color, a);
            }
        }
    }
}

fn ring(
    img: &mut RgbaImage,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    color: [u8; 3],
    alpha: f32,
) {
    let outer = radius + thickness / 2.0;
    let inner = radius - thickness / 2.0;
    let x0 = (cx - outer - 1.0).floor() as i32;
    let x1 = (cx + outer + 1.0).ceil() as i32;
    let y0 = (cy - outer - 1.0).floor() as i32;
    let y1 = (cy + outer + 1.0).ceil() as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = px as f32 - cx;
            let dy = py as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let a = ((outer - d).min(d - inner) + 0.5).clamp(0.0, 1.0) * alpha;
            if a > 0.0 {
                blend(img, px, py, color, a);
            }
        }
    }
}

fn heart(img: &mut RgbaImage, cx: f32, cy: f32, size: f32, color: [u8; 3], alpha: f32) {
    let r = size * 0.55;
    let lobe_y = cy - size * 0.25;
    let left_x = cx - size * 0.52;
    let right_x = cx + size * 0.52;
    let top_y = cy - size * 0.15;
    let tip_y = cy + size * 1.05;
    let half_w = size * 1.02;
    let x0 = (cx - size * 1.3).floor() as i32;
    let x1 = (cx + size * 1.3).ceil() as i32;
    let y0 = (cy - size * 1.1).floor() as i32;
    let y1 = (cy + size * 1.2).ceil() as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let mut hits = 0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let fx = px as f32 + ox;
                let fy = py as f32 + oy;
                let in_left = (fx - left_x).powi(2) + (fy - lobe_y).powi(2) <= r * r;
                let in_right = (fx - right_x).powi(2) + (fy - lobe_y).powi(2) <= r * r;
                let in_tri = if fy >= top_y && fy <= tip_y {
                    let t = (fy - top_y) / (tip_y - top_y);
                    let w = half_w * (1.0 - t);
                    (fx - cx).abs() <= w
                } else {
                    false
                };
                if in_left || in_right || in_tri {
                    hits += 1;
                }
            }
            if hits > 0 {
                blend(img, px, py, color, alpha * hits as f32 / 4.0);
            }
        }
    }
}

fn sparkle(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: [u8; 3], alpha: f32) {
    let x0 = (cx - radius - 1.0).floor() as i32;
    let x1 = (cx + radius + 1.0).ceil() as i32;
    let y0 = (cy - radius - 1.0).floor() as i32;
    let y1 = (cy + radius + 1.0).ceil() as i32;
    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = (px as f32 - cx).abs() / radius;
            let dy = (py as f32 - cy).abs() / radius;
            let v = dx.sqrt() + dy.sqrt();
            let a = ((1.0 - v) * 9.0).clamp(0.0, 1.0) * alpha;
            if a > 0.0 {
                blend(img, px, py, color, a);
            }
        }
    }
}

fn clean_text(text: &str) -> String {
    text.chars()
        .filter(|c| {
            let cp = *c as u32;
            !(cp >= 0x1F000
                || (0x2600..=0x27BF).contains(&cp)
                || cp == 0xFE0F
                || cp == 0x200D
                || (0x1F1E6..=0x1F1FF).contains(&cp))
        })
        .collect()
}

fn text_width(text: &str, size: f32, bold: bool) -> u32 {
    let cleaned = clean_text(text);
    text_size(PxScale::from(size), font(bold), &cleaned).0
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    size: f32,
    bold: bool,
    color: [u8; 3],
    alpha: f32,
    text: &str,
) {
    let cleaned = clean_text(text);
    if cleaned.is_empty() || alpha <= 0.0 {
        return;
    }
    let c = rgba(color, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8);
    draw_text_mut(img, c, x, y, PxScale::from(size), font(bold), &cleaned);
}

#[allow(clippy::too_many_arguments)]
fn draw_text_centered(
    img: &mut RgbaImage,
    cx: i32,
    y: i32,
    size: f32,
    bold: bool,
    color: [u8; 3],
    alpha: f32,
    text: &str,
) {
    let w = text_width(text, size, bold) as i32;
    draw_text(img, cx - w / 2, y, size, bold, color, alpha, text);
}

#[allow(clippy::too_many_arguments)]
fn draw_text_right(
    img: &mut RgbaImage,
    right: i32,
    y: i32,
    size: f32,
    bold: bool,
    color: [u8; 3],
    alpha: f32,
    text: &str,
) {
    let w = text_width(text, size, bold) as i32;
    draw_text(img, right - w, y, size, bold, color, alpha, text);
}

fn wrap_text(text: &str, size: f32, bold: bool, max_width: u32, max_lines: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut consumed = 0usize;
    for (idx, word) in words.iter().enumerate() {
        let candidate = if current.is_empty() {
            (*word).to_string()
        } else {
            format!("{current} {word}")
        };
        if text_width(&candidate, size, bold) <= max_width || current.is_empty() {
            current = candidate;
            consumed = idx + 1;
        } else {
            lines.push(current);
            current = (*word).to_string();
            consumed = idx + 1;
            if lines.len() >= max_lines {
                break;
            }
        }
    }
    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    if consumed < words.len()
        && let Some(last) = lines.last_mut()
    {
        while text_width(&format!("{last}…"), size, bold) > max_width && last.chars().count() > 1
        {
            last.pop();
        }
        last.push('…');
    }
    lines
}

#[allow(clippy::too_many_arguments)]
fn draw_wrapped(
    img: &mut RgbaImage,
    x: i32,
    y: i32,
    size: f32,
    bold: bool,
    color: [u8; 3],
    alpha: f32,
    text: &str,
    max_width: u32,
    max_lines: usize,
    line_gap: f32,
) -> i32 {
    let lines = wrap_text(text, size, bold, max_width, max_lines);
    let mut cursor_y = y;
    for line in lines {
        draw_text(img, x, cursor_y, size, bold, color, alpha, &line);
        cursor_y += (size * line_gap) as i32;
    }
    cursor_y
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(ch) = word.chars().next() {
            out.extend(ch.to_uppercase());
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

fn to_png(img: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut cursor = Cursor::new(&mut bytes);
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut cursor, image::ImageFormat::Png)
        .expect("png encode");
    bytes
}

/// Draws the All In One mark: a bold A with a four-point spark.
pub fn draw_mark(img: &mut RgbaImage, cx: f32, cy: f32, size: f32, color: [u8; 3], alpha: f32) {
    let font_size = size * 0.92;
    let w = text_width("A", font_size, true) as f32;
    let h = text_size(PxScale::from(font_size), font_bold(), "A").1 as f32;
    draw_text(
        img,
        (cx - w / 2.0) as i32,
        (cy - h / 2.0) as i32,
        font_size,
        true,
        color,
        alpha,
        "A",
    );
    sparkle(
        img,
        cx + size * 0.34,
        cy - size * 0.30,
        size * 0.20,
        color,
        alpha,
    );
    circle(
        img,
        cx + size * 0.36,
        cy + size * 0.28,
        size * 0.055,
        color,
        alpha,
    );
}

pub fn render_logo() -> RgbaImage {
    let size = 1024u32;
    let mut img = RgbaImage::new(size, size);
    let radius = 224.0f32;
    let c1 = [255, 74, 140];
    let c2 = [124, 70, 232];
    for y in 0..size {
        for x in 0..size {
            let t = (x as f32 / size as f32 * 0.55 + y as f32 / size as f32 * 0.45).clamp(0.0, 1.0);
            let c = lerp_color(c1, c2, t);
            let cx = size as f32 / 2.0;
            let cy = size as f32 / 2.0;
            let hw = size as f32 / 2.0;
            let hh = size as f32 / 2.0;
            let qx = (x as f32 - cx).abs() - (hw - radius);
            let qy = (y as f32 - cy).abs() - (hh - radius);
            let ax = qx.max(0.0);
            let ay = qy.max(0.0);
            let d = (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - radius;
            let a = (0.5 - d).clamp(0.0, 1.0);
            if a > 0.0 {
                img.put_pixel(x, y, Rgba([c[0], c[1], c[2], (a * 255.0).round() as u8]));
            }
        }
    }
    glow(&mut img, 270.0, 220.0, 420.0, [255, 255, 255], 0.22);
    glow(&mut img, 800.0, 850.0, 460.0, [60, 20, 120], 0.35);
    ring(&mut img, 512.0, 512.0, 372.0, 10.0, [255, 255, 255], 0.16);
    ring(&mut img, 512.0, 512.0, 430.0, 4.0, [255, 255, 255], 0.10);
    // soft shadow behind the mark
    let shadow = RgbaImage::new(1, 1);
    let _ = shadow;
    draw_mark(&mut img, 500.0, 520.0, 560.0, [40, 10, 70], 0.28);
    draw_mark(&mut img, 492.0, 506.0, 560.0, [255, 255, 255], 1.0);
    img
}

pub fn render_logo_png() -> Vec<u8> {
    to_png(&render_logo())
}

pub struct ProfileCardData {
    pub name: String,
    pub username: String,
    pub bio: String,
    pub roles: Vec<String>,
    pub joined: String,
    pub presence: String,
    pub badges: Vec<String>,
    pub trivia_best: i64,
    pub trivia_streak: i64,
    pub rps_wins: i64,
    pub rps_losses: i64,
    pub rps_ties: i64,
    pub notes: usize,
    pub todos_open: usize,
    pub is_bot: bool,
}

pub fn render_profile_card(data: &ProfileCardData) -> Vec<u8> {
    let w = 1200u32;
    let h = 680u32;
    let mut img = gradient(w, h, [20, 17, 34], [36, 24, 62], true);
    glow(&mut img, 1100.0, 40.0, 420.0, PINK, 0.28);
    glow(&mut img, 80.0, 660.0, 420.0, VIOLET, 0.30);
    glow(&mut img, 620.0, 340.0, 520.0, [60, 40, 120], 0.18);

    // top brand row
    draw_mark(&mut img, 76.0, 66.0, 54.0, WHITE, 0.95);
    draw_text(&mut img, 116, 44, 26.0, true, WHITE, 0.92, "ALL IN ONE");
    draw_text_right(&mut img, 1140, 46, 22.0, false, MUTED, 0.85, "PROFILE CARD");

    // avatar circle
    let avatar_cx = 150.0f32;
    let avatar_cy = 250.0f32;
    circle(
        &mut img,
        avatar_cx + 4.0,
        avatar_cy + 8.0,
        96.0,
        [0, 0, 0],
        0.35,
    );
    circle(&mut img, avatar_cx, avatar_cy, 96.0, PINK, 1.0);
    circle(&mut img, avatar_cx, avatar_cy, 86.0, [28, 22, 48], 1.0);
    let ini = initials(&data.name);
    let ini_size = if ini.chars().count() > 1 { 68.0 } else { 86.0 };
    let ini_w = text_width(&ini, ini_size, true) as f32;
    let ini_h = text_size(PxScale::from(ini_size), font_bold(), &ini).1 as f32;
    draw_text(
        &mut img,
        (avatar_cx - ini_w / 2.0) as i32,
        (avatar_cy - ini_h / 2.0) as i32,
        ini_size,
        true,
        WHITE,
        1.0,
        &ini,
    );
    // presence dot
    let dot_color = match data.presence.as_str() {
        "online" => GREEN,
        "idle" => AMBER,
        "dnd" => RED,
        _ => [120, 124, 140],
    };
    circle(
        &mut img,
        avatar_cx + 68.0,
        avatar_cy + 68.0,
        20.0,
        [28, 22, 48],
        1.0,
    );
    circle(
        &mut img,
        avatar_cx + 68.0,
        avatar_cy + 68.0,
        14.0,
        dot_color,
        1.0,
    );

    // name and handle
    let name = if data.name.chars().count() > 26 {
        format!("{}…", data.name.chars().take(25).collect::<String>())
    } else {
        data.name.clone()
    };
    draw_text(&mut img, 280, 168, 58.0, true, WHITE, 1.0, &name);
    draw_text(
        &mut img,
        282,
        244,
        28.0,
        false,
        MUTED,
        0.95,
        &format!("@{}", data.username),
    );

    // badges
    let mut badge_x = 282i32;
    let badge_y = 296i32;
    for badge in data.badges.iter().take(4) {
        let label = badge.as_str();
        let tw = text_width(label, 19.0, true) as i32;
        let bw = tw + 28;
        if badge_x + bw > 1140 {
            break;
        }
        rounded_rect(
            &mut img,
            badge_x as f32,
            badge_y as f32,
            bw as f32,
            36.0,
            18.0,
            [255, 255, 255],
            0.12,
        );
        draw_text(
            &mut img,
            badge_x + 14,
            badge_y + 6,
            19.0,
            true,
            WHITE,
            0.92,
            label,
        );
        badge_x += bw + 10;
    }
    if data.is_bot {
        let label = "BOT";
        let tw = text_width(label, 19.0, true) as i32;
        let bw = tw + 28;
        if badge_x + bw <= 1140 {
            rounded_rect(
                &mut img,
                badge_x as f32,
                badge_y as f32,
                bw as f32,
                36.0,
                18.0,
                PINK,
                0.9,
            );
            draw_text(
                &mut img,
                badge_x + 14,
                badge_y + 6,
                19.0,
                true,
                WHITE,
                1.0,
                label,
            );
        }
    }

    // bio
    let bio = if data.bio.trim().is_empty() {
        "No bio set.".to_string()
    } else {
        data.bio.replace('\n', " ")
    };
    draw_wrapped(
        &mut img,
        282,
        356,
        23.0,
        false,
        [220, 222, 238],
        0.92,
        &bio,
        840,
        2,
        1.35,
    );

    // roles + joined line
    let mut meta_y = 462i32;
    if !data.roles.is_empty() {
        let roles = data.roles.join("  ·  ");
        let roles = if roles.chars().count() > 64 {
            format!("{}…", roles.chars().take(63).collect::<String>())
        } else {
            roles
        };
        draw_text(
            &mut img,
            282,
            meta_y,
            21.0,
            false,
            MUTED,
            0.95,
            &format!("Roles: {roles}"),
        );
        meta_y += 34;
    }
    draw_text(
        &mut img,
        282,
        meta_y,
        21.0,
        false,
        MUTED,
        0.95,
        &format!("Joined {}  ·  {}", data.joined, data.presence),
    );

    // stats tiles
    let tiles = [
        ("TRIVIA BEST", format!("{}", data.trivia_best), "best score"),
        ("BEST STREAK", format!("{}", data.trivia_streak), "in a row"),
        (
            "RPS RECORD",
            format!("{}-{}-{}", data.rps_wins, data.rps_losses, data.rps_ties),
            "W-L-T",
        ),
        (
            "NOTES",
            format!("{}", data.notes),
            &format!("{} open todos", data.todos_open),
        ),
    ];
    let tile_w = 204.0f32;
    let tile_h = 100.0f32;
    let gap = 16.0f32;
    let start_x = 282.0f32;
    let tile_y = 534.0f32;
    for (i, (label, value, sub)) in tiles.iter().enumerate() {
        let x = start_x + i as f32 * (tile_w + gap);
        rounded_rect(
            &mut img,
            x,
            tile_y,
            tile_w,
            tile_h,
            20.0,
            [255, 255, 255],
            0.08,
        );
        rounded_rect(
            &mut img,
            x,
            tile_y,
            tile_w,
            4.0,
            2.0,
            [PINK[0], PINK[1], PINK[2]],
            0.9,
        );
        draw_text(
            &mut img,
            (x + 18.0) as i32,
            (tile_y + 14.0) as i32,
            15.0,
            true,
            MUTED,
            0.95,
            label,
        );
        draw_text(
            &mut img,
            (x + 18.0) as i32,
            (tile_y + 34.0) as i32,
            34.0,
            true,
            WHITE,
            1.0,
            value,
        );
        draw_text(
            &mut img,
            (x + 18.0) as i32,
            (tile_y + 74.0) as i32,
            15.0,
            false,
            MUTED,
            0.85,
            sub,
        );
    }

    // footer
    draw_text(
        &mut img,
        48,
        646,
        18.0,
        false,
        MUTED,
        0.75,
        "All In One · profile card",
    );
    draw_text_right(
        &mut img,
        1152,
        646,
        18.0,
        false,
        MUTED,
        0.75,
        "matador.chat",
    );
    to_png(&img)
}

pub fn render_qr(text: &str, label: &str) -> Vec<u8> {
    let w = 900u32;
    let h = 980u32;
    let mut img = gradient(w, h, [20, 17, 34], [36, 24, 62], true);
    glow(&mut img, 850.0, 80.0, 380.0, PINK, 0.26);
    glow(&mut img, 60.0, 900.0, 380.0, VIOLET, 0.28);

    draw_mark(&mut img, 76.0, 66.0, 54.0, WHITE, 0.95);
    draw_text(&mut img, 116, 44, 26.0, true, WHITE, 0.92, "ALL IN ONE");
    draw_text_right(&mut img, 850, 46, 22.0, false, MUTED, 0.85, "QR CODE");

    let card_x = 90.0f32;
    let card_y = 120.0f32;
    let card_size = 720.0f32;
    rounded_rect(
        &mut img,
        card_x + 6.0,
        card_y + 10.0,
        card_size,
        card_size,
        40.0,
        [0, 0, 0],
        0.35,
    );
    rounded_rect(
        &mut img, card_x, card_y, card_size, card_size, 40.0, WHITE, 1.0,
    );

    let code = match qrcode::QrCode::new(text.as_bytes()) {
        Ok(code) => code,
        Err(_) => return to_png(&img),
    };
    let modules = code.width();
    let quiet = 4usize;
    let total = modules + quiet * 2;
    let inner = 620.0f32;
    let cell = inner / total as f32;
    let origin_x = card_x + (card_size - inner) / 2.0;
    let origin_y = card_y + (card_size - inner) / 2.0;
    let colors = code.to_colors();
    for (i, color) in colors.iter().enumerate() {
        if *color == qrcode::Color::Dark {
            let mx = i % modules;
            let my = i / modules;
            let x = origin_x + (mx + quiet) as f32 * cell;
            let y = origin_y + (my + quiet) as f32 * cell;
            rounded_rect(
                &mut img,
                x,
                y,
                cell + 0.4,
                cell + 0.4,
                cell * 0.18,
                [18, 16, 28],
                1.0,
            );
        }
    }

    let label = if label.trim().is_empty() { text } else { label };
    let label = if label.chars().count() > 46 {
        format!("{}…", label.chars().take(45).collect::<String>())
    } else {
        label.to_string()
    };
    draw_text_centered(
        &mut img,
        (w / 2) as i32,
        862,
        30.0,
        true,
        WHITE,
        0.95,
        &label,
    );
    draw_text_centered(
        &mut img,
        (w / 2) as i32,
        908,
        20.0,
        false,
        MUTED,
        0.85,
        "Scan with your camera · All In One",
    );
    to_png(&img)
}

pub fn render_quote(quote: &str, author: &str) -> Vec<u8> {
    let w = 1200u32;
    let h = 630u32;
    let mut img = gradient(w, h, [24, 22, 54], [58, 32, 96], true);
    glow(&mut img, 1080.0, 60.0, 420.0, BLUE, 0.30);
    glow(&mut img, 100.0, 600.0, 420.0, PINK, 0.26);

    draw_mark(&mut img, 76.0, 66.0, 54.0, WHITE, 0.95);
    draw_text(&mut img, 116, 44, 26.0, true, WHITE, 0.92, "ALL IN ONE");
    draw_text_right(&mut img, 1140, 46, 22.0, false, MUTED, 0.85, "QUOTE");

    // big opening quote mark
    draw_text(&mut img, 86, 128, 150.0, true, WHITE, 0.16, "\u{201C}");

    let clean = quote.replace('\n', " ");
    let lines = wrap_text(&clean, 42.0, true, 1000, 5);
    let mut y = 220i32;
    for line in &lines {
        draw_text_centered(&mut img, (w / 2) as i32, y, 42.0, true, WHITE, 0.98, line);
        y += 62;
    }
    let author_line = format!("— {}", author);
    draw_text_centered(
        &mut img,
        (w / 2) as i32,
        y + 26,
        28.0,
        false,
        [255, 190, 220],
        0.95,
        &author_line,
    );

    draw_text(
        &mut img,
        48,
        590,
        18.0,
        false,
        MUTED,
        0.75,
        "All In One · quote card",
    );
    draw_text_right(
        &mut img,
        1152,
        590,
        18.0,
        false,
        MUTED,
        0.75,
        "matador.chat",
    );
    to_png(&img)
}

pub struct LeaderboardEntry {
    pub rank: usize,
    pub name: String,
    pub value: String,
    pub detail: String,
    pub fraction: f32,
}

pub fn render_leaderboard(title: &str, subtitle: &str, entries: &[LeaderboardEntry]) -> Vec<u8> {
    let row_h = 86u32;
    let header_h = 190u32;
    let footer_h = 70u32;
    let count = entries.len().max(1) as u32;
    let w = 1000u32;
    let h = header_h + count * row_h + footer_h;
    let mut img = gradient(w, h, [20, 17, 34], [36, 24, 62], true);
    glow(&mut img, 900.0, 40.0, 360.0, PINK, 0.26);
    glow(&mut img, 80.0, h as f32 - 40.0, 360.0, VIOLET, 0.28);

    draw_mark(&mut img, 76.0, 66.0, 54.0, WHITE, 0.95);
    draw_text(&mut img, 116, 44, 26.0, true, WHITE, 0.92, "ALL IN ONE");
    draw_text_right(&mut img, 940, 46, 22.0, false, MUTED, 0.85, "LEADERBOARD");

    draw_text(&mut img, 56, 108, 44.0, true, WHITE, 1.0, title);
    draw_text(&mut img, 58, 162, 21.0, false, MUTED, 0.9, subtitle);

    if entries.is_empty() {
        draw_text_centered(
            &mut img,
            (w / 2) as i32,
            (header_h + 20) as i32,
            26.0,
            false,
            MUTED,
            0.9,
            "No players yet — be the first!",
        );
    }
    for (i, entry) in entries.iter().enumerate() {
        let y = header_h + i as u32 * row_h;
        let x = 40.0f32;
        let rw = (w - 80) as f32;
        rounded_rect(
            &mut img,
            x,
            y as f32,
            rw,
            (row_h - 12) as f32,
            20.0,
            [255, 255, 255],
            0.07,
        );
        let medal = match entry.rank {
            1 => [255, 200, 70],
            2 => [200, 205, 220],
            3 => [215, 140, 80],
            _ => [120, 124, 150],
        };
        circle(&mut img, x + 44.0, y as f32 + 37.0, 24.0, medal, 0.95);
        let rank_text = entry.rank.to_string();
        let rw_text = text_width(&rank_text, 24.0, true) as f32;
        let rh_text = text_size(PxScale::from(24.0), font_bold(), &rank_text).1 as f32;
        draw_text(
            &mut img,
            (x + 44.0 - rw_text / 2.0) as i32,
            (y as f32 + 37.0 - rh_text / 2.0) as i32,
            24.0,
            true,
            [20, 17, 34],
            1.0,
            &rank_text,
        );
        let name = if entry.name.chars().count() > 26 {
            format!("{}…", entry.name.chars().take(25).collect::<String>())
        } else {
            entry.name.clone()
        };
        draw_text(
            &mut img,
            (x + 84.0) as i32,
            (y + 10) as i32,
            26.0,
            true,
            WHITE,
            0.98,
            &name,
        );
        draw_text(
            &mut img,
            (x + 84.0) as i32,
            (y + 44) as i32,
            18.0,
            false,
            MUTED,
            0.9,
            &entry.detail,
        );
        draw_text_right(
            &mut img,
            (x + rw - 24.0) as i32,
            (y + 12) as i32,
            26.0,
            true,
            [255, 190, 220],
            0.98,
            &entry.value,
        );
        // progress bar
        let bar_x = x + 84.0;
        let bar_y = y as f32 + 68.0;
        let bar_w = rw - 108.0 - 190.0;
        let bar_h = 6.0f32;
        rounded_rect(
            &mut img,
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            3.0,
            [255, 255, 255],
            0.12,
        );
        let fill = (entry.fraction.clamp(0.0, 1.0) * bar_w).max(6.0);
        rounded_rect(&mut img, bar_x, bar_y, fill, bar_h, 3.0, PINK, 0.95);
    }

    draw_text(
        &mut img,
        44,
        h as i32 - 44,
        18.0,
        false,
        MUTED,
        0.75,
        "All In One · leaderboard",
    );
    draw_text_right(
        &mut img,
        (w - 44) as i32,
        h as i32 - 44,
        18.0,
        false,
        MUTED,
        0.75,
        "matador.chat",
    );
    to_png(&img)
}

pub fn render_ship(first: &str, second: &str, score: u64, verdict: &str) -> Vec<u8> {
    let w = 1000u32;
    let h = 520u32;
    let mut img = gradient(w, h, [34, 16, 44], [70, 26, 86], true);
    glow(&mut img, 860.0, 60.0, 360.0, PINK, 0.34);
    glow(&mut img, 120.0, 480.0, 360.0, VIOLET, 0.30);

    draw_mark(&mut img, 76.0, 66.0, 54.0, WHITE, 0.95);
    draw_text(&mut img, 116, 44, 26.0, true, WHITE, 0.92, "ALL IN ONE");
    draw_text_right(
        &mut img,
        940,
        46,
        22.0,
        false,
        MUTED,
        0.85,
        "SHIP CALCULATOR",
    );

    let left = if first.chars().count() > 14 {
        format!("{}…", first.chars().take(13).collect::<String>())
    } else {
        first.to_string()
    };
    let right = if second.chars().count() > 14 {
        format!("{}…", second.chars().take(13).collect::<String>())
    } else {
        second.to_string()
    };

    // left avatar
    circle(&mut img, 250.0, 230.0, 86.0, PINK, 1.0);
    circle(&mut img, 250.0, 230.0, 76.0, [28, 22, 48], 1.0);
    let li = initials(first);
    let lw = text_width(&li, 64.0, true) as f32;
    let lh = text_size(PxScale::from(64.0), font_bold(), &li).1 as f32;
    draw_text(
        &mut img,
        (250.0 - lw / 2.0) as i32,
        (230.0 - lh / 2.0) as i32,
        64.0,
        true,
        WHITE,
        1.0,
        &li,
    );
    draw_text_centered(&mut img, 250, 334, 26.0, true, WHITE, 0.95, &left);

    // right avatar
    circle(&mut img, 750.0, 230.0, 86.0, VIOLET, 1.0);
    circle(&mut img, 750.0, 230.0, 76.0, [28, 22, 48], 1.0);
    let ri = initials(second);
    let rw = text_width(&ri, 64.0, true) as f32;
    let rh = text_size(PxScale::from(64.0), font_bold(), &ri).1 as f32;
    draw_text(
        &mut img,
        (750.0 - rw / 2.0) as i32,
        (230.0 - rh / 2.0) as i32,
        64.0,
        true,
        WHITE,
        1.0,
        &ri,
    );
    draw_text_centered(&mut img, 750, 334, 26.0, true, WHITE, 0.95, &right);

    // heart in the middle
    heart(&mut img, 500.0, 226.0, 46.0, [255, 120, 170], 0.98);

    // score
    draw_text_centered(
        &mut img,
        500,
        372,
        54.0,
        true,
        WHITE,
        1.0,
        &format!("{score}%"),
    );
    draw_text_centered(
        &mut img,
        500,
        438,
        26.0,
        false,
        [255, 210, 230],
        0.95,
        verdict,
    );

    // progress bar
    let bar_x = 180.0f32;
    let bar_y = 478.0f32;
    let bar_w = 640.0f32;
    rounded_rect(
        &mut img,
        bar_x,
        bar_y,
        bar_w,
        12.0,
        6.0,
        [255, 255, 255],
        0.14,
    );
    rounded_rect(
        &mut img,
        bar_x,
        bar_y,
        (bar_w * score as f32 / 100.0).max(12.0),
        12.0,
        6.0,
        PINK,
        0.98,
    );
    to_png(&img)
}

pub fn render_color(hex: &str, rgb: &str, hsl: &str, lum: f64, white: f64, black: f64) -> Vec<u8> {
    let w = 1000u32;
    let h = 520u32;
    let mut img = gradient(w, h, [20, 17, 34], [36, 24, 62], true);
    glow(&mut img, 900.0, 60.0, 340.0, PINK, 0.22);
    glow(&mut img, 80.0, 480.0, 340.0, VIOLET, 0.24);

    draw_mark(&mut img, 76.0, 66.0, 54.0, WHITE, 0.95);
    draw_text(&mut img, 116, 44, 26.0, true, WHITE, 0.92, "ALL IN ONE");
    draw_text_right(&mut img, 940, 46, 22.0, false, MUTED, 0.85, "COLOR SWATCH");

    let (r, g, b) = parse_hex(hex).unwrap_or((252, 38, 115));
    let swatch_x = 60.0f32;
    let swatch_y = 120.0f32;
    let swatch_w = 340.0f32;
    let swatch_h = 340.0f32;
    rounded_rect(
        &mut img,
        swatch_x + 6.0,
        swatch_y + 10.0,
        swatch_w,
        swatch_h,
        36.0,
        [0, 0, 0],
        0.35,
    );
    rounded_rect(
        &mut img,
        swatch_x,
        swatch_y,
        swatch_w,
        swatch_h,
        36.0,
        [r, g, b],
        1.0,
    );
    // subtle highlight
    glow(
        &mut img,
        swatch_x + 90.0,
        swatch_y + 70.0,
        180.0,
        [255, 255, 255],
        0.16,
    );

    let tx = 460i32;
    draw_text(
        &mut img,
        tx,
        126,
        50.0,
        true,
        WHITE,
        1.0,
        &hex.to_uppercase(),
    );
    draw_text(&mut img, tx, 196, 24.0, false, MUTED, 0.95, rgb);
    draw_text(&mut img, tx, 234, 24.0, false, MUTED, 0.95, hsl);

    let rows = [
        ("Luminance", format!("{lum:.3}")),
        ("Contrast with white", format!("{white:.2}:1")),
        ("Contrast with black", format!("{black:.2}:1")),
    ];
    let mut y = 300i32;
    for (label, value) in rows {
        rounded_rect(
            &mut img,
            tx as f32,
            y as f32,
            480.0,
            52.0,
            16.0,
            [255, 255, 255],
            0.07,
        );
        draw_text(&mut img, tx + 18, y + 12, 21.0, false, MUTED, 0.95, label);
        draw_text_right(&mut img, tx + 462, y + 12, 21.0, true, WHITE, 0.98, &value);
        y += 62;
    }
    draw_text(
        &mut img,
        48,
        492,
        18.0,
        false,
        MUTED,
        0.75,
        "All In One · color tools",
    );
    draw_text_right(&mut img, 952, 492, 18.0, false, MUTED, 0.75, "matador.chat");
    to_png(&img)
}

pub fn render_wanted(name: &str, handle: &str, reward: &str) -> Vec<u8> {
    let w = 900u32;
    let h = 1200u32;
    let gold = [236, 190, 92];
    let mut img = gradient(w, h, [30, 20, 14], [62, 40, 22], true);
    glow(&mut img, 450.0, 60.0, 420.0, gold, 0.22);
    glow(&mut img, 120.0, 1100.0, 380.0, [120, 70, 30], 0.25);

    // frame
    rounded_rect(&mut img, 40.0, 40.0, 820.0, 1120.0, 30.0, gold, 0.92);
    rounded_rect(&mut img, 52.0, 52.0, 796.0, 1096.0, 22.0, [28, 19, 13], 1.0);
    rounded_rect(
        &mut img,
        68.0,
        68.0,
        764.0,
        1064.0,
        16.0,
        [255, 255, 255],
        0.04,
    );

    draw_mark(&mut img, 96.0, 96.0, 44.0, gold, 0.9);
    draw_text(&mut img, 128, 80, 22.0, true, gold, 0.9, "ALL IN ONE");
    draw_text_right(&mut img, 804, 82, 20.0, false, MUTED, 0.8, "WANTED POSTER");

    draw_text_centered(&mut img, 450, 120, 148.0, true, gold, 1.0, "WANTED");
    sparkle(&mut img, 160.0, 170.0, 16.0, gold, 0.85);
    sparkle(&mut img, 742.0, 176.0, 14.0, gold, 0.8);

    let sub = "DEAD OR ALIVE";
    let sub_w = text_width(sub, 30.0, true) as i32;
    draw_text_centered(&mut img, 450, 300, 30.0, true, [245, 232, 208], 0.92, sub);
    rounded_rect(
        &mut img,
        120.0,
        318.0,
        (450.0 - sub_w as f32 / 2.0 - 140.0).max(20.0),
        2.0,
        1.0,
        gold,
        0.55,
    );
    rounded_rect(
        &mut img,
        450.0 + sub_w as f32 / 2.0 + 20.0,
        318.0,
        (450.0 - sub_w as f32 / 2.0 - 140.0).max(20.0),
        2.0,
        1.0,
        gold,
        0.55,
    );

    // portrait
    rounded_rect(&mut img, 240.0, 360.0, 420.0, 420.0, 26.0, gold, 0.9);
    rounded_rect(
        &mut img,
        250.0,
        370.0,
        400.0,
        400.0,
        18.0,
        [38, 26, 17],
        1.0,
    );
    glow(&mut img, 450.0, 560.0, 200.0, [120, 80, 40], 0.35);
    ring(&mut img, 450.0, 570.0, 132.0, 6.0, gold, 0.9);
    circle(&mut img, 450.0, 570.0, 124.0, [52, 35, 22], 1.0);
    let init = initials(name);
    let init_size = if init.chars().count() > 1 {
        112.0
    } else {
        140.0
    };
    let iw = text_width(&init, init_size, true) as f32;
    let ih = text_size(PxScale::from(init_size), font_bold(), &init).1 as f32;
    draw_text(
        &mut img,
        (450.0 - iw / 2.0) as i32,
        (570.0 - ih / 2.0) as i32,
        init_size,
        true,
        gold,
        1.0,
        &init,
    );

    let display = if name.chars().count() > 20 {
        format!("{}…", name.chars().take(19).collect::<String>())
    } else {
        name.to_string()
    };
    draw_text_centered(
        &mut img,
        450,
        812,
        62.0,
        true,
        [250, 240, 222],
        1.0,
        &display,
    );
    let handle_text = if handle.is_empty() {
        String::new()
    } else {
        format!("@{}", handle.trim_start_matches('@'))
    };
    draw_text_centered(&mut img, 450, 892, 28.0, false, MUTED, 0.95, &handle_text);

    rounded_rect(&mut img, 300.0, 952.0, 300.0, 2.0, 1.0, gold, 0.5);
    draw_text_centered(&mut img, 450, 972, 26.0, true, gold, 0.95, "REWARD");
    let reward_text = if reward.chars().count() > 22 {
        format!("{}…", reward.chars().take(21).collect::<String>())
    } else {
        reward.to_string()
    };
    draw_text_centered(
        &mut img,
        450,
        1010,
        54.0,
        true,
        [250, 240, 222],
        1.0,
        &reward_text,
    );

    draw_text(
        &mut img,
        84,
        1122,
        18.0,
        false,
        MUTED,
        0.75,
        "All In One · wanted poster",
    );
    draw_text_right(
        &mut img,
        816,
        1122,
        18.0,
        false,
        MUTED,
        0.75,
        "matador.chat",
    );
    to_png(&img)
}

pub fn render_achievement(title: &str, text: &str, points: i64) -> Vec<u8> {
    let w = 1000u32;
    let h = 420u32;
    let mut img = gradient(w, h, [22, 20, 34], [44, 28, 66], true);
    glow(&mut img, 900.0, 40.0, 320.0, AMBER, 0.22);
    glow(&mut img, 80.0, 400.0, 320.0, VIOLET, 0.28);

    rounded_rect(
        &mut img,
        30.0,
        30.0,
        940.0,
        360.0,
        28.0,
        [255, 255, 255],
        0.07,
    );
    rounded_rect(&mut img, 30.0, 30.0, 940.0, 6.0, 3.0, AMBER, 0.95);

    // icon tile with a trophy
    rounded_rect(
        &mut img,
        76.0,
        116.0,
        168.0,
        168.0,
        36.0,
        [255, 255, 255],
        0.08,
    );
    rounded_rect(&mut img, 76.0, 116.0, 168.0, 4.0, 2.0, AMBER, 0.9);
    rounded_rect(&mut img, 126.0, 158.0, 68.0, 56.0, 14.0, AMBER, 1.0);
    ring(&mut img, 118.0, 178.0, 18.0, 6.0, AMBER, 1.0);
    ring(&mut img, 202.0, 178.0, 18.0, 6.0, AMBER, 1.0);
    rounded_rect(&mut img, 152.0, 214.0, 16.0, 26.0, 4.0, AMBER, 1.0);
    rounded_rect(&mut img, 130.0, 240.0, 60.0, 12.0, 6.0, AMBER, 1.0);
    sparkle(&mut img, 214.0, 142.0, 12.0, [255, 240, 200], 0.95);

    draw_text(
        &mut img,
        292,
        108,
        24.0,
        true,
        AMBER,
        0.95,
        "ACHIEVEMENT UNLOCKED",
    );
    let title_text = if title.chars().count() > 30 {
        format!("{}…", title.chars().take(29).collect::<String>())
    } else {
        title.to_string()
    };
    draw_text(&mut img, 292, 148, 50.0, true, WHITE, 1.0, &title_text);
    draw_wrapped(
        &mut img, 292, 222, 26.0, false, MUTED, 0.95, text, 520, 3, 1.35,
    );

    draw_text_right(
        &mut img,
        920,
        108,
        42.0,
        true,
        AMBER,
        1.0,
        &format!("{points} pts"),
    );
    draw_text_right(&mut img, 920, 160, 18.0, true, MUTED, 0.85, "POINTS");

    draw_text(
        &mut img,
        76,
        352,
        18.0,
        false,
        MUTED,
        0.75,
        "All In One · achievements",
    );
    draw_text_right(&mut img, 924, 352, 18.0, false, MUTED, 0.75, "matador.chat");
    to_png(&img)
}

fn parse_hex(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

#[allow(dead_code)]
pub fn resize_logo(size: u32) -> RgbaImage {
    let logo = render_logo();
    image::imageops::resize(&logo, size, size, FilterType::Lanczos3)
}

/// Renders a 420×160 image captcha for the verification system.
pub fn render_captcha(code: &str) -> Vec<u8> {
    let w = 420u32;
    let h = 160u32;
    let mut img = gradient(w, h, [8, 16, 28], [18, 36, 54], true);
    glow(&mut img, 70.0, 35.0, 190.0, [198, 243, 107], 0.28);
    glow(&mut img, 360.0, 130.0, 190.0, [72, 229, 213], 0.24);
    let mut rng = rand::rng();
    for _ in 0..10 {
        let x1 = rng.random_range(0.0..w as f32);
        let y1 = rng.random_range(20.0..h as f32);
        let x2 = rng.random_range(0.0..w as f32);
        let y2 = rng.random_range(20.0..h as f32);
        let color = if rng.random_range(0..2) == 0 {
            [72, 229, 213]
        } else {
            [198, 243, 107]
        };
        draw_line_segment_mut(&mut img, (x1, y1), (x2, y2), rgba(color, 95));
    }
    for _ in 0..260 {
        let x = rng.random_range(0..w);
        let y = rng.random_range(0..h);
        let color = if rng.random_range(0..2) == 0 {
            [242, 244, 239]
        } else {
            [72, 229, 213]
        };
        img.put_pixel(x, y, rgba(color, rng.random_range(40..130)));
    }
    let chars: Vec<char> = code.chars().collect();
    let spacing = (w as f32 - 72.0) / chars.len().max(1) as f32;
    for (index, ch) in chars.iter().enumerate() {
        let x = 38.0 + index as f32 * spacing + rng.random_range(-5.0..5.0);
        let y = 42.0 + rng.random_range(-9.0..9.0);
        let color = match index % 3 {
            0 => [198, 243, 107],
            1 => [72, 229, 213],
            _ => [242, 244, 239],
        };
        draw_text(
            &mut img,
            x as i32,
            y as i32,
            72.0,
            true,
            color,
            1.0,
            &ch.to_string(),
        );
        let strike_y = y + rng.random_range(18.0..42.0);
        draw_line_segment_mut(
            &mut img,
            (x - 6.0, strike_y),
            (x + 46.0, strike_y + rng.random_range(-10.0..10.0)),
            rgba([255, 107, 87], 110),
        );
    }
    draw_text(
        &mut img,
        18,
        8,
        11.0,
        false,
        MUTED,
        0.9,
        "ALL IN ONE · SECURITY CHECK",
    );
    draw_text_right(
        &mut img,
        w as i32 - 18,
        8,
        11.0,
        false,
        MUTED,
        0.9,
        "CAPTCHA",
    );
    rounded_rect(
        &mut img,
        1.0,
        1.0,
        w as f32 - 2.0,
        h as f32 - 2.0,
        18.0,
        [242, 244, 239],
        0.12,
    );
    to_png(&img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_logo_and_images() {
        let logo = render_logo();
        assert_eq!(logo.width(), 1024);
        assert_eq!(logo.height(), 1024);
        let png = render_logo_png();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let qr = render_qr("https://matador.chat", "Matador");
        assert!(qr.starts_with(&[0x89, b'P', b'N', b'G']));
        let quote = render_quote(
            "The best way to predict the future is to invent it.",
            "Alan Kay",
        );
        assert!(quote.starts_with(&[0x89, b'P', b'N', b'G']));
        let board = render_leaderboard(
            "Trivia",
            "Top players",
            &[LeaderboardEntry {
                rank: 1,
                name: "Iker".into(),
                value: "10".into(),
                detail: "Best streak 5".into(),
                fraction: 1.0,
            }],
        );
        assert!(board.starts_with(&[0x89, b'P', b'N', b'G']));
        let ship = render_ship("Iker", "Matador", 87, "Soulmates");
        assert!(ship.starts_with(&[0x89, b'P', b'N', b'G']));
        let color = render_color(
            "#fc2673",
            "rgb(252, 38, 115)",
            "hsl(338, 97%, 57%)",
            0.2,
            4.0,
            5.0,
        );
        assert!(color.starts_with(&[0x89, b'P', b'N', b'G']));
        let wanted = render_wanted("Iker", "jersuxs", "$1,000,000");
        assert!(wanted.starts_with(&[0x89, b'P', b'N', b'G']));
        let achievement = render_achievement("First Steps", "Sent your first command", 100);
        assert!(achievement.starts_with(&[0x89, b'P', b'N', b'G']));
        let captcha = render_captcha("A7K2Q");
        assert!(captcha.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
