//! Les tracés SVG des pictogrammes et des schémas.

use tiny_skia::{Path, PathBuilder};

/// Lit un attribut `d`, toutes commandes comprises.
pub fn path(d: &str) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let mut n = Numbers(d.as_bytes(), 0);
    let (mut cmd, mut at, mut start, mut ctrl) = (b' ', (0f32, 0f32), (0f32, 0f32), None::<((f32, f32), bool)>);
    loop {
        n.skip();
        let Some(&c) = n.0.get(n.1) else { break };
        if c.is_ascii_alphabetic() {
            cmd = c;
            n.1 += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { at } else { (0.0, 0.0) };
        let mut prev = None;
        match cmd.to_ascii_uppercase() {
            b'Z' => {
                pb.close();
                at = start;
                // Après un `Z`, un nombre ne peut pas suivre sans commande.
                cmd = b' ';
            }
            b'M' => {
                at = (ox + n.next()?, oy + n.next()?);
                start = at;
                pb.move_to(at.0, at.1);
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                at = (ox + n.next()?, oy + n.next()?);
                pb.line_to(at.0, at.1);
            }
            b'H' => {
                at.0 = ox + n.next()?;
                pb.line_to(at.0, at.1);
            }
            b'V' => {
                at.1 = oy + n.next()?;
                pb.line_to(at.0, at.1);
            }
            b'C' => {
                let (a, b, e) = ((ox + n.next()?, oy + n.next()?), (ox + n.next()?, oy + n.next()?), (ox + n.next()?, oy + n.next()?));
                pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
                at = e;
                prev = Some((b, true));
            }
            b'S' => {
                let a = match ctrl { Some((c, true)) => (2.0 * at.0 - c.0, 2.0 * at.1 - c.1), _ => at };
                let (b, e) = ((ox + n.next()?, oy + n.next()?), (ox + n.next()?, oy + n.next()?));
                pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
                at = e;
                prev = Some((b, true));
            }
            b'Q' => {
                let (a, e) = ((ox + n.next()?, oy + n.next()?), (ox + n.next()?, oy + n.next()?));
                pb.quad_to(a.0, a.1, e.0, e.1);
                at = e;
                prev = Some((a, false));
            }
            b'T' => {
                let a = match ctrl { Some((c, false)) => (2.0 * at.0 - c.0, 2.0 * at.1 - c.1), _ => at };
                let e = (ox + n.next()?, oy + n.next()?);
                pb.quad_to(a.0, a.1, e.0, e.1);
                at = e;
                prev = Some((a, false));
            }
            b'A' => {
                let (rx, ry, turn) = (n.next()?, n.next()?, n.next()?);
                let (large, sweep) = (n.flag()?, n.flag()?);
                let e = (ox + n.next()?, oy + n.next()?);
                arc(&mut pb, at, e, rx.abs(), ry.abs(), turn.to_radians(), large, sweep);
                at = e;
            }
            _ => return None,
        }
        ctrl = prev;
    }
    pb.finish()
}

struct Numbers<'a>(&'a [u8], usize);

impl Numbers<'_> {
    fn skip(&mut self) {
        while self.0.get(self.1).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.1 += 1;
        }
    }
    fn next(&mut self) -> Option<f32> {
        self.skip();
        let s = self.1;
        let b = self.0;
        let mut i = s;
        if matches!(b.get(i), Some(b'-' | b'+')) {
            i += 1;
        }
        let mut dot = false;
        while let Some(c) = b.get(i) {
            match c {
                b'0'..=b'9' => {}
                b'.' if !dot => dot = true,
                b'e' | b'E' => { if matches!(b.get(i + 1), Some(b'-' | b'+')) { i += 1 } }
                _ => break,
            }
            i += 1;
        }
        self.1 = i;
        std::str::from_utf8(&b[s..i]).ok()?.parse().ok()
    }
    /// Un drapeau d'arc peut être collé à ce qui suit.
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.0.get(self.1)?;
        self.1 += 1;
        Some(c == b'1')
    }
}

#[allow(clippy::too_many_arguments)]
fn arc(pb: &mut PathBuilder, a: (f32, f32), b: (f32, f32), rx: f32, ry: f32, phi: f32, large: bool, sweep: bool) {
    if rx < 1e-6 || ry < 1e-6 || a == b {
        pb.line_to(b.0, b.1);
        return;
    }
    let (s, c) = phi.sin_cos();
    let (dx, dy) = ((a.0 - b.0) / 2.0, (a.1 - b.1) / 2.0);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let l = (x1 / rx).powi(2) + (y1 / ry).powi(2);
    let (rx, ry) = if l > 1.0 { (rx * l.sqrt(), ry * l.sqrt()) } else { (rx, ry) };
    let num = (rx * ry).powi(2) - (rx * y1).powi(2) - (ry * x1).powi(2);
    let k = (num.max(0.0) / ((rx * y1).powi(2) + (ry * x1).powi(2))).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (c * cx1 - s * cy1 + (a.0 + b.0) / 2.0, s * cx1 + c * cy1 + (a.1 + b.1) / 2.0);
    let ang = |x: f32, y: f32| y.atan2(x);
    let t0 = ang((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dt = ang((-x1 - cx1) / rx, (-y1 - cy1) / ry) - t0;
    let full = std::f32::consts::TAU;
    if sweep && dt < 0.0 {
        dt += full;
    }
    if !sweep && dt > 0.0 {
        dt -= full;
    }
    let n = (dt.abs() / (full / 4.0) - 1e-3).ceil().max(1.0) as usize;
    let d = dt / n as f32;
    let h = 4.0 / 3.0 * (d / 4.0).tan();
    let p = |t: f32| {
        let (st, ct) = t.sin_cos();
        ((cx + c * rx * ct - s * ry * st, cy + s * rx * ct + c * ry * st), (-c * rx * st - s * ry * ct, -s * rx * st + c * ry * ct))
    };
    for i in 0..n {
        let ((p0, d0), (p1, d1)) = (p(t0 + d * i as f32), p(t0 + d * (i + 1) as f32));
        pb.cubic_to(p0.0 + h * d0.0, p0.1 + h * d0.1, p1.0 - h * d1.0, p1.1 - h * d1.1, p1.0, p1.1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn commandes_collees() {
        let p = super::path("M12 3.500l2.600 5.500 6 .8-4.400 4.200zM10.500 17a6.500 6.500 0 1 0 0-13 6.500 6.500 0 0 0 0 13z").unwrap();
        let b = p.bounds();
        assert!((b.left() - 4.0).abs() < 0.05 && (b.top() - 3.5).abs() < 0.05 && (b.bottom() - 17.0).abs() < 0.05, "{b:?}");
        assert!(super::path("M0 0q5-5 10 0t10 0H3v-2S1 1 2 2").is_some());
    }
}
