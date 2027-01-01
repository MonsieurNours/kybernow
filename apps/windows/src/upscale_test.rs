//! Essai hors ligne de l'agrandissement (`kybernow --upscale-test`,
//! docs/agrandissement.md) : sans ordinateur ni fenêtre, une mire de traits et
//! de lettres, dessinée à la taille reçue, est agrandie par `upscaler.rs` puis
//! relue. Il vérifie qu'elle ressemble davantage à la même mire dessinée à la
//! taille de l'écran que l'image étirée, que rien ne se décale ni ne déborde, et
//! mesure ce que cela coûte à la carte, au rythme d'une session.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::render::{blob, compile, create_device};
use crate::upscaler::Upscaler;

const USAGE: &str = "\
Essai hors ligne de l'agrandissement, sans fenêtre.

  kybernow --upscale-test [--cost] [--png <dossier>]

  --cost   mesure aussi le temps de la carte à 60 et 120 images par seconde
  --png    écrit les images étirées, agrandies et de référence
";

/// Couverture (0 à 1) d'un point de la mire, en fractions de l'image : traits
/// fins en biais, anneaux, et de petites lettres faites de traits.
fn ink(x: f64, y: f64) -> f64 {
    let (px, py) = (x * 1920.0, y * 1080.0);
    // Des lettres « E », « H », « N » de 14 points, en lignes.
    let (cx, cy) = ((px / 14.0).floor(), (py / 24.0).floor());
    let (u, v) = (px - cx * 14.0, py - cy * 24.0);
    let bar = |a: f64, lo: f64, hi: f64| a >= lo && a < hi;
    if px < 960.0 {
        let tall = bar(v, 4.0, 18.0);
        let on = match (cx as i64 + cy as i64) % 3 {
            0 => tall && (bar(u, 2.0, 3.6) || bar(u, 2.0, 10.0) && (bar(v, 4.0, 5.6) || bar(v, 10.2, 11.8) || bar(v, 16.4, 18.0))),
            1 => tall && (bar(u, 2.0, 3.6) || bar(u, 9.0, 10.6) || bar(u, 2.0, 10.6) && bar(v, 10.2, 11.8)),
            _ => tall && (bar(u, 2.0, 3.6) || bar(u, 9.0, 10.6) || (u - 2.0 - (v - 4.0) * 0.55).abs() < 1.1 && bar(u, 2.0, 10.6)),
        };
        return f64::from(on);
    }
    if py < 540.0 {
        let r = ((px - 1440.0).powi(2) + (py - 270.0).powi(2)).sqrt();
        return f64::from((r / 9.0).fract() < 0.35 && r < 250.0);
    }
    f64::from(((px * 0.31 + py) / 11.0).rem_euclid(1.0) < 0.22)
}

/// La mire à cette taille, en BGRA : quatre par quatre points par pixel.
fn chart(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut c = 0.0;
            for k in 0..16 {
                let (dx, dy) = ((f64::from(k % 4) + 0.5) / 4.0, (f64::from(k / 4) + 0.5) / 4.0);
                c += ink((f64::from(x) + dx) / f64::from(w), (f64::from(y) + dy) / f64::from(h));
            }
            // Encre foncée sur papier clair.
            let v = (236.0 - c / 16.0 * 210.0).round() as u8;
            out.extend_from_slice(&[v, v, v, 255]);
        }
    }
    out
}

