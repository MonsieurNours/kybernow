//! Une petite image de chaque écran, pour choisir lequel partager. Prise ici :
//! l'icône tourne dans la session de l'utilisateur, pas Admin. Elle ne quitte
//! pas l'ordinateur ni la mémoire.

use std::ptr::null_mut;

use serde_json::Value;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HALFTONE, ReleaseDC, SRCCOPY, SelectObject,
    SetStretchBltMode, StretchBlt,
};

/// Deux fois la taille affichée (171 × 96), pour les écrans denses.
const W: i32 = 342;
const H: i32 = 192;

pub fn with_pictures(mut displays: Value) -> Value {
    for d in displays.as_array_mut().into_iter().flatten() {
        let at = |k: &str| d[k].as_i64().map(|v| v as i32);
        if let (Some(x), Some(y), Some(w), Some(h)) = (at("x"), at("y"), at("width"), at("height"))
            && let Some(png) = shot(x, y, w, h)
        {
            d["image"] = format!("data:image/png;base64,{}", base64(&png)).into();
        }
    }
    displays
}

fn shot(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    if w < 1 || h < 1 {
        return None;
    }
    // Le milieu de l'écran, aux proportions de la vignette.
    let (cw, ch) = if w * H > h * W { (h * W / H, h) } else { (w, w * H / W) };
    let (cx, cy) = (x + (w - cw) / 2, y + (h - ch) / 2);
    let mut rgb = Vec::with_capacity((W * H * 3) as usize);
    unsafe {
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: W, biHeight: -H, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            let before = SelectObject(memory, bitmap);
            SetStretchBltMode(memory, HALFTONE);
            if StretchBlt(memory, 0, 0, W, H, screen, cx, cy, cw, ch, SRCCOPY | CAPTUREBLT) != 0 {
                let px = std::slice::from_raw_parts(bits.cast::<u8>(), (W * H * 4) as usize);
                rgb.extend(px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
            }
            SelectObject(memory, before);
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
    }
    // Un écran verrouillé ou protégé rend du noir : mieux vaut son dessin.
    if rgb.iter().all(|v| *v < 4) {
        return None;
    }
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, W as u32, H as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgb).ok()?;
    Some(out)
}

fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_comme_la_norme() {
        for (text, code) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::base64(text.as_bytes()), code);
        }
    }
}
