//! Agrandit la même zone de deux images, côte à côte, puis leur différence : `loupe <a.png> <b.png> <sortie.png> x,y,l,h[,k] …`
use tiny_skia::Pixmap;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (p, q) = (Pixmap::load_png(&a[0]).unwrap(), Pixmap::load_png(&a[1]).unwrap());
    let zones: Vec<Vec<u32>> = a[3..].iter().map(|z| z.split(',').map(|v| v.parse().unwrap()).collect()).collect();
    let k = |z: &Vec<u32>| z.get(4).copied().unwrap_or(5);
    let w = zones.iter().map(|z| 3 * z[2] * k(z) + 20).max().unwrap();
    let h = zones.iter().map(|z| z[3] * k(z) + 10).sum();
    let mut o = Pixmap::new(w, h).unwrap();
    o.fill(tiny_skia::Color::from_rgba8(255, 0, 255, 255));
    let mut top = 0;
    for z in &zones {
        let k = k(z);
        for y in 0..z[3] * k { for x in 0..z[2] * k {
            let at = |m: &Pixmap| { let i = ((z[1] + y / k) * m.width() + z[0] + x / k) as usize * 4; m.data().get(i..i + 3).map_or([0; 3], |v| [v[0], v[1], v[2]]) };
            let (c, d) = (at(&p), at(&q));
            let e: [u8; 3] = std::array::from_fn(|i| (c[i].abs_diff(d[i]) as u32 * 4).min(255) as u8);
            for (n, v) in [c, d, e].into_iter().enumerate() {
                let i = (((top + y) * w + x + n as u32 * (z[2] * k + 10)) * 4) as usize;
                o.data_mut()[i..i + 3].copy_from_slice(&v);
            }
        } }
        top += z[3] * k + 10;
    }
    o.save_png(&a[2]).unwrap();
}