/// Écart moyen au carré, sur les seuls pixels proches d'un contour.
fn gap(a: &[u8], b: &[u8]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (p, q) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        if (30..232).contains(&q[1]) || p[1].abs_diff(q[1]) > 3 {
            sum += (f64::from(p[1]) - f64::from(q[1])).powi(2);
            n += 1.0;
        }
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

struct Bench {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    up: Upscaler,
}

struct Target {
    texture: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
}

type Done<T> = windows::core::Result<T>;

impl Bench {
    fn new() -> Done<Self> {
        let (device, ctx) = create_device()?;
        println!("Carte graphique : {}", crate::render::adapter_name(&device));
        let up = Upscaler::new(&device)?;
        unsafe {
            let code = compile(s!("vs"), s!("vs_4_0"))?;
            let mut vs = None;
            device.CreateVertexShader(blob(&code), None, Some(&mut vs))?;
            ctx.VSSetShader(vs.as_ref(), None);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        }
        Ok(Self { device, ctx, up })
    }

    fn texture(&self, (w, h): (u32, u32), usage: D3D11_USAGE, bind: u32, cpu: u32) -> Done<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: cpu,
            ..Default::default()
        };
        let mut t = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut t))? };
        Ok(t.unwrap())
    }

    fn target(&self, size: (u32, u32)) -> Done<Target> {
        let texture = self.texture(size, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)?;
        let mut view = None;
        unsafe { self.device.CreateRenderTargetView(&texture, None, Some(&mut view))? };
        Ok(Target { texture, view: view.unwrap() })
    }

    /// Une image reçue de `from` pixels, posée dans `out` à `origin`, sur `to` pixels.
    fn draw(&mut self, pixels: &[u8], from: (u32, u32), to: (u32, u32), out: &Target, origin: (f32, f32), sharpness: f32) -> Done<()> {
        let input = self.up.begin(from, to, DXGI_FORMAT_B8G8R8A8_UNORM)?;
        self.up.timer.start(&self.ctx);
        unsafe {
            let texture = input.GetResource()?;
            self.ctx.UpdateSubresource(&texture, 0, None, pixels.as_ptr() as *const c_void, from.0 * 4, 0);
            self.ctx.ClearRenderTargetView(&out.view, &[0.0, 0.0, 0.0, 1.0]);
        }
        self.up.finish(&self.ctx, &out.view, origin, sharpness);
        self.up.timer.stop(&self.ctx);
        Ok(())
    }

    fn read(&self, t: &ID3D11Texture2D, (w, h): (u32, u32)) -> Done<Vec<u8>> {
        let staging = self.texture((w, h), D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)?;
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        unsafe {
            self.ctx.CopyResource(&staging, t);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            for y in 0..h as usize {
                out.extend_from_slice(std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4));
            }
            self.ctx.Unmap(&staging, 0);
        }
        Ok(out)
    }
}

/// L'image étirée comme le fait le rendu (filtre bilinéaire), par le processeur.
fn stretched(p: &[u8], (w, h): (u32, u32), (tw, th): (u32, u32)) -> Vec<u8> {
    let at = |x: i64, y: i64| f64::from(p[((y.clamp(0, i64::from(h) - 1) * i64::from(w) + x.clamp(0, i64::from(w) - 1)) * 4) as usize]);
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        for x in 0..tw {
            let (fx, fy) = ((f64::from(x) + 0.5) * f64::from(w) / f64::from(tw) - 0.5, (f64::from(y) + 0.5) * f64::from(h) / f64::from(th) - 0.5);
            let (ix, iy) = (fx.floor(), fy.floor());
            let (a, b, x0, y0) = (fx - ix, fy - iy, ix as i64, iy as i64);
            let v = (at(x0, y0) * (1.0 - a) + at(x0 + 1, y0) * a) * (1.0 - b) + (at(x0, y0 + 1) * (1.0 - a) + at(x0 + 1, y0 + 1) * a) * b;
            let v = v.round() as u8;
            out.extend_from_slice(&[v, v, v, 255]);
        }
    }
    out
}

fn png(dir: &str, name: &str, p: &[u8], (w, h): (u32, u32)) {
    let Ok(f) = std::fs::File::create(std::path::Path::new(dir).join(format!("{name}.png"))) else { return };
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Grayscale);
    let grey: Vec<u8> = p.chunks_exact(4).map(|c| c[1]).collect();
    let _ = e.write_header().and_then(|mut w| w.write_image_data(&grey));
}

pub fn run(args: &[String]) -> i32 {
    let mut cost = false;
    let mut dir = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--cost" => cost = true,
            "--png" => dir = it.next().cloned(),
            _ => {
                print!("{USAGE}");
                return i32::from(a != "--help" && a != "-h") * 2;
            }
        }
    }
    match checks(cost, dir.as_deref()) {
        Ok(0) => {
            println!("Agrandissement : tout est juste.");
            0
        }
        Ok(n) => {
            println!("Agrandissement : {n} échec(s).");
            1
        }
        Err(e) => {
            println!("ÉCHEC : {e}");
            1
        }
    }
}

fn checks(cost: bool, dir: Option<&str>) -> Done<u32> {
    let mut b = Bench::new()?;
    let mut failed = 0;
    let mut say = |ok: bool, what: String| {
        println!("{}{what}", if ok { "  ok   " } else { "ÉCHEC  " });
        failed += u32::from(!ok);
    };
    for (from, to) in [((1920, 1080), (3840, 2160)), ((2560, 1440), (3840, 2160)), ((1920, 1080), (2560, 1440))] {
        let (received, wanted) = (chart(from.0, from.1), chart(to.0, to.1));
        let out = b.target(to)?;
        let name = format!("{}×{} → {}×{}", from.0, from.1, to.0, to.1);
        b.draw(&received, from, to, &out, (0.0, 0.0), 0.4)?;
        let (sharp, soft) = (b.read(&out.texture, to)?, stretched(&received, from, to));
        let (after, before) = (gap(&sharp, &wanted), gap(&soft, &wanted));
        say(after < before * 0.95, format!("{name} : plus proche de l'original ({after:.0} contre {before:.0} étirée)"));
        // La même, décalée d'un pixel dans chaque sens : c'est en place qu'elle ressemble le plus.
        let moved = |dx: i64, dy: i64| {
            let (w, h) = (i64::from(to.0), i64::from(to.1));
            let mut m = sharp.clone();
            for y in 0..h {
                for x in 0..w {
                    let (sx, sy) = ((x + dx).clamp(0, w - 1), (y + dy).clamp(0, h - 1));
                    m[((y * w + x) * 4 + 1) as usize] = sharp[((sy * w + sx) * 4 + 1) as usize];
                }
            }
            gap(&m, &wanted)
        };
        say([(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(x, y)| moved(x, y) > after), format!("{name} : en place, au pixel près"));
        if let Some(d) = dir {
            for (n, p) in [("etiree", &soft), ("agrandie", &sharp), ("reference", &wanted)] {
                png(d, &format!("{}-{}-{n}", from.1, to.1), p, to);
            }
        }
    }
    // Une couleur unie reste la même, bords compris ; les bandes noires aussi.
    let (from, to, window) = ((1920, 1080), (3840, 2160), (4000, 2400));
    let flat: Vec<u8> = [40u8, 120, 200, 255].repeat((from.0 * from.1) as usize);
    let out = b.target(window)?;
    b.draw(&flat, from, to, &out, (80.0, 120.0), 1.0)?;
    let seen = b.read(&out.texture, window)?;
    let at = |x: u32, y: u32| &seen[((y * window.0 + x) * 4) as usize..][..3];
    let near = |p: &[u8]| p.iter().zip([40u8, 120, 200]).all(|(a, b)| a.abs_diff(b) <= 1);
    say([(80, 120), (3919, 120), (80, 2279), (3919, 2279), (2000, 1200)].iter().all(|&(x, y)| near(at(x, y))), "couleur unie gardée jusqu'aux bords".into());
    say([(79, 120), (3920, 1200), (2000, 119), (2000, 2280)].iter().all(|&(x, y)| at(x, y) == [0, 0, 0]), "bandes noires gardées".into());
    if cost {
        println!("Temps de la carte par image, copie de la mire comprise");
        for (from, to) in [((1920, 1080), (2560, 1440)), ((1920, 1080), (3840, 2160)), ((2560, 1440), (5120, 2880))] {
            let (received, out) = (chart(from.0, from.1), b.target(to)?);
            for hz in [60u64, 120] {
                let mut all: Vec<f64> = Vec::new();
                let (every, started) = (Duration::from_micros(1_000_000 / hz), Instant::now());
                for i in 0..hz * 3 {
                    std::thread::sleep((every * i as u32).saturating_sub(started.elapsed()));
                    b.draw(&received, from, to, &out, (0.0, 0.0), 0.4)?;
                    unsafe { b.ctx.Flush() };
                    all.extend(b.up.timer.answers(&b.ctx));
                }
                all.sort_by(f64::total_cmp);
                match all.get(all.len() / 2) {
                    Some(m) => println!("  {}×{} → {}×{}, {hz} i/s : {m:.2} ms ({} mesures)", from.0, from.1, to.0, to.1, all.len()),
                    None => println!("  {}×{} → {}×{}, {hz} i/s : la carte ne répond pas", from.0, from.1, to.0, to.1),
                }
            }
        }
    }
    Ok(failed)
}
